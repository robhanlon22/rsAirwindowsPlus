//! Independent checks for the sliding spectrum and its stereo controls.
#![forbid(unsafe_code)]

use airwindows_plus::{Controls, Entry, Error, Mode, find};
use std::f64::consts::TAU;

const CRUSH: [f32; 6] = [1., 0.5, 0., 1., 0., 0.36];

fn entry() -> &'static Entry {
    find("SpectralRuin").expect("SpectralRuin in the Plus catalog")
}

// Recompute every bin from the input, newest sample first. The inverse at
// index zero is just the mean of the coefficients, including negative bins.
fn clipped_dft(history: &[[f64; 2]], n: usize, gain: f64) -> [f64; 2] {
    let mut output = [0.; 2];
    for k in 0..n {
        let mut re = [0.; 2];
        let mut im = [0.; 2];
        for (lag, frame) in history.iter().rev().take(n).enumerate() {
            let (s, c) = (TAU * (lag * k) as f64 / n as f64).sin_cos();
            for ch in 0..2 {
                re[ch] += c * gain * frame[ch];
                im[ch] -= s * gain * frame[ch];
            }
        }
        let divisor = re[0].hypot(im[0]).max(re[1].hypot(im[1])).max(1.);
        for ch in 0..2 {
            output[ch] += re[ch] / divisor;
        }
    }
    output.map(|x| x / n as f64)
}

fn signal(len: usize) -> Vec<[f64; 2]> {
    (0..len)
        .map(|i| {
            let t = i as f64;
            let scale = if i < 16 { 0.0001 } else { 0.3 };
            let pair = [(0.003 * t * t).cos(), (0.17 * t).sin() + (0.021 * t).sin()];
            pair.map(|sample| f64::from((scale * sample) as f32))
        })
        .collect()
}

#[test]
fn driven_prototype_matches_fresh_stereo_dfts_at_both_precisions() {
    // The 48 kHz example used exactly 64x gain and 256 samples of history.
    // At 44.1 kHz the highest positive bin has a partner, unlike Nyquist.
    for (rate, n) in [(48_000., 256), (44_100., 235)] {
        let input = signal(4 * n + 1);
        let (mut left, mut right): (Vec<_>, Vec<_>) = input.iter().map(|&[l, r]| (l, r)).unzip();
        let (mut single_l, mut single_r) = (left.clone(), right.clone());
        let mut fx = (entry().descriptor().activate)(rate);
        fx.process(rate, &CRUSH, &mut left, &mut right);
        fx.reset();
        fx.process_f32(rate, &CRUSH, &mut single_l, &mut single_r);
        for i in [0, 8, 16, 41, n - 1, n, n + 1, 2 * n - 1, 3 * n + 9, 4 * n] {
            let expected = clipped_dft(&input[..=i], n, 64.);
            for (actual, tolerance) in [
                ([left[i], right[i]], 1e-10),
                ([single_l[i], single_r[i]], 6e-8),
            ] {
                for (got, want) in actual.into_iter().zip(expected) {
                    assert!(
                        (got - want).abs() < tolerance,
                        "{rate} Hz, frame {i}: {got} vs {want}"
                    );
                }
            }
        }
    }
}

#[test]
fn bin_centers_collapse_while_half_bin_tones_survive() -> Result<(), Error> {
    for (rate, tune, period, bins) in [
        (8_000., 0.5, 43, 43),
        (44_100., 0.5, 235, 235),
        (48_000., 0.5, 256, 256),
        (48_000., 0., 1024, 512),
        (96_000., 0.75, 256, 256),
        (192_000., 1., 256, 128),
    ] {
        let mut fx = entry().prepare(rate, Mode::Clean)?;
        for bin in [2., 2.5] {
            fx.reset();
            let mut energy = 0.;
            for i in 0..3 * period {
                let x = (TAU * bin * f64::from(i) / f64::from(period)).cos();
                let [l, r] =
                    fx.process_frame([x, -x], Controls::Shared(&[0., tune, 0., 1., 0., 0.36]))?;
                assert_eq!(l, -r);
                if i >= period {
                    energy += l * l;
                }
            }
            // Two periods of either input have energy equal to the period.
            // Clipping limits each lane to two coefficients of magnitude 1.
            let gain = (energy / f64::from(period)).sqrt();
            if bin == 2. {
                assert!(
                    (gain - 2. / f64::from(bins)).abs() < 1e-10,
                    "{rate} Hz: {gain}"
                );
            } else {
                assert!((0.68..0.73).contains(&gain), "{rate} Hz: {gain}");
            }
        }
    }
    Ok(())
}

#[test]
fn long_windows_match_independent_interleaved_transforms() -> Result<(), Error> {
    // Compare each lane with an ordinary single-window processor at 48 kHz.
    // Include a partial final turn so any discarded or duplicated frame shows.
    for (rate, tune, lanes, bins, reference_tune) in [
        (48_000., 0., 2, 512, 0.25),
        (96_000., 0.25, 4, 256, 0.5),
        (192_000., 0., 32, 128, 0.75),
    ] {
        let input = signal(2 * lanes * bins + 31);
        let (mut left, mut right): (Vec<_>, Vec<_>) = input.iter().map(|&[l, r]| (l, r)).unzip();
        let mut fx = entry().prepare(rate, Mode::Plugin)?;
        fx.process(
            Controls::Shared(&[1., tune, 0.75, 1., 0., 0.36]),
            &mut left,
            &mut right,
        )?;
        let mut reference = entry().prepare(48_000., Mode::Clean)?;
        for lane in 0..lanes {
            reference.reset();
            for i in (lane..input.len()).step_by(lanes) {
                let expected = reference.process_frame(
                    input[i],
                    Controls::Shared(&[1., reference_tune, 0.75, 1., 0., 0.36]),
                )?;
                assert_eq!([left[i], right[i]], expected, "{rate} Hz, frame {i}");
            }
        }
    }
    Ok(())
}

#[test]
fn impulse_is_immediate_and_future_input_cannot_change_the_prefix() {
    let rate = 48_000.;
    let mut fx = (entry().descriptor().activate)(rate);
    let mut render = |input: &[[f64; 2]]| {
        let (mut left, mut right): (Vec<_>, Vec<_>) = input.iter().map(|&[l, r]| (l, r)).unzip();
        // Even if a host offers the entire callback, there is no lookahead.
        fx.scan_block(&mut input.iter().copied());
        fx.process(rate, &CRUSH, &mut left, &mut right);
        fx.reset();
        [left, right]
    };
    let mut input = signal(913);
    input[0] = [1. / 64., -0.5 / 64.];
    let full = render(&input);
    assert_eq!([full[0][0], full[1][0]], [1., -0.5]);
    for (whole, prefix) in full.iter().zip(render(&input[..413])) {
        assert_eq!(&whole[..413], prefix);
    }
}

#[test]
fn moving_controls_are_block_independent_and_reset_restores_dry() -> Result<(), Error> {
    let mut fx = entry().prepare(48_000., Mode::Plugin)?;
    let mut per_frame = entry().prepare(48_000., Mode::Clean)?;
    let input = signal(4096);
    let mut left = vec![0.; 512];
    let mut right = left.clone();
    let activity = allocation_counter::measure(|| {
        for (block, chunk) in input.as_chunks::<512>().0.iter().enumerate() {
            let position = block as f32 / 7.;
            let setting = [
                1. - position,
                position,
                position,
                1.,
                position,
                1. - position,
            ];
            let controls = Controls::Shared(&setting);
            for ((l, r), &[a, b]) in left.iter_mut().zip(&mut right).zip(chunk) {
                (*l, *r) = (a, b);
            }
            fx.process(controls, &mut left, &mut right).unwrap();
            for ((&l, &r), &frame) in left.iter().zip(&right).zip(chunk) {
                let expected = per_frame.process_frame(frame, controls).unwrap();
                assert_eq!([l, r], expected);
                assert!(l.is_finite() && r.is_finite());
            }
        }
        for (i, &frame) in input[..1024].iter().enumerate() {
            let tune = 1. - i as f32 / 1023.;
            let controls = [1., tune, 0.75, 1., tune, 1. - tune];
            let pair = fx
                .process_frame(frame, Controls::Shared(&controls))
                .unwrap();
            assert!(pair.iter().all(|x| x.is_finite()));
        }
        fx.reset();
        per_frame.reset();
        for &frame in &input[..256] {
            let controls = Controls::Shared(&[1., 0.25, 1., 0., 1., 0.36]);
            assert_eq!(fx.process_frame(frame, controls).unwrap(), frame);
            assert_eq!(per_frame.process_frame(frame, controls).unwrap(), frame);
        }
    });
    assert_eq!(activity, allocation_counter::AllocationInfo::default());
    Ok(())
}

#[test]
fn wet_mix_loads_immediately_and_blends_the_running_spectrum() -> Result<(), Error> {
    let mut fx = entry().prepare(48_000., Mode::Plugin)?;
    let dry = [2., -1.];
    let mixed = fx.process_frame(dry, Controls::Shared(&[1., 0.5, 0., 0.25, 0., 0.36]))?;
    assert_eq!(mixed, [1.75, -0.875]);

    fx.reset();
    for _ in 0..256 {
        assert_eq!(
            fx.process_frame(dry, Controls::Shared(&[1., 0.5, 0., 0., 0., 0.36]))?,
            dry
        );
    }
    // The dry path stays unclipped. The wet DC bin is already at its
    // settled level when the three-millisecond fade begins.
    for i in 1..=144 {
        let [l, r] = fx.process_frame(dry, Controls::Shared(&CRUSH))?;
        let expected = 2. + (1. / 256. - 2.) * f64::from(i) / 144.;
        assert!((l - expected).abs() < 1e-10);
        assert_eq!(r, -0.5 * l);
    }
    Ok(())
}

#[test]
fn tune_cancels_inaudible_moves_and_keeps_the_latest_edit_during_a_fade() -> Result<(), Error> {
    let mut fx = entry().prepare(48_000., Mode::Clean)?;
    // Saturated DC gives a settled level of 1/N for each window length.
    let mut tick = |tune| {
        let frame = fx.process_frame([0.5; 2], Controls::Shared(&[0., tune, 0., 1., 0., 0.36]))?;
        Ok::<_, Error>(frame[0])
    };
    for _ in 0..256 {
        tick(0.5)?;
    }
    tick(0.)?;
    for _ in 0..1600 {
        assert!((tick(0.5)? - 1. / 256.).abs() < 1e-12);
    }

    // Retune again halfway through the audible 3 ms crossfade. A request
    // during the fade must neither jump nor strand the old selection.
    let mut previous = 1. / 256.;
    let mut peak = 0_f64;
    for i in 0..512 {
        let sample = tick(if i < 64 + 72 { 1. } else { 0.75 })?;
        assert!((sample - previous).abs() <= (1. / 64. - 1. / 256.) / 144. + 1e-12);
        peak = peak.max(sample);
        previous = sample;
    }
    assert!((peak - 1. / 64.).abs() < 1e-12);
    assert!((previous - 1. / 128.).abs() < 1e-12);
    Ok(())
}

#[test]
fn ruin_folds_magnitude_then_turns_phase_on_both_channels() -> Result<(), Error> {
    let mut fx = entry().prepare(48_000., Mode::Clean)?;
    // At radius 2 a half turn of the knob folds to silence. Full Ruin
    // rotates each positive bin a quarter cycle, giving the impulse response
    // of a discrete Hilbert transform. Its even taps vanish.
    for (ruin, phase_mix, folded) in [(0.5, 0., 1.), (0.75, 0.5, 0.), (1., 1., -1.)] {
        let settings = [0., 0.5, ruin, 1., 0., 0.36];
        let controls = Controls::Shared(&settings);
        fx.reset();
        for i in 0..=256 {
            let input = if i == 0 { [2., -1.] } else { [0.; 2] };
            let [l, r] = fx.process_frame(input, controls)?;
            let expected = if i % 2 == 0 {
                0.
            } else {
                phase_mix * 2. / (256. * (std::f64::consts::PI * f64::from(i) / 256.).tan())
            };
            assert!((l - expected).abs() < 1e-12, "Ruin {ruin}, tap {i}");
            assert_eq!(r, -0.5 * l);
        }
        fx.reset();
        assert_eq!(fx.process_frame([3.; 2], controls)?, [folded; 2]);
    }
    Ok(())
}

#[test]
fn overloaded_bins_cannot_outlive_the_reported_tail() {
    let rate = 48_000.;
    let desc = entry().descriptor();
    let tail = desc.tail_at(rate).expect("bounded history") as usize;
    let mut fx = (desc.activate)(rate);
    let mut left = vec![0.; 4 + tail + 1024];
    let mut right = left.clone();
    // Subtracting several large complex contributions can leave a residue
    // after the last nonzero sample has left the analysis window.
    let peak = f64::from(f32::MAX);
    left[..4].copy_from_slice(&[peak, -0.5 * peak, 0.25 * peak, 0.75 * peak]);
    right[..4].copy_from_slice(&[0.5 * peak, -0.25 * peak, 0.5 * peak, -0.5 * peak]);
    fx.process(rate, &[1., 0., 1., 1., 0., 0.36], &mut left, &mut right);
    for samples in [left, right] {
        assert!(samples.iter().all(|x| x.abs() <= 1.));
        assert!(samples[4 + tail..].iter().all(|&x| x == 0.));
    }
}
