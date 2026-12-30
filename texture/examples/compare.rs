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

// Compare dry with both detectors against the same ideal reference.
fn errors(scene: Scene, seeds: [u32; 3], ms: f64, gains: [f64; 3]) -> [[f64; 3]; 3] {
    let delay = latency_frames(RATE as f64) as usize;
    seeds.map(|seed| {
        let mut totals = [0.; 3];
        let data = generate(scene, seed, RATE);
        let mut models = MODELS.map(|m| Texture::new(RATE as f64, m));
        for (i, frame) in data.iter().enumerate() {
            let x = frame.mix(DRY);
            let [p, k] = models.each_mut().map(|m| m.process(x, ms, gains));
            // Score the central second only, excluding acquisition and tails.
            if (RATE / 2 + delay..3 * RATE / 2 + delay).contains(&i) {
                let ideal = data[i - delay].mix(gains);
                for (sum, y) in totals.iter_mut().zip([data[i - delay].mix(DRY), p, k]) {
                    *sum += squared_error(y, ideal);
                }
            }
        }
        totals
    })
}

fn pooled(errors: [[f64; 3]; 3]) -> [f64; 3] {
    std::array::from_fn(|i| errors.iter().map(|row| row[i]).sum())
}

fn scores(scenes: &[Scene], seeds: [u32; 3]) {
    println!("Error reduction vs dry, dB, higher is better. K-P is the Kalman advantage.");
    println!(
        "             Edit Phase    Kalman      K-P     Body Phase    Kalman      K-P   Edit K-P by seed"
    );
    for &scene in scenes {
        let label = format!("{scene:?}");
        print!("{label:12}");
        let edit = errors(scene, seeds, memory(), EDIT);
        let body = errors(scene, seeds, memory(), BODY);
        for [dry, p, k] in [pooled(edit), pooled(body)] {
            print!(
                "    {:7.2}   {:7.2}   {:+6.2}  ",
                db(dry, p),
                db(dry, k),
                db(p, k)
            );
        }
        println!("{:+.2?}", edit.map(|[_, p, k]| db(p, k)));
    }
}

fn memory_sweep() {
    println!("Development edit sensitivity, Phase / Kalman in dB.");
    for scene in [Scene::Steady, Scene::Vibrato, Scene::Dense] {
        print!("{scene:?}");
        for ms in [20., memory(), 300.] {
            let [dry, p, k] = pooled(errors(scene, SEEDS, ms, EDIT));
            print!("   {ms:5.1} ms {:+6.2} / {:+6.2}", db(dry, p), db(dry, k));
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
        let mut last = 0;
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
                    if left.abs() > 0.001 {
                        last = n + 1 - stop - delay;
                    }
                }
                if n > stop + 2 * delay {
                    assert_eq!(left, 0.);
                }
            }
        }
        println!(
            "{model:?} impulse off-peak {leakage:.3e}, peak after stop {:.2} dBFS, last sample above -60 dBFS by {:.2} ms",
            20. * tail.log10(),
            1000. * last as f64 / RATE as f64
        );
    }
}

#[derive(Default, Clone, Copy)]
struct Trial {
    nanos_per_frame: f64,
    occupied_p95: f64,
    peak: f64,
    late: usize,
}

// Time only the processing loop with preallocated data. A hop boundary
// occurs in only some callbacks, so report that subset separately.
fn trial(model: Detector, rate: usize, input: &[Frame]) -> Trial {
    let mut processor = Texture::new(rate as f64, model);
    let window = latency_frames(rate as f64) as usize;
    let hop = window / 4;
    let mut costs = [
        Vec::with_capacity(input.len() / BLOCK),
        Vec::with_capacity(input.len() / hop),
    ];
    for &x in &input[..4 * window] {
        black_box(processor.process(x, memory(), EDIT));
    }
    let mut checksum = 0.;
    let mut count = 0;
    let mut result = Trial::default();
    let deadline = 1e9 * BLOCK as f64 / rate as f64;
    for block in input.as_chunks::<BLOCK>().0 {
        let start = Instant::now();
        for &x in block {
            let [l, r] = processor.process(x, memory(), EDIT);
            checksum += l + r;
        }
        let nanos = start.elapsed().as_secs_f64() * 1e9;
        result.peak = result.peak.max(nanos / 1000.);
        result.late += usize::from(nanos > deadline);
        count += BLOCK;
        costs[usize::from(count.is_multiple_of(hop))].push(nanos);
    }
    black_box(checksum);
    // On a shared machine, a single scheduler pause can dwarf the entire
    // DSP run. Estimate typical cost separately for FFT and non-FFT blocks.
    // Peak and deadline counts above still include every observed pause.
    for group in &mut costs {
        group.sort_unstable_by(f64::total_cmp);
        result.nanos_per_frame += group[group.len() / 2] * group.len() as f64 / count as f64;
    }
    let [_, occupied] = costs;
    result.occupied_p95 = occupied[occupied.len() * 95 / 100] / 1000.;
    result
}

fn median(mut values: [f64; 9]) -> f64 {
    values.sort_unstable_by(f64::total_cmp);
    values[4]
}

fn timing(scene: Scene) {
    println!("Timed {scene:?} input.");
    for rate in [48_000, 96_000, 192_000] {
        let input: Vec<_> = generate(scene, SEEDS[0], rate)
            .iter()
            .take(rate)
            .map(|s| s.mix(DRY))
            .collect();
        let mut results = [[Trial::default(); 2]; 9];
        for (round, pair) in results.iter_mut().enumerate() {
            for index in [round % 2, 1 - round % 2] {
                pair[index] = trial(MODELS[index], rate, &input);
            }
        }
        for (index, model) in MODELS.into_iter().enumerate() {
            let results = results.map(|pair| pair[index]);
            let ns = median(results.map(|t| t.nanos_per_frame));
            let busy = median(results.map(|t| t.occupied_p95));
            let peak = results.iter().fold(0.0_f64, |max, t| max.max(t.peak));
            let late: usize = results.iter().map(|t| t.late).sum();
            println!(
                "{rate:6} Hz {model:?} typical {ns:.1} ns/frame, occupied p95 {busy:.1} µs, peak {peak:.1} µs, budget {:.1} µs, late {late}/{}",
                1e6 * BLOCK as f64 / rate as f64,
                results.len() * rate / BLOCK
            );
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() != Some("--timing-only") {
        println!("Development set");
        scores(&SCENES, SEEDS);
        println!("Original holdout set (now used for regression checks)");
        scores(&HELD_OUT, HELD_OUT_SEEDS);
        memory_sweep();
        edges();
    }
    println!(
        "Median of 9 alternating trials. 64-frame blocks containing an FFT have a separate p95."
    );
    timing(Scene::Steady);
    timing(Scene::Dense);
}
