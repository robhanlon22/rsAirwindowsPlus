//! Independent checks for the sliding spectrum and its stereo controls.
#![forbid(unsafe_code)]

use airwindows_plus::{Controls, Entry, Error, Mode, find};
use std::f64::consts::TAU;

const CRUSH: [f32; 4] = [1., 0.5, 0., 1.];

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
    for (rate, tune, n) in [
        (8_000., 0.5, 43),
        (44_100., 0.5, 235),
        (48_000., 0.5, 256),
        (48_000., 0., 1024),
        (96_000., 0.75, 256),
        (192_000., 1., 256),
    ] {
        let mut fx = entry().prepare(rate, Mode::Clean)?;
        for bin in [2., 2.5] {
            fx.reset();
            let mut energy = 0.;
            for i in 0..3 * n {
                let x = (TAU * bin * i as f64 / n as f64).cos();
                let [l, r] = fx.process_frame([x, -x], Controls::Shared(&[0., tune, 0., 1.]))?;
                assert_eq!(l, -r);
                if i >= n {
                    energy += l * l;
                }
            }
            // Two complete windows of either input tone have energy N.
            let gain = (energy / n as f64).sqrt();
            if bin == 2. {
                assert!((gain - 2. / n as f64).abs() < 1e-10, "{rate} Hz: {gain}");
            } else {
                assert!((0.68..0.73).contains(&gain), "{rate} Hz: {gain}");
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
        for (block, chunk) in input.chunks_exact(512).enumerate() {
            let position = block as f32 / 7.;
            let setting = [1. - position, position, position, 1.];
            let controls = Controls::Shared(&setting);
            for ((l, r), &[a, b]) in left.iter_mut().zip(&mut right).zip(chunk) {
                (*l, *r) = (a, b);
            }
            fx.process(controls, &mut left, &mut right).unwrap();
            for ((&l, &r), &frame) in left.iter().zip(&right).zip(chunk) {
                let expected = per_frame.process_frame(frame, controls).unwrap();
                assert_eq!([l, r], expected);
                assert!(l.abs() <= 1. && r.abs() <= 1.);
            }
        }
        for (i, &frame) in input[..1024].iter().enumerate() {
            let tune = 1. - i as f32 / 1023.;
            let controls = [1., tune, 0.75, 1.];
            let pair = fx
                .process_frame(frame, Controls::Shared(&controls))
                .unwrap();
            assert!(pair.iter().all(|x| x.abs() <= 1.));
        }
        fx.reset();
        per_frame.reset();
        for &frame in &input[..256] {
            let controls = Controls::Shared(&[1., 0.25, 1., 0.]);
            assert_eq!(fx.process_frame(frame, controls).unwrap(), frame);
            assert_eq!(per_frame.process_frame(frame, controls).unwrap(), frame);
        }
    });
    assert_eq!(activity, allocation_counter::AllocationInfo::default());
    Ok(())
}

#[test]
fn ruin_changes_the_sound_preserves_channel_ratio_and_decays() -> Result<(), Error> {
    let rate = 48_000.;
    let mut fx = entry().prepare(rate, Mode::Clean)?;
    let mut clipped = entry().prepare(rate, Mode::Clean)?;
    let controls = Controls::Shared(&[1., 0.5, 1., 1.]);
    let mut difference = 0.;
    for [x, _] in signal(768) {
        let sample = [x, -0.5 * x];
        let [l, r] = fx.process_frame(sample, controls)?;
        let [reference, _] = clipped.process_frame(sample, Controls::Shared(&CRUSH))?;
        assert!((0.5 * l + r).abs() < 1e-12);
        difference += (l - reference).abs();
    }
    assert!(difference > 1.);
    let tail = entry().descriptor().tail_at(rate).expect("bounded history");
    for _ in 0..tail {
        fx.process_frame([0.; 2], controls)?;
    }
    assert_eq!(fx.process_frame([0.; 2], controls)?, [0.; 2]);
    Ok(())
}
