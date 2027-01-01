//! Compare interaction against full forward and inverse transforms, without using the
//! sliding sums, filter helpers, or current-sample inverse in the plug-in.
#![forbid(unsafe_code)]

use airwindows_plus::{Controls, Error, Mode, find};
use rustfft::{FftPlanner, num_complex::Complex64};
use std::f64::consts::TAU;

fn waves(i: usize) -> [f64; 2] {
    let t = i as f64;
    [0.12 * (0.059 * t).sin(), 0.16 * (0.223 * t).cos()]
}

#[test]
fn sample_return_is_the_joint_nonlinearity_less_both_solos() -> Result<(), Error> {
    let entry = find("Friction").expect("interaction");
    let mut fx = entry.prepare(48_000., Mode::Clean)?;
    let curve = |x: f64| -x / x.hypot(1.);
    for [a, b] in (0..300).map(waves) {
        let y = fx.process_frame([a, b], Controls::Shared(&[1., 0.5, 0.5, 0., 1.]))?;
        let want = (curve(8. * (a + b)) - curve(8. * a) - curve(8. * b)) / 8_f64.sqrt();
        assert!((y[0] - want).abs() < 1e-14);
        assert_eq!(y[0], y[1]);
    }
    Ok(())
}

#[test]
fn spectral_return_matches_three_independent_complex_saturations() -> Result<(), Error> {
    let entry = find("Friction").expect("interaction");
    for (rate, n) in [(8000., 21), (44_100., 118), (48_000., 128), (192_000., 128)] {
        let mut fx = entry.prepare(rate, Mode::Clean)?;
        let mut plan = FftPlanner::<f64>::new();
        let fft = plan.plan_fft_forward(n);
        let ifft = plan.plan_fft_inverse(n);
        let mut history = vec![[0., 0.]; n];
        let scale = (n as f64).sqrt();
        for i in 0..3 * n {
            let pair = waves(i);
            history.rotate_left(1);
            history[n - 1] = pair;
            // Compute each complete waveform, then subtract only at the output.
            let shape = |ga: f64, gb: f64| {
                let mut data: Vec<_> = history
                    .iter()
                    .map(|&[a, b]| Complex64::new((ga * a + gb * b) * 8. / scale, 0.))
                    .collect();
                fft.process(&mut data);
                for z in &mut data {
                    *z = -*z / (1. + z.norm_sqr()).sqrt();
                }
                ifft.process(&mut data);
                data[n - 1].re / (scale * 8_f64.sqrt())
            };
            let want = shape(1., 1.) - shape(1., 0.) - shape(0., 1.);
            assert!(want.abs() < 0.8);
            let y = fx.process_frame(pair, Controls::Shared(&[1., 0.5, 0.5, 1., 1.]))?;
            assert!((y[0] - want).abs() < 1e-12, "{rate} at {i}: {y:?} {want}");
            assert_eq!(y[0], y[1]);
        }
    }
    Ok(())
}

#[test]
fn either_source_alone_nulls_as_soon_as_the_other_leaves_the_window() -> Result<(), Error> {
    let entry = find("Friction").expect("interaction");
    for spec in [0., 0.4, 1.] {
        for missing in [0, 1] {
            let mut fx = entry.prepare(48_000., Mode::Plugin)?;
            let controls = [1., 0.5, 0.8, spec, 1.];
            for i in 0..600 {
                let mut pair = waves(i);
                if !(201..295).contains(&i) {
                    pair[missing] = 0.;
                }
                let y = fx.process_frame(pair, Controls::Shared(&controls))?;
                if i < 201 || i >= 295 + if spec == 0. { 0 } else { 127 } {
                    assert_eq!(y, [0.; 2], "{spec} solo at {i}");
                }
            }
        }
    }
    Ok(())
}

#[test]
fn switching_from_bands_to_separate_inputs_releases_the_split_history() -> Result<(), Error> {
    let mut fx = find("Friction")
        .expect("interaction")
        .prepare(48_000., Mode::Plugin)?;
    for i in 0..1200 {
        let input = [(TAU * 480. * f64::from(i) / 48_000.).cos() * 0.2, 0.];
        let route = if i < 512 { 0. } else { 1. };
        let y = fx.process_frame(input, Controls::Shared(&[route, 0.5, 0.6, 1., 1.]))?;
        if i < 512 {
            assert_eq!(y[1], 0.);
        }
        if i == 400 {
            assert!(y[0].abs() > 0.001);
        }
        if i >= 512 + 144 + 128 {
            assert_eq!(y, [0.; 2]);
        }
    }
    Ok(())
}

#[test]
fn coincident_impulses_have_a_bounded_spectral_return() -> Result<(), Error> {
    for amplitude in [1., 4096., f64::from(f32::MAX)] {
        let mut fx = find("Friction")
            .expect("interaction")
            .prepare(48_000., Mode::Plugin)?;
        let controls = [1., 0., 0.75, 1., 1.];
        let y = fx.process_frame([amplitude; 2], Controls::Shared(&controls))?;
        assert!(y[0] > 0.8 && y[0] <= 1.);
        assert_eq!(y[0], y[1]);
    }
    Ok(())
}
