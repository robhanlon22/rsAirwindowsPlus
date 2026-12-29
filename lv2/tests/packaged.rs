//! Offline host for the trusted local Linux bundle. Compare each native
//! processor with its direct kernel, then exercise latency-aligned bypass.
#![cfg(target_os = "linux")]
#![deny(clippy::undocumented_unsafe_blocks)]

use airwindows_dsp::Descriptor;
use airwindows_plus_lv2::{EFFECTS, FIRST, normalized, plain};
use libloading::Library;
use lv2_sys::{LV2_Descriptor, LV2_Handle};
use std::{
    env,
    ffi::{CStr, CString},
    path::PathBuf,
    ptr::null,
};

struct Instance<'a> {
    api: &'a LV2_Descriptor,
    handle: LV2_Handle,
}

impl Drop for Instance<'_> {
    fn drop(&mut self) {
        // SAFETY: The library outlives the instance. This returns the live
        // handle exactly once, after the final audio callback.
        unsafe { self.api.cleanup.expect("cleanup")(self.handle) };
    }
}

fn render(api: &LV2_Descriptor, path: &CStr, desc: &Descriptor, rate: f64) {
    // Cross the shared 8192-frame boundary and the longest detector delay.
    const FRAMES: usize = 8257;
    let connect = api.connect_port.expect("connect");
    let activate = api.activate.expect("activate");
    let run = api.run.expect("run");
    let inputs: [Vec<f32>; 2] = std::array::from_fn(|ch| {
        (0..FRAMES)
            .map(|i| ((i * (ch + 3)) % 257) as f32 / 96. - 1.25)
            .collect()
    });
    let mut signal = inputs.clone();
    let mut controls: Vec<_> = desc
        .params
        .iter()
        .enumerate()
        .map(|(i, param)| plain(desc, i, param.default))
        .collect();
    let enabled = controls.len();
    let latency = enabled + 1;
    controls.extend([1., -1.]);
    let create = api.instantiate.expect("instantiate");
    // SAFETY: The descriptor, path and empty feature list are live through this call.
    let handle = unsafe { create(api, rate, path.as_ptr(), [null()].as_ptr()) };
    assert!(!handle.is_null(), "{}", desc.name);
    let _instance = Instance { api, handle };

    // Exercise a non-neutral path after defaults. Re-activate for each
    // pass, including every Madoggy oversampling choice under bypass.
    let setup = desc.setup_parameter();
    let choices = setup.map_or(1, |index| desc.menu_steps(index) + 1);
    for pass in 0..2 + choices {
        if pass == 1 {
            for (i, port) in controls[..enabled].iter_mut().enumerate() {
                if setup != Some(i) {
                    *port = plain(desc, i, if i % 2 == 0 { 0.75 } else { 0.25 });
                }
            }
        }
        let bypass = pass >= 2;
        if bypass {
            controls[enabled] = 0.;
            if let Some(index) = setup {
                controls[index] = (pass - 2) as f32;
            }
        }
        let params: Vec<_> = controls[..enabled]
            .iter()
            .enumerate()
            .map(|(i, &port)| normalized(desc, i, port).expect("valid setting"))
            .collect();
        let delay = desc.configured_latency(rate, |i| params[i]) as usize;
        // SAFETY: All ports are connected to live storage before activation.
        // Both channels have FRAMES samples and support in-place processing.
        unsafe {
            for (i, (plane, dry)) in signal.iter_mut().zip(&inputs).enumerate() {
                plane.copy_from_slice(dry);
                let data = plane.as_mut_ptr().cast();
                connect(handle, i as u32, data);
                connect(handle, i as u32 + 2, data);
            }
            for (i, value) in controls.iter_mut().enumerate() {
                connect(handle, (FIRST + i) as u32, (&raw mut *value).cast());
            }
            activate(handle);
            run(handle, 0);
            assert_eq!(controls[latency], delay as f32, "zero-frame latency");
            run(handle, FRAMES as u32);
            if let Some(stop) = api.deactivate {
                stop(handle);
            }
        }
        assert_eq!(controls[latency], delay as f32, "audio latency");
        let [mut left, mut right] = inputs
            .each_ref()
            .map(|plane| plane.iter().copied().map(f64::from).collect::<Vec<_>>());
        if !bypass {
            let mut kernel = (desc.activate)(rate);
            kernel.reset();
            kernel.process_f32(rate, &params, &mut left, &mut right);
        }
        for (out, reference) in signal.iter().zip([left, right]) {
            for (i, &actual) in out.iter().enumerate() {
                let expected = if bypass {
                    i.checked_sub(delay).map_or(0., |j| reference[j] as f32)
                } else {
                    let sample = reference[i] as f32;
                    if sample.is_normal() { sample } else { 0. }
                };
                assert_eq!(
                    actual, expected,
                    "{} {rate} pass {pass}, frame {i}",
                    desc.name
                );
            }
        }
    }
}

#[test]
#[ignore = "requires a packaged Plus LV2 bundle"]
fn every_exported_processor_matches_its_kernel() {
    type Discover = unsafe extern "C" fn(u32) -> *const LV2_Descriptor;
    let bundle = PathBuf::from(env::var_os("RSAIRWINDOWS_BUNDLES").expect("staging directory"))
        .join("lv2/rsAirwindowsPlus.lv2");
    let path = CString::new(bundle.join("").as_os_str().as_encoded_bytes()).expect("bundle path");
    // SAFETY: Load only the trusted local build produced by the packaging command.
    let module = unsafe { Library::new(bundle.join("rsAirwindowsPlus.so")) }.expect("LV2 module");
    // SAFETY: The export uses the LV2 discovery ABI. This mapping remains
    // open until all descriptors and instances have been released.
    let discover = unsafe { module.get::<Discover>(b"lv2_descriptor\0") }.expect("LV2 entry");
    for (index, registration) in EFFECTS.iter().enumerate() {
        // SAFETY: A non-null result references a static descriptor in the live module.
        let api = unsafe { discover(index as u32).as_ref() }.expect("LV2 descriptor");
        assert!(!api.URI.is_null());
        // SAFETY: The immutable descriptor owns a NUL-terminated URI.
        let uri = unsafe { CStr::from_ptr(api.URI) };
        assert_eq!(uri, registration.uri);
        let desc = registration.descriptor().expect("Plus processor");
        for rate in [48_000., 192_000.] {
            render(api, &path, desc, rate);
        }
        println!("Verified LV2 {}", uri.to_str().expect("ASCII URI"));
    }
    // SAFETY: The API returns null after the last registered descriptor.
    assert!(unsafe { discover(EFFECTS.len() as u32) }.is_null());
}
