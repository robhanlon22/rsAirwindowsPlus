//! Adapted from rsAirwindows/lv2 for a headless bundle.
//! One processor instance per LV2 handle. Only setup and cleanup own memory.
//! Control ports are read once, even when a large audio block needs several chunks.
use super::{EFFECTS, FIRST, normalized};
use airwindows_dsp::{Descriptor, Effect, bypass::DryDelay, ramp::Control};
use airwindows_lv2_core::Stereo;
use atomic_refcell::AtomicRefCell;
use lv2_sys::{LV2_Descriptor, LV2_Feature, LV2_Handle};
use std::{
    ffi::{CStr, c_char, c_void},
    panic::{AssertUnwindSafe, catch_unwind},
    ptr::{null, null_mut},
};

struct Plugin {
    desc: &'static Descriptor,
    ports: Box<[*mut f32]>,
    params: Box<[f32]>,
    audio: Stereo,
    engine: Engine,
}

struct Engine {
    rate: f64,
    effect: Box<dyn Effect>,
    delay: DryDelay,
    dry: Box<[[f64; 2]]>,
    mix: Control,
}

impl Plugin {
    fn new(desc: &'static Descriptor, rate: f64) -> Option<Self> {
        if !(44_100.0..=192_000.0).contains(&rate) {
            return None;
        }
        let engine = Engine {
            rate,
            effect: (desc.activate)(rate),
            delay: DryDelay::new(desc.max_latency_at(rate)),
            dry: vec![[0.; 2]; Stereo::CAPACITY].into_boxed_slice(),
            mix: Control::default(),
        };
        Some(Self {
            desc,
            ports: vec![null_mut(); FIRST + desc.params.len() + 2].into_boxed_slice(),
            params: desc.params.iter().map(|param| param.default).collect(),
            audio: Stereo::default(),
            engine,
        })
    }

    unsafe fn run(&mut self, frames: usize) {
        let Self {
            desc,
            ports,
            params,
            engine,
            audio,
        } = self;
        let read = |port: *mut f32| {
            // SAFETY: LV2 input controls borrow one float for the duration of run.
            (!port.is_null()).then(|| unsafe { port.read_unaligned() })
        };
        for (i, value) in params.iter_mut().enumerate() {
            if let Some(next) = read(ports[FIRST + i]).and_then(|v| normalized(desc, i, v)) {
                *value = next;
            }
        }
        let enabled = read(ports[FIRST + params.len()]).is_none_or(|v| v > 0.);
        let latency = desc.configured_latency(engine.rate, |i| params[i]);
        engine.delay.set_latency(latency);
        let output = ports[FIRST + params.len() + 1];
        if !output.is_null() {
            // SAFETY: A connected output control lends one writable float, even on a flush.
            unsafe { output.write_unaligned(latency as f32) };
        }
        let planes = [ports[0], ports[1], ports[2], ports[3]];
        // SAFETY: Each connected plane spans frames floats. Stereo stages
        // both inputs before writing either output, including in-place.
        unsafe {
            if frames > Stereo::CAPACITY {
                Stereo::scan(planes, frames, |input| engine.effect.scan_block(input));
            }
            audio.render(planes, frames, |left, right, tail| {
                engine.process(left, right, tail, params, enabled);
            });
        }
    }
}

impl Engine {
    fn process(
        &mut self,
        l: &mut [f64],
        r: &mut [f64],
        tail: usize,
        params: &[f32],
        enabled: bool,
    ) {
        // Always advance both paths. Preserve tails through a bypass and
        // crossfade against the latency-aligned dry signal over two ms.
        let wet = enabled && self.mix.current() == Some(1.);
        if wet {
            self.delay.advance(l, r);
        } else {
            self.delay.capture(l, r, |i, dry| self.dry[i] = dry);
        }
        self.effect.set_block_tail(tail);
        self.effect.process_widened_f32(self.rate, params, l, r);
        if !wet {
            let target = if enabled { 1. } else { 0. };
            for (i, (left, right)) in l.iter_mut().zip(r).enumerate() {
                let mix = self.mix.at_rate(target, self.rate);
                if mix == 0. {
                    [*left, *right] = self.dry[i];
                } else if mix != 1. {
                    *left = self.dry[i][0] * (1. - mix) + *left * mix;
                    *right = self.dry[i][1] * (1. - mix) + *right * mix;
                }
            }
        }
    }
}

unsafe extern "C" fn instantiate(
    registration: *const LV2_Descriptor,
    rate: f64,
    _: *const c_char,
    _: *const *const LV2_Feature,
) -> LV2_Handle {
    catch_unwind(|| {
        // SAFETY: A non-null descriptor is borrowed from the scanning host.
        let uri = unsafe { registration.as_ref() }?.URI;
        if uri.is_null() {
            return None;
        }
        // SAFETY: The descriptor's URI is NUL-terminated and valid during instantiate.
        let uri = unsafe { CStr::from_ptr(uri) };
        let desc = EFFECTS.iter().find(|item| item.uri == uri)?.descriptor()?;
        let plugin = AtomicRefCell::new(Plugin::new(desc, rate)?);
        Some(Box::into_raw(Box::new(plugin)).cast())
    })
    .ok()
    .flatten()
    .unwrap_or(null_mut())
}

unsafe extern "C" fn connect(handle: LV2_Handle, index: u32, data: *mut c_void) {
    // SAFETY: LV2 lends the live instance until cleanup.
    if let Some(plugin) = unsafe { handle.cast::<AtomicRefCell<Plugin>>().as_ref() }
        && let Ok(mut buffers) = plugin.try_borrow_mut()
        && let Some(port) = buffers.ports.get_mut(index as usize)
    {
        *port = data.cast();
    }
}

unsafe extern "C" fn activate(handle: LV2_Handle) {
    // SAFETY: The host activates a live instance outside run.
    if let Some(plugin) = unsafe { handle.cast::<AtomicRefCell<Plugin>>().as_ref() } {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if let Ok(mut buffers) = plugin.try_borrow_mut() {
                let engine = &mut buffers.engine;
                engine.effect.reset();
                engine.delay.reset();
                engine.mix = Control::default();
            }
        }));
    }
}

unsafe extern "C" fn run(handle: LV2_Handle, frames: u32) {
    // SAFETY: The host holds a live instance and all connected ports through this call.
    if let Some(plugin) = unsafe { handle.cast::<AtomicRefCell<Plugin>>().as_ref() } {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if let Ok(mut instance) = plugin.try_borrow_mut() {
                // SAFETY: The exclusive lease covers the connected planes for this block.
                unsafe { instance.run(frames as usize) };
            }
        }));
    }
}

unsafe extern "C" fn cleanup(handle: LV2_Handle) {
    if !handle.is_null() {
        // SAFETY: The host returns the original instance once after all callbacks have finished.
        unsafe { drop(Box::from_raw(handle.cast::<AtomicRefCell<Plugin>>())) };
    }
}

pub(super) const fn native(uri: &'static CStr) -> LV2_Descriptor {
    LV2_Descriptor {
        URI: uri.as_ptr(),
        instantiate: Some(instantiate),
        connect_port: Some(connect),
        activate: Some(activate),
        run: Some(run),
        deactivate: None,
        cleanup: Some(cleanup),
        extension_data: None,
    }
}

#[unsafe(no_mangle)]
extern "C" fn lv2_descriptor(index: u32) -> *const LV2_Descriptor {
    EFFECTS
        .get(index as usize)
        .map_or(null(), |row| &raw const row.native)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_and_render_use_only_prepared_storage() {
        const FRAMES: usize = Stereo::CAPACITY + 1;
        for registration in EFFECTS {
            let desc = registration.descriptor().expect("registered effect");
            let plugin = AtomicRefCell::new(Plugin::new(desc, 48_000.).expect("processor"));
            let handle = (&raw const plugin).cast_mut().cast();
            let mut left = vec![0.25_f32; FRAMES];
            let mut right = vec![-0.5_f32; FRAMES];
            let mut latency = -1_f32;
            let l = left.as_mut_ptr().cast();
            let r = right.as_mut_ptr().cast();
            // SAFETY: The plugin, latency port and both in-place planes stay
            // live and exclusively available through all three renders.
            let stats = allocation_counter::measure(|| unsafe {
                connect(handle, 0, l);
                connect(handle, 1, r);
                connect(handle, 2, l);
                connect(handle, 3, r);
                connect(
                    handle,
                    (FIRST + desc.params.len() + 1) as u32,
                    (&raw mut latency).cast(),
                );
                activate(handle);
                run(handle, 0);
                run(handle, FRAMES as u32);
                activate(handle);
                run(handle, 1);
            });
            assert_eq!(
                stats,
                allocation_counter::AllocationInfo::default(),
                "{}",
                desc.name
            );
            assert_eq!(latency, desc.latency_at(48_000.) as f32);
        }
    }
}
