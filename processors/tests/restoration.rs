//! Compare the live controls with the offline signed-bass prototype.
#![forbid(unsafe_code)]

use airwindows_plus::find;
use std::f64::consts::TAU;

const RATE: f64 = 48_000.;

fn tone(i: usize) -> f64 {
    (i as f64 * TAU * 70. / RATE).cos()
}

// A centered bass note and independent noise in each channel. Quantize once
// so both host precisions receive exactly the same signal.
fn stimulus(n: usize) -> [Vec<f64>; 2] {
    let mut seed = 46_u32;
    let mut sample = |i| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (f64::from(seed >> 16) - 32_768.) / 1_048_576.;
        f64::from((0.125 * tone(i) + noise) as f32)
    };
    let (left, right) = (0..n).map(|i| (sample(i), sample(i))).unzip();
    [left, right]
}

fn render(n: usize, wet: f32, restore: f32, link: f32, single: bool) -> [Vec<f64>; 2] {
    let desc = find("SpectralRuin").expect("spectral clipper").descriptor();
    let mut fx = (desc.activate)(RATE);
    let params = [1., 0.5, 1., wet, restore, link];
    let [mut left, mut right] = stimulus(n);
    if single {
        fx.process_f32(RATE, &params, &mut left, &mut right);
    } else {
        fx.process(RATE, &params, &mut left, &mut right);
    }
    [left, right]
}

#[test]
fn link_matches_the_v6_signed_renders_at_both_precisions() {
    // Frozen v6 ruin_shape signed 1 1 0.5 {0, 0.36, 1}, before listening trims.
    // Include a startup frame, the first replacement and a later turn.
    for (link, samples) in [
        (
            0.,
            [
                [0.0558496265505, 0.0839310998653],
                [-0.0057159534184, 0.0022002295493],
                [0.0256196548477, 0.0319453091623],
            ],
        ),
        (
            0.36,
            [
                [0.0659651883228, 0.0653941393723],
                [0.0075235147243, 0.0146142329992],
                [0.0471154565578, 0.0383850422917],
            ],
        ),
        (
            1.,
            [
                [0.0839484092513, 0.0324395429403],
                [0.0310603469780, 0.0366835724657],
                [0.0853302151535, 0.0498334567441],
            ],
        ),
    ] {
        // The host stores Link as f32. The original example used f64.
        for (single, tolerance) in [(false, 2e-9), (true, 1e-8)] {
            let output = render(523, 1., 1., link, single);
            for (i, expected) in [40_usize, 256, 522].into_iter().zip(samples) {
                for (channel, want) in output.iter().zip(expected) {
                    let got = channel[i];
                    assert!(
                        (got - want).abs() < tolerance,
                        "Link {link}, frame {i}, single={single}, got {got}, expected {want}"
                    );
                }
            }
        }
    }
}

#[test]
fn restore_blends_the_running_wet_signals_before_dry_wet() {
    let dry = stimulus(1024);
    let raw = render(1024, 1., 0., 0.36, false);
    let signed = render(1024, 1., 1., 0.36, false);
    let mix = render(1024, 0.25, 0.5, 0.36, false);
    for ch in 0..2 {
        for i in 0..1024 {
            let expected = 0.75 * dry[ch][i] + 0.125 * (raw[ch][i] + signed[ch][i]);
            assert!((mix[ch][i] - expected).abs() < 1e-12, "frame {i}");
        }
    }
}

#[test]
fn signed_bass_recovers_the_note_at_full_ruin() {
    // Project onto the original 70 Hz waveform over seven whole cycles.
    // A level change alone cannot improve this normalized correlation.
    for restore in [0., 1.] {
        for channel in render(512 + 4800, 1., restore, 0.36, false) {
            let mut dot = 0.;
            let mut energy = 0.;
            for (i, x) in channel.into_iter().enumerate().skip(512) {
                dot += x * tone(i);
                energy += x * x;
            }
            let correlation = dot / (2400. * energy).sqrt();
            if restore == 0. {
                assert!(correlation.abs() < 0.05, "{correlation}");
            } else {
                assert!(correlation > 0.3, "{correlation}");
            }
        }
    }
}

#[test]
fn automation_keeps_both_upper_envelopes_warm_through_dry_and_raw_passages() {
    let desc = find("SpectralRuin").unwrap().descriptor();
    let mut fx = (desc.activate)(RATE);
    let mut raw = (desc.activate)(RATE);
    let mut separate = (desc.activate)(RATE);
    let mut linked = (desc.activate)(RATE);
    let [left, right] = stimulus(2048);
    // Leave each endpoint idle for longer than a ramp, then hear it
    // immediately. Every 3 ms fade must follow the running references.
    let mut previous = [0., 0., 1.];
    for (step, target) in [
        previous,
        [1., 1., 0.],
        [1., 1., 1.],
        [1., 0., 0.],
        [1., 1., 1.],
        [1., 1., 0.],
        [0., 1., 1.],
        [1., 1., 0.],
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..256 {
            let i = 256 * step + j;
            let tick = |processor: &mut dyn airwindows_dsp::Effect,
                        [wet, restore, link]: [f32; 3]| {
                let (mut l, mut r) = ([left[i]], [right[i]]);
                processor.process(RATE, &[1., 0.5, 1., wet, restore, link], &mut l, &mut r);
                [l[0], r[0]]
            };
            let actual = tick(&mut *fx, target);
            let a = tick(&mut *raw, [1., 0., 0.]);
            let b = tick(&mut *separate, [1., 1., 0.]);
            let c = tick(&mut *linked, [1., 1., 1.]);
            let fade = (j + 1).min(144) as f64 / 144.;
            let [wet, restore, link] = std::array::from_fn(|k| {
                f64::from(previous[k]) * (1. - fade) + f64::from(target[k]) * fade
            });
            for (ch, dry) in [left[i], right[i]].into_iter().enumerate() {
                let signed = b[ch] + link * (c[ch] - b[ch]);
                let processed = a[ch] + restore * (signed - a[ch]);
                let expected = dry + wet * (processed - dry);
                assert!((actual[ch] - expected).abs() < 1e-12, "frame {i}");
            }
        }
        previous = target;
    }
}

#[test]
fn restoration_is_causal_and_clears_after_overload_at_all_rates() {
    let desc = find("SpectralRuin").unwrap().descriptor();
    let mut fx = (desc.activate)(RATE);
    let settings = [1., 0., 0., 1., 1., 0.36];
    for rate in [
        8_000., 16_000., 22_050., 44_100., 48_000., 96_000., 192_000.,
    ] {
        let tail = desc.tail_at(rate).unwrap() as usize;
        let mut left = vec![0.; tail + 300];
        let mut right = left.clone();
        left[0] = 0.25;
        right[0] = -0.125;
        left[40] = f64::from(f32::MAX);
        right[40] = -left[40];
        fx.process(rate, &settings, &mut left, &mut right);
        assert!(left[0] > 0. && right[0] < 0.);
        for samples in [&left, &right] {
            assert!(samples.iter().all(|x| x.is_finite()));
            assert!(samples[41 + tail..].iter().all(|&x| x == 0.), "{rate} Hz");
        }
        fx.reset();
        let mut prefix = [0.; 40];
        let mut other = prefix;
        prefix[0] = 0.25;
        other[0] = -0.125;
        fx.process(rate, &settings, &mut prefix, &mut other);
        assert_eq!(prefix, left[..40]);
        assert_eq!(other, right[..40]);
    }
}
