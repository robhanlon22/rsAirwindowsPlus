//! The audio never passes through this analysis path. Decimation gives a
//! musical window at all host rates without moving the resonators off-grid.
use std::{f64::consts::TAU, sync::Arc};

use rustfft::{Fft, FftPlanner, num_complex::Complex64};

use super::{Frame, VOICES};

const SIZE: usize = 1024;
pub(super) const HOPS: usize = 8;
const HOP: usize = SIZE / HOPS;
const MAX_STRIDE: usize = 16;
const LOBES: usize = 12;
const TAPS: usize = 2 * LOBES * MAX_STRIDE + 1;

#[derive(Clone, Copy, Default)]
pub(super) struct Peak {
    pub(super) hz: f64,
    pub(super) power: f64,
}

pub(super) type Peaks = [Peak; VOICES];

struct Decimator {
    samples: [Frame; TAPS],
    taps: [f64; TAPS],
    len: usize,
    stride: usize,
    write: usize,
    ticks: usize,
}

impl Default for Decimator {
    fn default() -> Self {
        Self {
            samples: [[0.; 2]; TAPS],
            taps: [0.; TAPS],
            len: 0,
            stride: 1,
            write: 0,
            ticks: 0,
        }
    }
}

impl Decimator {
    fn start(&mut self, rate: f64) {
        self.samples.fill([0.; 2]);
        self.write = 0;
        self.ticks = 0;
        self.stride = ((rate / 12000.).round() as usize).clamp(1, MAX_STRIDE);
        // Evaluate one symmetric Blackman-windowed sinc only on kept
        // samples. The search stops below the start of the transition.
        let half = self.stride * LOBES;
        self.len = 2 * half + 1;
        let mut sum = 0.;
        for (i, tap) in self.taps[..self.len].iter_mut().enumerate() {
            let phase = TAU * (i as f64 - half as f64) * 0.415 / self.stride as f64;
            let w = TAU * i as f64 / (2 * half) as f64;
            let sinc = if i == half { 1. } else { phase.sin() / phase };
            *tap = sinc * (0.42 - 0.5 * w.cos() + 0.08 * (2. * w).cos());
            sum += *tap;
        }
        for tap in &mut self.taps[..self.len] {
            *tap /= sum;
        }
    }

    fn push(&mut self, input: Frame) -> Option<Complex64> {
        if self.stride == 1 {
            return Some(Complex64::new(input[0], input[1]));
        }
        self.samples[self.write] = input;
        self.write = (self.write + 1) % self.len;
        self.ticks += 1;
        if self.ticks != self.stride {
            return None;
        }
        self.ticks = 0;
        let (head, tail) = self.samples[..self.len].split_at(self.write);
        let mut sample = Complex64::default();
        for (&[l, r], &tap) in tail.iter().chain(head).zip(&self.taps) {
            sample.re += l * tap;
            sample.im += r * tap;
        }
        Some(sample)
    }
}

pub(super) struct Spectrum {
    fft: Arc<dyn Fft<f64>>,
    scratch: Box<[Complex64]>,
    window: Box<[f64]>,
    history: Box<[Complex64]>,
    frame: Box<[Complex64]>,
    power: Box<[f64]>,
    decimator: Decimator,
    cursor: usize,
    previous: Peaks,
    full_band: [f64; HOPS],
    bin: f64,
}

impl Default for Spectrum {
    fn default() -> Self {
        let fft = FftPlanner::new().plan_fft_forward(SIZE);
        Self {
            scratch: vec![Complex64::default(); fft.get_inplace_scratch_len()].into_boxed_slice(),
            fft,
            window: (0..SIZE)
                .map(|i| 0.5 - 0.5 * (TAU * i as f64 / SIZE as f64).cos())
                .collect(),
            history: vec![Complex64::default(); SIZE].into_boxed_slice(),
            frame: vec![Complex64::default(); SIZE].into_boxed_slice(),
            power: vec![0.; SIZE / 2].into_boxed_slice(),
            decimator: Decimator::default(),
            cursor: 0,
            previous: Peaks::default(),
            full_band: [0.; HOPS],
            bin: 0.,
        }
    }
}

impl Spectrum {
    pub(super) fn start(&mut self, rate: f64) {
        self.decimator.start(rate);
        self.bin = rate / (SIZE * self.decimator.stride) as f64;
        self.history.fill(Complex64::default());
        self.previous = Peaks::default();
        self.full_band.fill(0.);
        self.cursor = 0;
    }

    pub(super) fn interval(&self) -> usize {
        self.decimator.stride * HOP
    }

    pub(super) fn push(&mut self, input: Frame) -> Option<Peaks> {
        let peak = &mut self.full_band[self.cursor / HOP];
        *peak = peak.max(input[0].abs()).max(input[1].abs());
        self.history[self.cursor] = self.decimator.push(input)?;
        self.cursor = (self.cursor + 1) % SIZE;
        if !self.cursor.is_multiple_of(HOP) {
            return None;
        }

        let peaks = self.analyse();
        self.full_band[self.cursor / HOP] = 0.;
        // Ignore fast-moving peaks and the fading edge of a note. The
        // spectrum broadens as a note leaves the window and can pull
        // an otherwise steady pitch several Hz out of tune.
        let stable = peaks.map(|p| {
            if self
                .previous
                .iter()
                .any(|q| (q.hz - p.hz).abs() < 0.35 * self.bin && p.power > q.power * 0.75)
            {
                p
            } else {
                Peak::default()
            }
        });
        self.previous = peaks;
        Some(stable)
    }

    fn analyse(&mut self) -> Peaks {
        let (head, tail) = self.history.split_at(self.cursor);
        for ((dst, src), &w) in self
            .frame
            .iter_mut()
            .zip(tail.iter().chain(head))
            .zip(&self.window)
        {
            *dst = src * w;
        }
        self.fft
            .process_with_scratch(&mut self.frame, &mut self.scratch);

        // L + iR in one FFT. Summing mirror bins cancels the cross term,
        // so hard-panned or polarity-inverted notes are still candidates.
        let mut total = self.frame[0].norm_sqr();
        for (k, power) in self.power.iter_mut().enumerate().skip(1) {
            *power = self.frame[k].norm_sqr() + self.frame[SIZE - k].norm_sqr();
            total += *power;
        }
        let mut peaks = Peaks::default();
        // A loud tone above the search range can leave a faint alias
        // even through the FIR. Keep its full-band reference so that a
        // vanishingly small residual cannot become the loudest mode.
        let peak = self.full_band.into_iter().fold(0., f64::max);
        let floor = (total * 0.022).max(peak * peak).max(1e-6);
        for k in 2..(SIZE * 34 / 100) {
            let [a, b, c] = [self.power[k - 1], self.power[k], self.power[k + 1]];
            if b < floor || b <= a || b < c || b < peaks[VOICES - 1].power / 3. {
                continue;
            }
            // Three-bin Hann interpolation preserves non-tempered tunings.
            let [lo, mid, hi] = [a, b, c].map(f64::sqrt);
            if lo + hi > 1.34 * mid {
                continue;
            }
            let delta = 2. * (hi - lo) / (lo + 2. * mid + hi);
            let hz = (k as f64 + delta) * self.bin;
            if !(60.0..=4000.).contains(&hz) {
                continue;
            }
            let power = a + b + c;
            if let Some(pos) = peaks.iter().position(|p| p.power < power) {
                peaks[pos..].rotate_right(1);
                peaks[pos] = Peak { hz, power };
            }
        }
        peaks
    }
}
