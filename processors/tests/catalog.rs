//! Contracts between the plug-in wrappers, direct Rust and a combined browser.
#![forbid(unsafe_code)]

use airwindows_plus::{Controls, Error, Mode, entries, find};
use airwindows_texture::{Detector, Texture};

#[test]
fn select_by_stable_identity() {
    let names: Vec<_> = entries().map(|entry| entry.descriptor().name).collect();
    assert_eq!(
        names,
        [
            "ClipOnly3Mod",
            "Madoggy",
            "Slew4Mod",
            "TexturePhase",
            "TextureKalman",
            "SpectralRuin",
            "Spit",
            "Friction",
            "Beating",
            "Fray",
            "Afterimage",
        ]
    );
    for entry in entries() {
        let desc = entry.descriptor();
        assert_eq!(desc.version, env!("CARGO_PKG_VERSION_MAJOR"));
        for name in [desc.name, &desc.plugin_name()] {
            let found = find(name).expect("registered effect");
            assert_eq!(found.descriptor().key, desc.key);
        }
    }
    for upstream in ["Kalman", "Stonefire", "Slew4", "Mackity", "ClipOnly3"] {
        assert!(find(upstream).is_none());
    }
}

#[test]
fn spectral_ruin_keeps_its_session_identity_and_zero_delay() -> Result<(), Error> {
    let entry = find("SpectralRuin").expect("spectral clipper");
    let desc = entry.descriptor();
    assert_eq!(desc.id(), "rsAirwindows.SpectralRuin");
    assert_eq!(desc.key, 0x8210_30f2_ed7b_40d9_u64.to_be_bytes());
    assert_eq!(desc.au_subtype(), *b"YS49");
    assert_eq!(desc.parent, None);
    assert_eq!(desc.setup_parameter(), None);
    let params: Vec<_> = desc.params.iter().map(|p| (p.name, p.default)).collect();
    assert_eq!(
        params,
        [
            ("Drive", 0.),
            ("Tune", 0.5),
            ("Ruin", 0.),
            ("Dry/Wet", 1.),
            ("Restore", 1.),
            ("Link", 0.36)
        ]
    );
    for (mode, minimum) in [(Mode::Clean, 8_000.), (Mode::Plugin, 44_100.)] {
        assert_eq!(entry.rates(mode)?, minimum..=192_000.);
        for rate in [minimum, 48_000., 96_000., 192_000.] {
            assert_eq!(entry.activation_rate(rate, mode)?, rate);
            assert_eq!(entry.latency_frames(rate, mode)?, 0);
            assert!(desc.tail_at(rate).is_some());
        }
    }
    Ok(())
}

#[test]
fn spectral_ruin_drive_and_tune_readouts_recall_the_driven_sound() {
    let desc = find("SpectralRuin").expect("spectral clipper").descriptor();
    for (i, value, physical, unit) in [
        (0, 0., 0., "dB"),
        (0, 1., 20. * 64_f64.log10(), "dB"),
        (1, 0., 46.875, "Hz"),
        (1, 0.5, 187.5, "Hz"),
        (1, 1., 750., "Hz"),
        (2, 0., 0., "%"),
        (3, 1., 100., "%"),
        (4, 1., 100., "%"),
        (5, 0.36, 36., "%"),
    ] {
        assert_eq!(desc.unit(i), unit);
        let param = &desc.params[i];
        assert!((param.numeric(value) - physical).abs() < 1e-10);
        // CLAP uses normalized travel for Tune and physical units elsewhere.
        let plain = if i == 1 { value } else { physical };
        assert!((param.host_value(value) - plain).abs() < 1e-10);
        assert_eq!(
            param.normalize_host_value(plain).map(|x| x as f32),
            Some(value as f32)
        );
        let label = format!("{}{}{unit}", desc.display(i, value), desc.unit_separator(i));
        let parsed = desc.parse_display(i, &label).expect("readable setting");
        assert_eq!(parsed as f32, value as f32, "{label}");
    }
}

#[cfg(feature = "manual")]
#[test]
fn manual_and_native_ids_are_unique_in_a_combined_build() {
    use airwindows_plus::MANUAL;
    use std::collections::HashSet;
    let mut names = HashSet::new();
    let mut keys = HashSet::new();
    let mut subtypes = HashSet::new();
    for (index, item) in airwindows_manual::entries().chain(MANUAL).enumerate() {
        let meta = item.metadata;
        assert_eq!(item.index(), index);
        assert!(names.insert(meta.name), "{}", meta.name);
        assert!(keys.insert(meta.key), "{}", meta.name);
        for subtype in [meta.au_subtype(), meta.auv3_subtype()] {
            assert!(subtypes.insert(subtype), "{}", meta.name);
        }
    }
    assert_eq!(MANUAL.len(), entries().len());
    for (entry, item) in entries().zip(MANUAL) {
        assert_eq!(entry.descriptor().key, item.metadata.key);
        if let Some(parent) = item.metadata.parent {
            assert!(airwindows_manual::find(parent).is_some());
        }
    }
}

#[test]
fn neutral_is_an_exact_delay_for_both_direct_modes() -> Result<(), Error> {
    for name in ["TexturePhase", "TextureKalman"] {
        let entry = find(name).expect("texture effect");
        let desc = entry.descriptor();
        let params: Vec<_> = desc.params.iter().map(|p| (p.name, p.default)).collect();
        assert_eq!(
            params,
            ["Memory", "Body", "Attack", "Texture"].map(|name| (name, 0.5))
        );
        for (rate, delay) in [
            (44_100., 1024),
            (48_000., 1024),
            (96_000., 2048),
            (192_000., 4096),
        ] {
            assert_eq!(desc.tail_at(rate), Some(2 * delay));
            for mode in [Mode::Clean, Mode::Plugin] {
                let mut effect = entry.prepare(rate, mode)?;
                assert_eq!(effect.latency_frames(), delay);
                let mut left = vec![0.; 2 * delay as usize + 1];
                let mut right = left.clone();
                left[0] = 0.75;
                right[0] = -0.25;
                let activity = allocation_counter::measure(|| {
                    effect
                        .process(Controls::Shared(&[0.5; 4]), &mut left, &mut right)
                        .expect("factory controls");
                    effect.reset();
                });
                assert_eq!(activity, allocation_counter::AllocationInfo::default());
                for (i, (l, r)) in left.into_iter().zip(right).enumerate() {
                    let expected = if i == delay as usize {
                        [0.75, -0.25]
                    } else {
                        [0.; 2]
                    };
                    assert_eq!([l, r], expected, "{name}, {rate}, {mode:?}, frame {i}");
                }
            }
        }
    }
    Ok(())
}

#[test]
fn wrapper_selects_the_named_model_and_maps_each_control() -> Result<(), Error> {
    for (name, detector) in [
        ("TexturePhase", Detector::Phase),
        ("TextureKalman", Detector::Kalman),
    ] {
        let entry = find(name).expect("texture effect");
        let mut actual = entry.prepare(48_000., Mode::Plugin)?;
        let mut reference = Texture::new(48_000., detector);
        for (setting, time) in [(0., 15.), (0.5, 7500_f64.sqrt()), (1., 500.)] {
            let controls = [setting, 0.75, 0.125, 0.25];
            for i in 0..4096 {
                let t = f64::from(i);
                let frame = [(0.13 * t).sin() * 0.5, (0.0004 * t * t).cos() * 0.2];
                let expected = reference.process(frame, time, [1.5, 0.25, 0.5]);
                let rendered = actual.process_frame(frame, Controls::Shared(&controls))?;
                for (a, b) in rendered.into_iter().zip(expected) {
                    assert!((a - b).abs() < 1e-12, "{name}: {a} vs {b} at frame {i}");
                }
            }
        }
    }
    Ok(())
}

#[test]
fn graph_effect_controls_and_tails_match_the_listening_guides() -> Result<(), Error> {
    for (name, names, tail) in [
        ("Spit", "Drive|Lifetime|Sensitivity|Residue|Dry/Wet", 0.),
        ("Friction", "Inputs|Split|Drive|Spectrum|Dry/Wet", 0.2),
        ("Beating", "Drive|Depth|Speed|Dry/Wet", 0.),
        ("Fray", "Drive|Brightness|Spread|Decay|Width", 0.8),
        ("Afterimage", "Memory|Decay|Resonance|Hold|Dry/Wet", 14.),
    ] {
        let entry = find(name).expect("new effect");
        let d = entry.descriptor();
        assert!(d.params.iter().map(|p| p.name).eq(names.split('|')));
        assert!(d.parent.is_none());
        assert!(d.setup_parameter().is_none());
        for (index, param) in d.params.iter().enumerate() {
            for value in [0., f64::from(param.default), 1.] {
                let shown = d.display(index, value);
                let label = format!("{shown}{}{}", d.unit_separator(index), d.unit(index));
                let parsed = d.parse_display(index, &label).expect("printed setting");
                assert_eq!(d.display(index, parsed), shown, "{name}, {label}");
            }
        }
        for (mode, min) in [(Mode::Clean, 8000.), (Mode::Plugin, 44_100.)] {
            assert_eq!(entry.rates(mode)?, min..=192_000.);
            for rate in [min, 47_952.048, 96_000., 192_000.] {
                assert_eq!(entry.activation_rate(rate, mode)?, rate);
                assert_eq!(entry.latency_frames(rate, mode)?, 0);
                if rate >= 44_100. {
                    assert_eq!(d.tail_at(rate), Some((rate * tail).ceil() as u32));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn new_effects_keep_dry_audio_and_automation_across_host_splits() -> Result<(), Error> {
    // Exercise the direct graph's frame clock as well as native block rendering.
    // Include enough frames for an analysis window and an actual room return.
    let left: Vec<_> = (0..5896)
        .map(|i| 0.15 * (0.054 * f64::from(i)).sin())
        .collect();
    let right: Vec<_> = (0..5896)
        .map(|i| 0.18 * (0.056 * f64::from(i)).sin())
        .collect();
    for name in ["Spit", "Friction", "Beating", "Fray", "Afterimage"] {
        let entry = find(name).expect("new effect");
        let d = entry.descriptor();
        let mut controls: Vec<_> = d.params.iter().map(|p| p.default).collect();
        let last = controls.len() - 1;
        controls[last] = 0.;
        let rate = 48_000.;
        let mut native = (d.activate)(rate);
        let mut clean = entry.prepare(rate, Mode::Clean)?;
        let mut a = (left.clone(), right.clone());
        let mut b = a.clone();
        let no_alloc = allocation_counter::measure(|| {
            native.process(rate, &controls, &mut a.0, &mut a.1);
            clean
                .process(Controls::Shared(&controls), &mut b.0, &mut b.1)
                .expect("dry");
            native.reset();
            clean.reset();
        });
        assert_eq!(
            no_alloc,
            allocation_counter::AllocationInfo::default(),
            "{name}"
        );
        assert_eq!(a.0, left, "{name}");
        assert_eq!(a.1, right, "{name}");
        assert_eq!(a, b, "{name}");
        for (start, end, setting) in [(0, 1100, 1.), (1100, 1333, 0.), (1333, left.len(), 0.83)] {
            controls.fill(setting);
            native.process(rate, &controls, &mut a.0[start..end], &mut a.1[start..end]);
            for (l, r) in b.0[start..end]
                .chunks_mut(41)
                .zip(b.1[start..end].chunks_mut(41))
            {
                clean.process(Controls::Shared(&controls), l, r)?;
            }
        }
        for (i, (x, y)) in
            a.0.iter()
                .chain(&a.1)
                .zip(b.0.iter().chain(&b.1))
                .enumerate()
        {
            assert!((x - y).abs() < 1e-12, "{name} sample {i}: {x} vs {y}");
        }
    }
    Ok(())
}
