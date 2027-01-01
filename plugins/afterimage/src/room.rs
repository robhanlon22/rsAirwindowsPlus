//! Eight unequal paths around an orthogonal scattering junction.
use airwindows_dsp::{noise::flush_tiny, ramp::Smoother};

use super::{Frame, LOG_60_DB};

const DELAYS: [usize; 8] = [617, 811, 971, 1151, 1217, 1511, 1693, 1877];

struct Line {
    buffer: Box<[f64]>,
    len: usize,
    position: usize,
    empty: bool,
    feedback: Smoother,
    filtered: f64,
}

pub(super) struct Room {
    lines: [Line; 8],
    damping: f64,
    send: Smoother,
}

impl Line {
    fn new(delay: usize) -> Self {
        Self {
            buffer: vec![0.; 4 * delay].into_boxed_slice(),
            len: 0,
            position: 0,
            empty: true,
            feedback: Smoother::default(),
            filtered: 0.,
        }
    }
}

impl Default for Room {
    fn default() -> Self {
        Self {
            lines: DELAYS.map(Line::new),
            damping: 0.,
            send: Smoother::default(),
        }
    }
}

impl Room {
    pub(super) fn start(&mut self, rate: f64) {
        for (line, delay) in self.lines.iter_mut().zip(DELAYS) {
            line.len = (delay as f64 * rate / 48000.).round() as usize;
        }
        self.damping = 1. - (-std::f64::consts::TAU * 8200. / rate).exp();
        self.clear();
    }

    pub(super) fn clear(&mut self) {
        // Mute reads for the first pass instead of clearing up to
        // 310 KiB of delay storage in one real-time callback.
        for line in &mut self.lines {
            line.position = 0;
            line.filtered = 0.;
            line.empty = true;
        }
    }

    pub(super) fn decay(&mut self, samples: f64, ramp: usize) {
        let mut sum = 0.;
        for line in &mut self.lines {
            let feedback = (LOG_60_DB * line.len as f64 / samples).exp();
            line.feedback.set(feedback, ramp);
            sum += feedback * feedback;
        }
        // Lower the send for long tails to keep return energy similar.
        self.send.set((1. - sum / 8.).sqrt(), ramp);
    }

    pub(super) fn tick(&mut self, [l, r]: Frame) -> Frame {
        let [a, b, c, d, e, f, g, h] = self.lines.each_ref().map(|line| {
            if line.empty {
                0.
            } else {
                line.buffer[line.position]
            }
        });
        let s = self.send.advance() * 0.5;
        let input = [l, r, -l, -r, l, -r, -l, r];
        let feedback = scatter([a, b, c, d, e, f, g, h]);
        for ((line, excitation), echo) in self.lines.iter_mut().zip(input).zip(feedback) {
            line.filtered = flush_tiny(line.filtered + self.damping * (echo - line.filtered));
            line.buffer[line.position] = excitation * s + line.filtered * line.feedback.advance();
            line.position += 1;
            if line.position == line.len {
                line.position = 0;
                line.empty = false;
            }
        }
        [(a + b - e + f) * 0.5, (c - d + g + h) * 0.5]
    }
}

fn scatter(mut x: [f64; 8]) -> [f64; 8] {
    for step in [1, 2, 4] {
        for pair in x.chunks_exact_mut(2 * step) {
            let (lo, hi) = pair.split_at_mut(step);
            for (a, b) in lo.iter_mut().zip(hi) {
                (*a, *b) = (*a + *b, *a - *b);
            }
        }
    }
    x.map(|y| y * std::f64::consts::FRAC_1_SQRT_2 * 0.5)
}
