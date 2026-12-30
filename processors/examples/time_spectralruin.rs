//! Compare the cost of one stereo instance at fixed settings and during a Tune sweep.
#![forbid(unsafe_code)]

use airwindows_plus::{Controls, Error, Mode, find};
use std::{hint::black_box, time::Instant};

const BLOCK: usize = 256;

fn main() -> Result<(), Error> {
    for rate in [48_000., 96_000., 192_000.] {
        let signal: Vec<_> = (0..rate as usize)
            .map(|i| {
                [
                    (i as f64 * 0.0176).sin() * 0.1,
                    (i as f64 * 0.115).cos() * 0.15,
                ]
            })
            .collect();
        for (name, tune, ruin, restore) in [
            ("crush", Some(0.5), 0., 0.),
            ("full", Some(0.5), 1., 0.),
            ("signed", Some(0.5), 1., 1.),
            ("low", Some(0.), 1., 1.),
            ("sweep", None, 0.85, 1.),
        ] {
            let mut trials = [0_f64; 3];
            for trial in &mut trials {
                let mut fx = find("SpectralRuin")
                    .expect("registered")
                    .prepare(rate, Mode::Plugin)?;
                let mut left = [0.; BLOCK];
                let mut right = left;
                let mut start = Instant::now();
                let blocks = signal.as_chunks::<BLOCK>().0;
                for (i, input) in blocks.iter().enumerate() {
                    if i == 1 {
                        start = Instant::now();
                    }
                    for (j, [l, r]) in input.iter().enumerate() {
                        left[j] = *l;
                        right[j] = *r;
                    }
                    let spacing = tune.unwrap_or_else(|| 0.025 * (1. + (i as f32 * 0.517).cos()));
                    fx.process(
                        Controls::Shared(&[1., spacing, ruin, 1., restore, 0.36]),
                        &mut left,
                        &mut right,
                    )?;
                    black_box((&left, &right));
                }
                let frames = (blocks.len() - 1) * BLOCK;
                *trial = 100. * start.elapsed().as_secs_f64() * rate / frames as f64;
            }
            trials.sort_by(f64::total_cmp);
            println!("{rate:.0} Hz {name:<6} {:.1}% of real time", trials[1]);
        }
    }
    Ok(())
}
