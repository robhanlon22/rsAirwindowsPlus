use std::f64::consts::TAU;

use airwindows_dsp::{Kernel, Precision};

use super::{State, tail};

const LEARN: [f32; 5] = [0.5, 0., 1., 0., 1.];
const HELD: [f32; 5] = [0.5, 0.7, 1., 1., 1.];
const CHORD: [f64; 3] = [233.8, 349.21, 511.8];

fn notes(rate: f64, seconds: f64, pitches: &[f64]) -> Vec<f64> {
    (0..(seconds * rate) as usize)
        .map(|i| {
            pitches
                .iter()
                .map(|&hz| 0.12 * (TAU * hz * i as f64 / rate).sin())
                .sum()
        })
        .collect()
}

fn render(
    state: &mut State,
    rate: f64,
    controls: [f32; 5],
    mut l: Vec<f64>,
    mut r: Vec<f64>,
) -> (Vec<f64>, Vec<f64>) {
    state.render(Precision::Double, rate, &controls, &mut l, &mut r);
    (l, r)
}

fn silence(state: &mut State, rate: f64, controls: [f32; 5], seconds: f64) -> Vec<f64> {
    let len = (rate * seconds) as usize;
    render(state, rate, controls, vec![0.; len], vec![0.; len]).0
}

fn amplitude(samples: &[f64], rate: f64, hz: f64) -> f64 {
    let (mut re, mut im) = (0., 0.);
    for (i, sample) in samples.iter().enumerate() {
        let (s, c) = (TAU * hz * i as f64 / rate).sin_cos();
        re += sample * c;
        im += sample * s;
    }
    2. * re.hypot(im) / samples.len() as f64
}

fn hammer(state: &mut State, rate: f64, controls: [f32; 5]) -> Vec<f64> {
    let mut attack = vec![0.; (rate * 0.36) as usize];
    attack[0] = 0.5;
    render(state, rate, controls, attack.clone(), attack).0
}

#[test]
fn recall_antiphase_chord_on_an_unpitched_attack() {
    for rate in [8000., 44100., 47952.048, 96000., 192000.] {
        let mut state = State::default();
        let left = notes(rate, 0.25, &CHORD);
        let right = left.iter().map(|x| -x).collect();
        render(&mut state, rate, LEARN, left, right);
        let rest = silence(&mut state, rate, LEARN, 0.45);
        assert!(rest.last().is_some_and(|x| x.abs() < 1e-6));
        let response = hammer(&mut state, rate, HELD);
        for hz in CHORD {
            let found = amplitude(&response, rate, hz);
            let off = amplitude(&response, rate, hz + 6.);
            assert!(
                found > 0.01 && found > 5. * off,
                "rate={rate} pitch={hz} found={found} off={off}"
            );
        }
    }
}

#[test]
fn hold_protects_the_tuning_when_playing_another_note() {
    let mut state = State::default();
    let rate = 48000.;
    let left = notes(rate, 0.2, &CHORD);
    render(&mut state, rate, LEARN, left.clone(), left);
    let other = notes(rate, 0.6, &[739.12]);
    let mut held = LEARN;
    held[0] = 0.;
    held[3] = 1.;
    render(&mut state, rate, held, other.clone(), other);
    silence(&mut state, rate, held, 0.4);
    let response = hammer(&mut state, rate, HELD);
    for hz in CHORD {
        assert!(amplitude(&response, rate, hz) > 0.01);
    }
    assert!(amplitude(&response, rate, 739.12) < 0.001);
    let mut forget = LEARN;
    forget[0] = 0.;
    silence(&mut state, rate, forget, 0.5);
    let forgotten = hammer(&mut state, rate, HELD);
    assert!(forgotten.iter().all(|x| x.abs() < 1e-6));
}

#[test]
fn no_self_excitation_past_the_declared_tail() {
    let rate = 8000.;
    let mut state = State::default();
    let chord = notes(rate, 0.2, &CHORD);
    render(&mut state, rate, LEARN, chord.clone(), chord);
    let controls = [1., 1., 0.45, 1., 1.];
    hammer(&mut state, rate, controls);
    let decay = silence(
        &mut state,
        rate,
        controls,
        f64::from(tail(rate)) / rate + 0.1,
    );
    assert!(decay[..512].iter().any(|x| x.abs() > 0.001));
    assert!(decay[tail(rate) as usize..].iter().all(|&x| x == 0.));
    let response = hammer(&mut state, rate, controls);
    assert!(amplitude(&response, rate, CHORD[0]) > 0.01);
}

#[test]
fn hold_loaded_into_silence_learns_the_first_chord() {
    let rate = 44100.;
    let mut state = State::default();
    let mut capture = HELD;
    capture[1] = 0.;
    silence(&mut state, rate, capture, 0.15);
    let first = notes(rate, 0.18, &CHORD);
    let (left, right) = render(&mut state, rate, capture, first.clone(), first);
    assert_eq!(left, right);
    for hz in CHORD {
        assert!(amplitude(&left, rate, hz) > 0.01);
    }
    let second = notes(rate, 0.24, &[861.7]);
    render(&mut state, rate, capture, second.clone(), second);
    silence(&mut state, rate, capture, 0.4);
    let response = hammer(&mut state, rate, HELD);
    for hz in CHORD {
        assert!(amplitude(&response, rate, hz) > 0.01);
    }
    assert!(amplitude(&response, rate, 861.7) < 0.001);
}

#[test]
fn wet_room_spreads_an_isolated_hit_before_learning_a_pitch() {
    let rate = 48000.;
    let mut left = vec![0.; 9600];
    left[0] = 1.;
    let (l, r) = render(
        &mut State::default(),
        rate,
        [0.5, 0.6, 0., 0., 1.],
        left,
        vec![0.; 9600],
    );
    for output in [&l, &r] {
        assert!(output[..600].iter().all(|&x| x == 0.));
        assert!(output[600..].iter().any(|x| x.abs() > 0.02));
    }
    assert_ne!(l, r);
}

#[test]
fn reset_rate_changes_and_automation_are_allocation_free() {
    let input = notes(48000., 0.15, &CHORD);
    let mut state = State::default();
    let mut l = input.clone();
    let mut r = input.clone();
    let info = allocation_counter::measure(|| {
        for rate in [48000., 192000., 44100.] {
            state.render(Precision::Double, rate, &LEARN, &mut l, &mut r);
        }
        state.reset();
        l.copy_from_slice(&input);
        r.copy_from_slice(&input);
        for (a, b) in l.chunks_mut(57).zip(r.chunks_mut(57)) {
            state.render(Precision::Double, 48000., &LEARN, a, b);
        }
    });
    assert_eq!(info, allocation_counter::AllocationInfo::default());
    let reference = render(&mut State::default(), 48000., LEARN, input.clone(), input);
    assert_eq!((l, r), reference);
}

#[test]
fn dry_is_exact_and_holds_the_same_tuning_across_callback_splits() {
    let mut dry = LEARN;
    dry[4] = 0.;
    let rate = 44100.;
    let mut contiguous = State::default();
    let mut split = State::default();
    let mut heard = 0.;
    for controls in [dry, HELD, [0.3, 0.4, 0.5, 0., 0.27]] {
        let input = notes(rate, 0.15, &CHORD);
        let (a, b) = render(
            &mut contiguous,
            rate,
            controls,
            input.clone(),
            input.clone(),
        );
        if controls == dry {
            assert_eq!(input, a);
            assert_eq!(input, b);
        } else {
            heard += amplitude(&a, rate, CHORD[0]);
        }
        let mut l = input.clone();
        let mut r = input;
        for (l, r) in l.chunks_mut(43).zip(r.chunks_mut(43)) {
            split.render(Precision::Double, rate, &controls, l, r);
        }
        assert_eq!(a, l);
        assert_eq!(b, r);
    }
    assert!(heard > 0.04);
}

#[test]
fn an_out_of_band_tone_cannot_write_a_folded_pitch() {
    let mut state = State::default();
    let rate = 48000.;
    let mut input = notes(rate, 0.24, &[8800.]);
    for x in &mut input {
        *x *= 7.;
    }
    render(&mut state, rate, LEARN, input.clone(), input);
    silence(&mut state, rate, LEARN, 0.4);
    let response = hammer(&mut state, rate, HELD);
    assert!(amplitude(&response, rate, 3200.) < 0.001);
}

#[test]
fn wet_overloads_remain_bounded_even_when_tuning_is_held() {
    let mut state = State::default();
    let rate = 48000.;
    let chord = notes(rate, 0.22, &CHORD);
    render(&mut state, rate, LEARN, chord.clone(), chord);
    let l = vec![f64::MAX; 9600];
    let r = l
        .iter()
        .enumerate()
        .map(|(i, &x)| if i % 5 == 0 { x } else { -x })
        .collect();
    let (l, r) = render(&mut state, rate, [1., 1., 0.5, 1., 1.], l, r);
    assert!(l.iter().chain(&r).all(|x| x.abs() <= 1.));
}

#[test]
fn short_memory_releases_the_pitch_without_cutting_the_tail() {
    let rate = 16000.;
    let tone = notes(rate, 0.24, &[391.7]);
    let mut state = State::default();
    render(&mut state, rate, LEARN, tone.clone(), tone);
    let controls = [0., 1., 1., 0., 1.];
    let decay = silence(&mut state, rate, controls, 0.55);
    assert!(!state.modes.imprinted());
    assert!(amplitude(&decay[6400..], rate, 391.7) > 0.015);
}

#[test]
fn live_rate_change_discards_the_old_room_and_tuning() {
    let mut state = State::default();
    let input = notes(96000., 0.18, &CHORD);
    let controls = [0.8, 0.9, 0.69, 0., 1.];
    render(&mut state, 96000., controls, input.clone(), input);
    assert!(state.modes.imprinted());
    let output = silence(&mut state, 44100., controls, 0.12);
    assert!(!state.modes.imprinted());
    assert!(output.into_iter().all(|x| x == 0.));
}
