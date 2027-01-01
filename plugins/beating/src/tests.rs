use super::{Kernel, Precision, State, TAU};

const SETTINGS: [f32; 4] = [0.6, 0.8, 2. / 3., 1.];

fn start(rate: f64, settings: [f32; 4]) -> State {
    let mut state = State::default();
    state.render(Precision::Double, rate, &settings, &mut [], &mut []);
    state
}

fn interval() -> f64 {
    400. * ((1. / 31_f64).exp2() - 1.)
}

#[test]
fn one_step_of_31_edo_folds_at_the_difference_frequency() {
    for rate in [8000., 47_952.048, 192_000.] {
        let mut state = start(rate, SETTINGS);
        let mut energy = 0.;
        let mut pulse = [0_f64; 2];
        let mut harmonic = [0_f64; 2];
        // Let the detector settle for two cycles, then integrate another four.
        let cycle = rate / interval();
        for i in 0..(6. * cycle) as usize {
            let carrier = TAU * 400. * i as f64 / rate;
            let beat = TAU * i as f64 / cycle;
            let dry = 0.2 * (carrier.sin() + (carrier + beat).sin());
            let [left, right] = state.tick([dry, -dry]);
            assert_eq!(left, -right);
            if i >= (2. * cycle) as usize {
                let error = (left - dry).powi(2);
                energy += error;
                pulse[0] += error * beat.cos();
                pulse[1] += error * beat.sin();
                // The two oscillators have no third-order sum tone at 2f1 + f2.
                let sum = 3. * carrier + beat;
                harmonic[0] += left * sum.cos();
                harmonic[1] += left * sum.sin();
            }
        }
        assert!(pulse[0].hypot(pulse[1]) > 0.65 * energy);
        assert!(harmonic[0].hypot(harmonic[1]) > 0.03 * cycle);
    }
}

#[test]
fn unison_relaxes_the_fold_as_the_notes_cross() {
    let mut state = start(8000., SETTINGS);
    let mut energy = [0.; 6];
    for i in 0..24_000 {
        let seconds = i as f64 / 8000.;
        let a = TAU * 400. * seconds;
        // Linear sweep through unison with a deviation of about ±9 Hz.
        let b = a + TAU * interval() / 3. * (seconds - 1.5).powi(2);
        let dry = 0.2 * (a.sin() + b.sin());
        let [wet, right] = state.tick([dry, 0.]);
        assert_eq!(right, 0.);
        energy[i / 4000] += (wet - dry).powi(2);
    }
    let center = energy[2] + energy[3];
    assert!(energy[0] > center && energy[5] > center);
}

#[test]
fn a_lone_note_an_octave_and_separately_panned_notes_stay_clean() {
    for case in 0..3 {
        let mut state = start(8000., [1.; 4]);
        for i in 0..4000 {
            let phase = TAU * f64::from(i) / 8000.;
            let base = (400. * phase).sin();
            let dry = match case {
                0 => [base * 0.4; 2],
                1 => [(base + (800. * phase).sin()) * 0.2; 2],
                _ => [base * 0.4, ((400. + interval()) * phase).sin() * 0.4],
            };
            assert_eq!(state.tick(dry), dry);
        }
    }
}

#[test]
fn speed_favors_beating_near_the_selected_frequency() {
    let mut on = start(8000., SETTINGS);
    let mut off = start(8000., [0.6, 0.8, 0., 1.]);
    let mut change = [0.; 2];
    for i in 0..12_000 {
        let phase = TAU * f64::from(i) / 8000.;
        let dry = 0.2 * ((400. * phase).sin() + ((400. + interval()) * phase).sin());
        for (power, state) in change.iter_mut().zip([&mut on, &mut off]) {
            *power += (state.tick([dry; 2])[0] - dry).powi(2);
        }
    }
    assert!(change[0] > 1. && change[0] > 20. * change[1]);
}

#[test]
fn automation_is_independent_of_callback_size_and_reset_discards_history() {
    let mut whole = State::default();
    let mut split = State::default();
    let mut source: Vec<_> = (0..2400)
        .map(|i| {
            let phase = TAU * f64::from(i) / 8000.;
            0.25 * ((400. * phase).sin() + (408. * phase).sin())
        })
        .collect();
    for settings in [SETTINGS, [1., 1., 0.8, 1.], [0.8, 0.6, 0.3, 0.4]] {
        let mut left = source.clone();
        let mut right = source.clone();
        whole.render(Precision::Double, 8000., &settings, &mut left, &mut right);
        let mut a = source.clone();
        let mut b = source.clone();
        for (l, r) in a.chunks_mut(11).zip(b.chunks_mut(11)) {
            split.render(Precision::Double, 8000., &settings, l, r);
        }
        assert_eq!(a, left);
        assert_eq!(b, right);
        assert_ne!(left, source);
    }
    split.reset();
    let mut restarted = source.clone();
    let mut reference = source.clone();
    split.render(
        Precision::Double,
        8000.,
        &SETTINGS,
        &mut restarted,
        &mut source.clone(),
    );
    State::default().render(
        Precision::Double,
        8000.,
        &SETTINGS,
        &mut reference,
        &mut source,
    );
    assert_eq!(restarted, reference);
}

#[test]
fn neutral_controls_are_exact_and_hot_input_cannot_leave_an_audio_tail() {
    let mut states = [0, 1, 3].map(|index| {
        let mut controls = SETTINGS;
        controls[index] = 0.;
        start(8000., controls)
    });
    let mut full = start(8000., [1.; 4]);
    for i in 0..4000 {
        let phase = TAU * f64::from(i) / 8000.;
        let x = 0.2 * ((400. * phase).sin() + (409. * phase).sin());
        let dry = [
            x,
            if i % 500 == 0 {
                f64::from(f32::MAX)
            } else {
                -0.7 * x
            },
        ];
        for state in &mut states {
            assert_eq!(state.tick(dry), dry);
        }
        for (wet, input) in full.tick(dry).into_iter().zip(dry) {
            assert!(wet.abs() <= input.abs());
        }
    }
    for _ in 0..4000 {
        assert_eq!(full.tick([0.; 2]), [0.; 2]);
    }
}
