//! Native rate probes from rsAirwindows v693. Run against the staged Plus
//! bundles so a same-named plug-in from a previous installation cannot pass.
use super::entry;
use airwindows_host::Vst3;
use std::{env, f64::consts::TAU, path::PathBuf};

const RATES: [usize; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

fn load(name: &str) -> Vst3<'static> {
    let root = env::var_os("RSAIRWINDOWS_BUNDLES").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist"),
        PathBuf::from,
    );
    Vst3::from_bundle(&root.join("vst3"), entry(name).descriptor(), 4096)
        .expect("package the Plus VST3 bundles first")
}

#[test]
#[ignore = "requires packaged Plus VST3 bundles"]
fn clip_only_keeps_its_driven_gain_at_every_rate() {
    let mut fx = load("ClipOnly3Mod");
    for process in [Vst3::process, Vst3::process_f32] {
        for rate in RATES {
            fx.reset();
            let n = rate / 10;
            let phase: Vec<_> = (0..n)
                .map(|i| (TAU * 6010. * i as f64 / rate as f64).sin_cos())
                .collect();
            let (mut l, mut r): (Vec<_>, Vec<_>) = phase
                .iter()
                .cycle()
                .take(3 * n)
                .map(|&(sin, cos)| (2. * sin, 1.7 * cos))
                .unzip();
            for (left, right) in l.chunks_mut(317).zip(r.chunks_mut(317)) {
                process(&mut fx, rate as f64, &[0.], left, right);
            }
            // The 44.1 kHz reference measures the fundamental. Higher
            // harmonics alias differently on each host grid.
            let (mut a, mut b) = (0., 0.);
            for (&x, &(sin, cos)) in l[2 * n..].iter().zip(&phase) {
                a += x * sin;
                b += x * cos;
            }
            let gain = 20. * (a.hypot(b) / n as f64).log10();
            assert!((gain + 4.981).abs() < 0.03, "{rate} Hz gave {gain} dB");
            assert!(r.iter().all(|x| x.is_finite()));
        }
    }
}

#[test]
#[ignore = "requires packaged Plus VST3 bundles"]
fn unclipped_samples_keep_full_bandwidth_and_exact_delay() {
    let desc = entry("ClipOnly3Mod").descriptor();
    let mut fx = load(desc.name);
    for process in [Vst3::process, Vst3::process_f32] {
        for rate in [
            44100., 47933.625, 48000., 88199., 88200., 96000., 132300., 176400., 192000.,
        ] {
            fx.reset();
            let delay = desc.latency_at(rate) as usize;
            assert_eq!(delay, (rate / 44100.).ceil() as usize);
            let dry: [f64; 257] = std::array::from_fn(|i| if i % 2 == 0 { 0.875 } else { -0.75 });
            let (mut l, mut r) = (dry, dry.map(|x| -x * 0.5));
            for (left, right) in l.chunks_mut(7).zip(r.chunks_mut(7)) {
                process(&mut fx, rate, &[0.], left, right);
            }
            assert!(l[..delay].iter().chain(&r[..delay]).all(|&x| x == 0.));
            for (i, (&a, &b)) in l[delay..].iter().zip(&r[delay..]).enumerate() {
                assert_eq!((a, b), (dry[i], -dry[i] * 0.5), "{rate} Hz");
            }
        }
    }
}

fn multitone(rate: usize, level: f64, offset: f64) -> Vec<f64> {
    (0..rate * 3 / 10)
        .map(|i| {
            [50., 230., 1290., 5070., 11030.]
                .iter()
                .enumerate()
                .map(|(n, hz)| {
                    level * (TAU * hz * i as f64 / rate as f64 + n as f64 * offset).sin()
                })
                .sum()
        })
        .collect()
}

fn energy(signal: &[f64]) -> f64 {
    signal.iter().map(|x| x * x).sum()
}

#[test]
#[ignore = "requires packaged Plus VST3 bundles"]
fn five_tone_response_matches_the_design_rate() {
    for (name, controls, expected, tolerance) in [
        ("Madoggy", &[0.68, 0.68, 2. / 3., 1.][..], 13.562, 0.12),
        ("Slew4Mod", &[0.68], -2.221, 0.08),
    ] {
        let mut fx = load(name);
        for rate in RATES {
            let input = multitone(rate, 0.07, 0.917);
            let start = rate / 5;
            for process in [Vst3::process, Vst3::process_f32] {
                fx.reset();
                let mut left = input.clone();
                let mut right = multitone(rate, 0.062, -0.817);
                for (l, r) in left.chunks_mut(512).zip(right.chunks_mut(512)) {
                    process(&mut fx, rate as f64, controls, l, r);
                }
                let db = 10. * (energy(&left[start..]) / energy(&input[start..])).log10();
                assert!(
                    (db - expected).abs() < tolerance,
                    "{name} at {rate} Hz gave {db} dB"
                );
            }
        }
    }
}

#[test]
#[ignore = "requires packaged Plus VST3 bundles"]
fn slew_curvature_windows_keep_their_top_octave_notches() {
    let desc = entry("Slew4Mod").descriptor();
    let mut fx = load(desc.name);
    // A hot carrier saturates the second-difference envelope and leaves
    // just the fully engaged moving averages and fractional stage.
    for (amount, hz, reference) in [(0.68, 15070., -52.35), (0.57, 19650., -6.11)] {
        for rate in RATES {
            let fs = rate as f64;
            let n = rate / 10;
            let lag = desc.latency_at(fs) as usize;
            for process in [Vst3::process, Vst3::process_f32] {
                fx.reset();
                let (mut l, mut r): (Vec<_>, Vec<_>) = (0..3 * n + lag)
                    .map(|i| {
                        let (s, c) = (TAU * hz * (i % n) as f64 / fs).sin_cos();
                        (0.5 * s, 0.41 * c)
                    })
                    .unzip();
                for (left, right) in l.chunks_mut(257).zip(r.chunks_mut(257)) {
                    process(&mut fx, fs, &[amount], left, right);
                }
                let db = 10. * (8. * energy(&l[2 * n + lag..]) / n as f64).log10();
                assert!(
                    (db - reference).abs() < 0.12,
                    "{rate} Hz, {hz} Hz gave {db} dB"
                );
            }
        }
    }
}

#[test]
#[ignore = "requires packaged Plus VST3 bundles"]
fn a_slew_edit_on_the_first_silent_frame_cannot_replay_the_attack() {
    let desc = entry("Slew4Mod").descriptor();
    let mut fx = load(desc.name);
    let controls = [desc.params[0].default];
    for rate in [44100., 48000., 96000., 192000.] {
        let lag = desc.latency_at(rate) as usize;
        let warm = 2 * lag + (rate * 0.019) as usize;
        let len = 2 * lag + (rate * 0.008) as usize;
        for process in [Vst3::process, Vst3::process_f32] {
            let [baseline, changed] = [controls, [1.]].map(|first| {
                fx.reset();
                let (mut l, mut r): (Vec<_>, Vec<_>) = (0..warm)
                    .map(|i| {
                        let w = TAU * (i as f64 - warm as f64) / rate;
                        (
                            0.22 * (137. * w).sin()
                                + 0.18 * (1597. * w).cos()
                                + 0.13 * (4171. * w).cos(),
                            -0.28 * (619. * w).cos() + 0.11 * (10347. * w).sin(),
                        )
                    })
                    .unzip();
                for (a, b) in l.chunks_mut(1024).zip(r.chunks_mut(1024)) {
                    process(&mut fx, rate, &controls, a, b);
                }
                let (mut l, mut r) = (vec![0.; len], vec![0.; len]);
                process(&mut fx, rate, &first, &mut l[..1], &mut r[..1]);
                process(&mut fx, rate, &controls, &mut l[1..], &mut r[1..]);
                [l, r]
            });
            for (a, b) in baseline.into_iter().zip(changed) {
                let mut previous = 0.;
                for (x, y) in a.into_iter().zip(b) {
                    let difference = x - y;
                    assert!(
                        (difference - previous).abs() < 0.006,
                        "{rate} Hz, {previous} to {difference}"
                    );
                    previous = difference;
                }
            }
        }
    }
}
