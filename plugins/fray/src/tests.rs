use super::{Kernel, Precision, State, harmonics, tail};
use std::f64::consts::TAU;

const RATE: f64 = 48_000.;
const SETTINGS: [f32; 5] = [0.62, 0.55, 0.8, 0.56, 0.95];

fn render(s: &mut State, p: [f32; 5], mut mono: Vec<f64>) -> Vec<f64> {
    let mut right = mono.clone();
    s.render(Precision::Double, RATE, &p, &mut mono, &mut right);
    mono.iter().zip(right).map(|(a, b)| 0.5 * (a - b)).collect()
}

fn tone(hz: f64, frames: usize) -> Vec<f64> {
    (0..frames)
        .map(|i| 0.1 * (TAU * hz * i as f64 / RATE).sin())
        .collect()
}

fn peak(x: &[f64]) -> f64 {
    x.iter().map(|v| v.abs()).fold(0., f64::max)
}

#[test]
fn interval_average_agrees_with_integration_including_flat_and_opposite_endpoints() {
    for (x, y) in [
        (0., 0.),
        (1., 1.),
        (0.2, 0.20000001),
        (-1.5, 1.5),
        (2., -0.5),
        (0.2, 3.),
    ] {
        let mut sum = [0., 0.];
        for i in 0..8192 {
            let z = x + (y - x) * (f64::from(i) + 0.5) / 8192.;
            sum[0] += 1. - (1. + z * z).powf(-1.5);
            sum[1] += 3. * z * z * (1. + z * z).powf(-2.5);
        }
        for (actual, integral) in harmonics(x, y).into_iter().zip(sum) {
            assert!((actual - integral / 8192.).abs() < 1e-8);
        }
    }
}

#[test]
fn mono_sum_survives_stereo_audio_and_parameter_moves() {
    let mut s = State::default();
    for p in [SETTINGS, [1.; 5], [0.; 5], SETTINGS] {
        let mut l = tone(745., 1200);
        let mut r = tone(551., 1200);
        let sum: Vec<_> = l.iter().zip(&r).map(|(l, r)| l + r).collect();
        s.render(Precision::Double, RATE, &p, &mut l, &mut r);
        for ((a, b), original) in l.iter().zip(r).zip(sum) {
            assert!((a + b - original).abs() < 5e-16);
        }
    }
}

#[test]
fn mono_fundamental_stays_centered_and_upper_partials_widen() {
    let y = render(&mut State::default(), SETTINGS, tone(500., 48_000));
    // Equal full periods. Measure after the delay network has settled.
    let projection = |hz: f64| {
        let (mut a, mut b) = (0., 0.);
        for (i, v) in y[24_000..].iter().enumerate() {
            let (s, c) = (TAU * hz * i as f64 / RATE).sin_cos();
            a += v * s;
            b += v * c;
        }
        a.hypot(b) / 12_000.
    };
    assert!(projection(500.) < 1e-12);
    assert!(projection(1000.) > 0.002);
    let sub = render(&mut State::default(), SETTINGS, tone(40., 48_000));
    assert!(peak(&sub[24_000..]) < peak(&y[24_000..]) * 0.01);
}

#[test]
fn drive_automation_does_not_amplify_stored_reflections() {
    let release = |drive: f32| {
        let mut s = State::default();
        render(&mut s, [1.; 5], tone(1200., 24_000));
        let y = render(&mut s, [drive, 1., 1., 1., 1.], vec![0.; 24_000]);
        peak(&y)
    };
    let held = release(1.);
    assert!(held > 0.05);
    assert!((release(0.) / held - 1.).abs() < 0.01);
}

#[test]
fn spread_feeds_the_tail_and_decay_controls_its_length() {
    let release = |spread: f32, decay: f32| {
        let mut s = State::default();
        let p = [0.8, 0.6, spread, decay, 1.];
        render(&mut s, p, tone(713., 2048));
        let y = render(&mut s, p, vec![0.; tail(RATE) as usize + 5]);
        assert_eq!(peak(&y[tail(RATE) as usize..]), 0.);
        // The shortest feedback time still has a 7.7 ms first reflection
        // and a short attack diffuser in series. Include both before measuring.
        peak(&y[3360..])
    };
    assert!(release(1., 1.) > 0.003);
    assert!(release(1., 0.) < 1e-9);
    assert!(release(0., 1.) < 1e-9);
}
