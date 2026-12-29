//! Session and direct-processing contracts carried over from rsAirwindows v693.
#![forbid(unsafe_code)]

#[path = "variants/native.rs"]
mod native;

use airwindows_plus::{Controls, Entry, Error, Mode, find};

fn entry(name: &str) -> &'static Entry {
    find(name).expect("fork must remain in the Plus catalog")
}

#[test]
fn native_ids_still_match_existing_sessions() {
    // AU subtypes from the v693 catalog. Keys read directly from saved
    // Consolidated v437 sessions also select the standalone VST3 classes.
    for (name, key, au, auv3) in [
        (
            "ClipOnly3Mod",
            0x313f_2db7_4d2e_e854_u64,
            *b"NUJ8",
            *b"9197",
        ),
        ("Madoggy", 0x9a9c_15de_bdbd_7369, *b"3M95", *b"ILN0"),
        ("Slew4Mod", 0x92d5_f78a_cc76_bf60, *b"CBC0", *b"YNEV"),
    ] {
        let desc = entry(name).descriptor();
        assert_eq!(desc.id(), format!("rsAirwindows.{name}"));
        assert_eq!(desc.key, key.to_be_bytes());
        assert_eq!(desc.au_subtype(), au);
        assert_eq!(desc.auv3_subtype(), auv3);
    }
}

#[test]
fn variant_profiles_keep_parent_links_supported_rates_and_seed_modes() -> Result<(), Error> {
    for (name, parent, minimum) in [
        ("ClipOnly3Mod", "ClipOnly3", 8_000.),
        ("Madoggy", "Mackity", 44_100.),
        ("Slew4Mod", "Slew4", 8_000.),
    ] {
        let variant = entry(name);
        let desc = variant.descriptor();
        assert_eq!(desc.parent, Some(parent));
        assert_eq!(entry(&desc.plugin_name()).descriptor().key, desc.key);
        assert_eq!(variant.rates(Mode::Plugin)?, 44_100.0..=192_000.0);
        assert_eq!(variant.rates(Mode::Clean)?, minimum..=192_000.0);
        assert_eq!(variant.activation_rate(minimum, Mode::Clean)?, 44_100.);
        let seeded = variant.rates(Mode::Seeded(42));
        if name == "ClipOnly3Mod" {
            assert_eq!(seeded?, minimum..=192_000.0);
        } else {
            assert_eq!(seeded, Err(Error::SeedUnavailable));
        }
    }
    Ok(())
}

#[test]
fn madoggy_controls_keep_their_names_defaults_and_readouts() {
    let desc = entry("Madoggy").descriptor();
    assert_eq!(desc.setup_parameter(), Some(2));
    assert_eq!(desc.params[3].name, "Input Circuit");
    assert_eq!(desc.params[3].default, 1.);
    for (index, value, text, unit) in [
        (0, 0., "-inf", "dB"),
        (2, 2. / 3., "4×", ""),
        (3, 0., "Mackity", ""),
        (3, 1., "1202", ""),
    ] {
        assert_eq!(desc.display(index, value), text);
        assert_eq!(desc.unit(index), unit);
        let label = format!("{text}{}{unit}", desc.unit_separator(index));
        let parsed = desc.parse_display(index, &label).expect("readable setting");
        assert_eq!(desc.display(index, parsed), text);
    }
}

#[test]
fn madoggy_setup_changes_latency_in_both_modes() -> Result<(), Error> {
    let entry = entry("Madoggy");
    assert_eq!(
        entry
            .prepare(32_000., Mode::Clean)
            .expect_err("native rate"),
        Error::UnsupportedRate
    );
    for mode in [Mode::Plugin, Mode::Clean] {
        let mut processor = entry.prepare(48_000., mode)?;
        assert_eq!(processor.latency_frames(), 80);
        for (setting, delay) in [(0., 0), (1. / 3., 64), (2. / 3., 80), (1., 84)] {
            for circuit in [0., 1.] {
                let values = [0.5, 1., setting, circuit];
                let controls = Controls::Shared(&values);
                assert_eq!(
                    entry.configured_latency_frames(48_000., mode, controls)?,
                    delay
                );
                processor.process_frame([0.; 2], controls)?;
                assert_eq!(processor.latency_frames(), delay);
            }
        }
        processor.reset();
        assert_eq!(processor.latency_frames(), 80);
    }
    Ok(())
}

#[test]
fn clip_only_seed_changes_overloads_and_replays_after_reset() -> Result<(), Error> {
    let clip = entry("ClipOnly3Mod");
    let controls = Controls::Shared(&[0.]);
    let input = [0., 1.4, -1.2, 0.7, 1.3, -0.1, 0.4, 0.];
    let render = |mode| {
        let mut processor = clip.prepare(44_100., mode)?;
        let (mut left, mut right) = (input, input.map(|x| -x));
        processor.process(controls, &mut left, &mut right)?;
        processor.reset();
        for (i, x) in input.into_iter().enumerate() {
            let replay = processor.process_frame([x, -x], controls)?;
            assert_eq!(
                replay.map(f64::to_bits),
                [left[i], right[i]].map(f64::to_bits)
            );
        }
        Ok::<_, Error>([left, right])
    };
    let clean = render(Mode::Clean)?;
    assert_eq!(render(Mode::Seeded(0))?, clean);
    assert_ne!(render(Mode::Seeded(0x82f7_3625))?, clean);
    Ok(())
}
