//! Measure a stereo instance under a pulsing, two-note input.
//! Prepare the direct processors before starting the timer.
#![forbid(unsafe_code)]

use airwindows_plus::{Controls, Error, Mode, find};
use std::{f64::consts::TAU, hint::black_box, time::Instant};

const BLOCK: usize = 256;

fn main() -> Result<(), Error> {
    for rate in [48_000., 96_000., 192_000.] {
        let source: Vec<_> = (0..rate as usize)
            .map(|i| {
                let t = TAU * i as f64 / rate;
                let attack = (-30. * (8. * t / TAU).fract()).exp();
                let chord = 0.13 * ((400. * t).sin() + (409. * t).sin());
                [
                    chord + 0.45 * attack,
                    chord + 0.35 * attack * (3179. * t).sin(),
                ]
            })
            .collect();
        for (name, settings) in [
            ("Spit", &[1., 0.85, 0.88, 0., 1.][..]),
            ("Friction", &[0., 0.5, 0.74, 0., 1.]),
            ("Friction", &[0., 0.5, 0.74, 1., 1.]),
            ("Beating", &[1., 1., 0.68, 1.]),
            ("Fray", &[0.62, 0.55, 0.8, 0.56, 0.95]),
            ("Afterimage", &[0.5, 0.56, 0.87, 0., 1.]),
        ] {
            let entry = find(name).expect("registered effect");
            let mut fx = entry.prepare(rate, Mode::Clean)?;
            let values = Controls::Shared(settings);
            let mut trial = [0.; 3];
            for t in &mut trial {
                let (mut left, mut right) = ([0.; BLOCK], [0.; BLOCK]);
                fx.process(values, &mut left, &mut right)?;
                let start = Instant::now();
                for frames in source.chunks(BLOCK) {
                    for (i, &[a, b]) in frames.iter().enumerate() {
                        left[i] = a;
                        right[i] = b;
                    }
                    fx.process(
                        values,
                        &mut left[..frames.len()],
                        &mut right[..frames.len()],
                    )?;
                    black_box((&left, &right));
                }
                *t = 100. * start.elapsed().as_secs_f64();
            }
            trial.sort_by(f64::total_cmp);
            println!(
                "{rate:.0} Hz {name:<10} {settings:?} {:.2}% of real time",
                trial[1]
            );
        }
    }
    Ok(())
}
