//! One sliding, rectangular DFT. Position zero is the first sample of a turn.
//! A sample leaving the ring has the same phase as the one replacing it.

use std::f64::consts::TAU;

pub(super) type Frame = [f64; 2];

// 192 kHz at the lowest Tune setting, 46.875 Hz.
const CAPACITY: usize = 4096;

#[derive(Clone, Copy, Default)]
struct Bin {
    re: Frame,
    im: Frame,
}

impl Bin {
    fn add(&mut self, sample: Frame, [cos, sin]: Frame) {
        for ch in 0..2 {
            self.re[ch] += cos * sample[ch];
            self.im[ch] += sin * sample[ch];
        }
    }

    fn power(&self, ch: usize) -> f64 {
        self.re[ch] * self.re[ch] + self.im[ch] * self.im[ch]
    }
}

pub(super) struct Spectrum {
    history: Box<[Frame]>,
    phase: Box<[Frame]>,
    active: Box<[Bin]>,
    fresh: Box<[Bin]>,
    pub(super) len: usize,
    position: usize,
}

impl Default for Spectrum {
    fn default() -> Self {
        let bins = CAPACITY / 2 + 1;
        Self {
            history: vec![[0.; 2]; CAPACITY].into_boxed_slice(),
            phase: vec![[0.; 2]; CAPACITY].into_boxed_slice(),
            active: vec![Bin::default(); bins].into_boxed_slice(),
            fresh: vec![Bin::default(); bins].into_boxed_slice(),
            len: 0,
            position: 0,
        }
    }
}

impl Spectrum {
    pub(super) fn start(&mut self, len: usize) {
        self.len = len;
        self.position = 0;
        self.history[..len].fill([0.; 2]);
        self.active[..=len / 2].fill(Bin::default());
        self.fresh[..=len / 2].fill(Bin::default());
        for (i, phase) in self.phase[..len].iter_mut().enumerate() {
            let (sin, cos) = (TAU * i as f64 / len as f64).sin_cos();
            *phase = [cos, sin];
        }
        if len.is_multiple_of(2) {
            self.phase[len / 2] = [-1., 0.];
        }
    }

    // Fill a new window before crossfading. During the first turn there is
    // no expiring sample and we don't yet need a second sum or an inverse.
    pub(super) fn warm(&mut self, input: Frame) {
        let pos = self.position;
        self.history[pos] = input;
        let mut phase = 0;
        for bin in &mut self.active[..=self.len / 2] {
            bin.add(input, self.phase[phase]);
            phase += pos;
            if phase >= self.len {
                phase -= self.len;
            }
        }
        self.position = if pos + 1 == self.len { 0 } else { pos + 1 };
    }

    pub(super) fn tick(&mut self, input: Frame, ruin: f64) -> Frame {
        let pos = self.position;
        let n = self.len;
        let old = std::mem::replace(&mut self.history[pos], input);
        let delta = [input[0] - old[0], input[1] - old[1]];
        let mut phase = 0;
        let mut sum = [0.; 2];
        let mut unchanged = true;

        for (k, (bin, fresh)) in self.active[..=n / 2]
            .iter_mut()
            .zip(&mut self.fresh)
            .enumerate()
        {
            let [cos, sin] = self.phase[phase];
            phase += pos;
            if phase >= n {
                phase -= n;
            }
            bin.add(delta, [cos, sin]);
            fresh.add(input, [cos, sin]);

            // Count conjugate pairs twice. Only DC and an even-length
            // Nyquist bin are singletons. Link the channels before clipping.
            let weight = if k == 0 || 2 * k == n { 1. } else { 2. };
            let power = bin.power(0).max(bin.power(1));
            let scale = if power > 1. {
                unchanged = false;
                let radius = power.sqrt();
                if ruin > 0. {
                    let [a, b] = fold(radius, ruin);
                    for (ch, value) in sum.iter_mut().enumerate() {
                        let re = bin.re[ch] * cos + bin.im[ch] * sin;
                        let im = bin.im[ch] * cos - bin.re[ch] * sin;
                        *value += (weight / radius) * (a * re - b * im);
                    }
                    continue;
                }
                weight / radius
            } else {
                weight
            };
            // Undo the rotation at the current sample only.
            for (ch, value) in sum.iter_mut().enumerate() {
                *value += scale * (bin.re[ch] * cos + bin.im[ch] * sin);
            }
        }

        self.position += 1;
        if self.position == n {
            self.position = 0;
            // Bound rounding drift. Every sample has also contributed to
            // an independent sum that contains no subtractions.
            std::mem::swap(&mut self.active, &mut self.fresh);
            self.fresh[..=n / 2].fill(Bin::default());
        }
        if unchanged {
            input
        } else {
            sum.map(|x| (x / n as f64).clamp(-1., 1.))
        }
    }
}

// At half Ruin, excess magnitude folds between one and zero. Past halfway
// it follows a diamond in the complex plane, rotating both channels together.
// Convex interpolation keeps the multiplier inside the unit circle.
fn fold(radius: f64, ruin: f64) -> Frame {
    let phase = (radius - 1.) * 0.25;
    // The wet-input headroom and window bound keep phase in 0..2^28.
    let p = 4. * (phase - f64::from(phase as u32));
    let re = (p - 2.).abs() - 1.;
    let im = ((p - 1.).abs() - 2.).abs() - 1.;
    let amount = 2. * ruin;
    let turn = (amount - 1.).max(0.);
    [
        1. + amount.min(1.) * (re.abs() - 1.) + turn * (re - re.abs()),
        turn * im,
    ]
}
