//! One sliding, rectangular DFT. Position zero is the first sample of a turn.
//! A sample leaving the ring has the same phase as the one replacing it.

use std::f64::consts::TAU;

pub(super) const LOW_HZ: f64 = 46.875;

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
        (rate / LOW_HZ).ceil() as u32
    }

    pub(super) fn period(self) -> usize {
        self.points * self.lanes
    }

    pub(super) fn points(self) -> usize {
        self.points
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
pub(super) struct Bin {
    pub(super) re: Frame,
    pub(super) im: Frame,
}

impl Bin {
    fn add(&mut self, sample: Frame, [cos, sin]: Frame) {
        for ch in 0..2 {
            self.re[ch] += cos * sample[ch];
            self.im[ch] += sin * sample[ch];
        }
    }

    pub(super) fn power(&self, ch: usize) -> f64 {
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

    // Supply the phase for reconstruction at the newest sample only.
    // Accumulate the result in the caller, which chooses the bin operation.
    pub(super) fn advance(&mut self, input: Frame, mut visit: impl FnMut(&Bin, Frame, f64)) {
        let pos = self.position / self.grid.lanes;
        let n = self.grid.points;
        let bins = self.grid.range(self.position);
        let old = std::mem::replace(&mut self.history[self.position], input);
        let delta = [input[0] - old[0], input[1] - old[1]];
        let mut phase = 0;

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
            // Nyquist bin are singletons.
            let weight = if k == 0 || 2 * k == n { 1. } else { 2. };
            visit(bin, [cos, sin], weight);
        }

        self.position += 1;
        if self.position == self.grid.period() {
            self.position = 0;
            // Bound rounding drift. Every sample has also contributed to
            // an independent sum that contains no subtractions.
            std::mem::swap(&mut self.active, &mut self.fresh);
            self.fresh[..self.grid.bins() * self.grid.lanes].fill(Bin::default());
        }
    }
}
