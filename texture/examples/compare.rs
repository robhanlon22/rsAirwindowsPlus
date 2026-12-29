//! Synthetic reference edits and relative cost of the two detectors.
//!
//! Run with `cargo run --release -p airwindows-texture --example compare`.

use airwindows_texture::{Detector, Texture, latency_frames};
use std::{
    f64::consts::{SQRT_2, TAU},
    hint::black_box,
    time::Instant,
};

#[path = "compare/signals.rs"]
mod signals;
use signals::{HELD_OUT, SCENES, Scene, generate};

const RATE: usize = 48_000;
const BLOCK: usize = 64;
const SEEDS: [u32; 3] = [41, 7429, 19201];
const HELD_OUT_SEEDS: [u32; 3] = [81799, 22619, 42977];
const MODELS: [Detector; 2] = [Detector::Phase, Detector::Kalman];
const DRY: [f64; 3] = [1.; 3];
const BODY: [f64; 3] = [1., 0., 0.];
const EDIT: [f64; 3] = [SQRT_2, 1., 1. / SQRT_2];
type Frame = [f64; 2];

fn memory() -> f64 {
    (15_f64 * 500.).sqrt()
}

fn squared_error(a: Frame, b: Frame) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

fn db(a: f64, b: f64) -> f64 {
    10. * (a / b).log10()
}

// Rows are the requested edit and the Body solo. Columns are the dry
// reference error and the errors remaining in each detector's output.
fn errors(scene: Scene, seeds: [u32; 3]) -> [[f64; 3]; 2] {
    let mut totals = [[0.; 3]; 2];
    let delay = latency_frames(RATE as f64) as usize;
    for seed in seeds {
        let data = generate(scene, seed);
        for (total, gains) in totals.iter_mut().zip([EDIT, BODY]) {
            let mut models = MODELS.map(|m| Texture::new(RATE as f64, m));
            for (i, frame) in data.iter().enumerate() {
                let x = frame.mix(DRY);
                let [p, k] = models.each_mut().map(|m| m.process(x, memory(), gains));
                // Score the central second only, excluding acquisition and tails.
                if (RATE / 2 + delay..3 * RATE / 2 + delay).contains(&i) {
                    let ideal = data[i - delay].mix(gains);
                    for (sum, y) in total.iter_mut().zip([data[i - delay].mix(DRY), p, k]) {
                        *sum += squared_error(y, ideal);
                    }
                }
            }
        }
    }
    totals
}

fn scores(scenes: &[Scene], seeds: [u32; 3]) {
    println!("Error reduction vs dry, dB, higher is better. K-P is the Kalman advantage.");
    println!("             Edit Phase    Kalman      K-P     Body Phase    Kalman      K-P");
    for &scene in scenes {
        let label = format!("{scene:?}");
        print!("{label:12}");
        for [dry, p, k] in errors(scene, seeds) {
            print!(
                "    {:7.2}   {:7.2}   {:+6.2}  ",
                db(dry, p),
                db(dry, k),
                db(p, k)
            );
        }
        println!();
    }
}

fn edges() {
    let delay = latency_frames(RATE as f64) as usize;
    let stop = RATE / 2 + 37;
    println!("Off-grid unit impulse and abruptly gated unit sine, edited path.");
    for model in MODELS {
        let mut texture = Texture::new(RATE as f64, model);
        let mut leakage: f64 = 0.;
        let mut tail: f64 = 0.;
        for impulse in [true, false] {
            texture.reset();
            for n in 0..stop + 3 * delay {
                let x = if impulse {
                    if n == stop { 1. } else { 0. }
                } else if n < stop {
                    (TAU * 443. * n as f64 / RATE as f64).sin()
                } else {
                    0.
                };
                let [left, _] = texture.process([x, 0.], memory(), EDIT);
                if impulse && n != stop + delay {
                    leakage = leakage.max(left.abs());
                } else if !impulse && n >= stop + delay {
                    tail = tail.max(left.abs());
                }
                if n > stop + 2 * delay {
                    assert_eq!(left, 0.);
                }
            }
        }
        println!(
            "{model:?} impulse off-peak {leakage:.3e}, peak after stop {:.2} dBFS",
            20. * tail.log10()
        );
    }
}

// Time only the processing loop with preallocated data. A window boundary
// occurs in only some callbacks, so report that subset separately.
fn trial(model: Detector, rate: usize, input: &[Frame]) -> [f64; 2] {
    let mut processor = Texture::new(rate as f64, model);
    let window = latency_frames(rate as f64) as usize;
    let hop = window / 4;
    let mut occupied = Vec::with_capacity(input.len() / hop);
    for &x in &input[..4 * window] {
        black_box(processor.process(x, memory(), EDIT));
    }
    let mut elapsed = 0.;
    let mut checksum = 0.;
    let mut count = 0;
    for block in input.as_chunks::<BLOCK>().0 {
        let start = Instant::now();
        for &x in block {
            let [l, r] = processor.process(x, memory(), EDIT);
            checksum += l + r;
        }
        let nanos = start.elapsed().as_secs_f64() * 1e9;
        elapsed += nanos;
        count += BLOCK;
        if count % hop == 0 {
            occupied.push(nanos);
        }
    }
    black_box(checksum);
    occupied.sort_unstable_by(f64::total_cmp);
    [
        elapsed / count as f64,
        occupied[occupied.len() * 95 / 100] / 1000.,
    ]
}

fn timing(scene: Scene) {
    println!("Timed {scene:?} input.");
    let data = generate(scene, SEEDS[0]);
    for rate in [48_000, 96_000, 192_000] {
        let input: Vec<_> = data.iter().cycle().take(rate).map(|s| s.mix(DRY)).collect();
        let mut results = [[[0.; 9]; 2]; 2];
        for round in 0..9 {
            for index in [round % 2, 1 - round % 2] {
                let [ns, busy] = trial(MODELS[index], rate, &input);
                results[index][0][round] = ns;
                results[index][1][round] = busy;
            }
        }
        for (model, results) in MODELS.into_iter().zip(results) {
            let [ns, busy] = results.map(|mut values| {
                values.sort_unstable_by(f64::total_cmp);
                values[4]
            });
            println!(
                "{rate:6} Hz {model:?} {ns:.1} ns/frame, occupied p95 {busy:.1} µs, block budget {:.1} µs",
                1e6 * BLOCK as f64 / rate as f64
            );
        }
    }
}

fn main() {
    println!("Development set");
    scores(&SCENES, SEEDS);
    println!("Held-out set");
    scores(&HELD_OUT, HELD_OUT_SEEDS);
    edges();
    println!(
        "Median of 9 alternating trials. 64-frame blocks containing an FFT have a separate p95."
    );
    timing(Scene::Steady);
    timing(Scene::Dense);
}
