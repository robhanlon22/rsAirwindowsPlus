//! One sliding, rectangular DFT. Position zero is the first sample of a turn.
//! A sample leaving the ring has the same phase as the one replacing it.

use std::f64::consts::TAU;

pub(super) type Frame = [f64; 2];

// A 4096-frame period at 192 kHz takes at most 32 interleaved transforms.
// Every frame belongs to exactly one of them, including the current one.
const MAX_PERIOD: usize = 4096;
const MAX_LANES: usize = 32;
const WORK_PER_SECOND: f64 = 512. * 48_000.;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Grid {
    points: usize,
    lanes: usize,
}

impl Grid {
    pub(super) fn new(rate: f64, hz: f64) -> Self {
        let period = rate / hz;
        let budget = (WORK_PER_SECOND / rate).round() as usize;
        let lanes = (period.round() as usize).div_ceil(budget);
        // Round the bin spacing to a whole number of points per lane.
        // Keep the complete period inside the tail advertised to the host.
        let points =
            ((period / lanes as f64).round() as usize).min(Self::tail(rate) as usize / lanes);
        Self { points, lanes }
    }

    pub(super) fn tail(rate: f64) -> u32 {
        (rate / super::LOW_HZ).ceil() as u32
    }

    pub(super) fn period(self) -> usize {
        self.points * self.lanes
    }

    fn bins(self) -> usize {
        self.points / 2 + 1
    }

    fn range(self, position: usize) -> std::ops::Range<usize> {
        let start = (position % self.lanes) * self.bins();
        start..start + self.bins()
    }
}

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
    pub(super) grid: Grid,
    position: usize,
}

impl Default for Spectrum {
    fn default() -> Self {
        let bins = MAX_PERIOD / 2 + MAX_LANES;
        Self {
            history: vec![[0.; 2]; MAX_PERIOD].into_boxed_slice(),
            phase: vec![[0.; 2]; MAX_PERIOD].into_boxed_slice(),
            active: vec![Bin::default(); bins].into_boxed_slice(),
            fresh: vec![Bin::default(); bins].into_boxed_slice(),
            grid: Grid::default(),
            position: 0,
        }
    }
}

impl Spectrum {
    pub(super) fn start(&mut self, grid: Grid) {
        self.grid = grid;
        self.position = 0;
        let len = grid.points;
        let bins = grid.bins() * grid.lanes;
        self.history[..grid.period()].fill([0.; 2]);
        self.active[..bins].fill(Bin::default());
        self.fresh[..bins].fill(Bin::default());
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
        let pos = self.position / self.grid.lanes;
        self.history[self.position] = input;
        let mut phase = 0;
        for bin in &mut self.active[self.grid.range(self.position)] {
            bin.add(input, self.phase[phase]);
            phase += pos;
            if phase >= self.grid.points {
                phase -= self.grid.points;
            }
        }
        self.position += 1;
        if self.position == self.grid.period() {
            self.position = 0;
        }
    }

    pub(super) fn tick(&mut self, input: Frame, ruin: f64) -> Frame {
        let pos = self.position / self.grid.lanes;
        let n = self.grid.points;
        let bins = self.grid.range(self.position);
        let old = std::mem::replace(&mut self.history[self.position], input);
        let delta = [input[0] - old[0], input[1] - old[1]];
        let mut phase = 0;
        let mut sum = [0.; 2];
        let mut unchanged = true;

        for (k, (bin, fresh)) in self.active[bins.clone()]
            .iter_mut()
            .zip(&mut self.fresh[bins])
            .enumerate()
        {
            let [cos, sin] = self.phase[phase];
            phase += pos;
            if phase >= n {
                phase -= n;
            }
            fresh.add(input, [cos, sin]);
            bin.add(delta, [cos, sin]);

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
        if self.position == self.grid.period() {
            self.position = 0;
            // Bound rounding drift. Every sample has also contributed to
            // an independent sum that contains no subtractions.
            std::mem::swap(&mut self.active, &mut self.fresh);
            self.fresh[..self.grid.bins() * self.grid.lanes].fill(Bin::default());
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
