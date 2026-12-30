//! Use each dry band's envelope to articulate the same region of the wet signal.
//! Difference adjacent lowpasses in parallel so unity gains reconstruct the input.
use std::f64::consts::{PI, SQRT_2};

const SPLITS: [f64; 6] = [110.0, 300.0, 850.0, 2500.0, 6500.0, 12_000.0];

#[derive(Debug)]
struct Lowpass {
    k: f64,
    norm: f64,
    state: [[f64; 2]; 4],
}

impl Lowpass {
    fn new(rate: f64, frequency: f64) -> Self {
        let k = (PI * frequency / rate).tan();
        Self {
            k,
            norm: (1.0 + k * (SQRT_2 + k)).recip(),
            state: [[0.0; 2]; 4],
        }
    }

    // Two-pole Butterworth. Use the same split for dry and wet, L and R.
    fn process(&mut self, mut frame: [f64; 4]) -> [f64; 4] {
        for (x, [s1, s2]) in frame.iter_mut().zip(&mut self.state) {
            let high = (*x - (SQRT_2 + self.k) * *s1 - *s2) * self.norm;
            let mid = self.k * high + *s1;
            let low = self.k * mid + *s2;
            *s1 = self.k * high + mid;
            *s2 = self.k * mid + low;
            *x = low;
        }
        frame
    }
}

#[derive(Debug)]
struct Envelope {
    weight: f64,
    dry: f64,
    wet: f64,
    gain: f64,
}

impl Envelope {
    fn new(rate: f64, upper: f64) -> Self {
        // Give bass a little more time. The short treble window keeps hats crisp.
        let seconds = (0.17 / upper).max(0.00035);
        Self {
            weight: 1.0 - (-1.0 / (rate * seconds)).exp(),
            dry: 0.0,
            wet: 0.0,
            gain: 1.0,
        }
    }

    fn apply(&mut self, [dl, dr, wl, wr]: [f64; 4], rise: f64, out: &mut [f64; 2]) {
        self.dry += self.weight * (dl * dl + dr * dr - self.dry);
        self.wet += self.weight * (wl * wl + wr * wr - self.wet);
        let target = ((self.dry + 1e-12) / (self.wet + 1e-12)).sqrt().min(5.0);
        // Attenuate immediately when a loud carrier returns after a gap.
        self.gain = target.min(self.gain + rise * (target - self.gain));
        // Add only the change. Equal dry and wet always null exactly.
        out[0] += wl * (self.gain - 1.0);
        out[1] += wr * (self.gain - 1.0);
    }
}

#[derive(Debug)]
pub(super) struct Processor {
    splits: [Lowpass; SPLITS.len()],
    bands: [Envelope; SPLITS.len()],
    top: Envelope,
    rise: f64,
}

impl Processor {
    pub(super) fn new(rate: f64) -> Self {
        Self {
            splits: SPLITS.map(|hz| Lowpass::new(rate, hz)),
            bands: SPLITS.map(|hz| Envelope::new(rate, hz)),
            top: Envelope::new(rate, 0.5 * rate),
            rise: 1.0 - (-1.0 / (rate * 0.00012)).exp(),
        }
    }

    pub(super) fn tick(&mut self, dry: [f64; 2], wet: [f64; 2]) -> [f64; 2] {
        let input = [dry[0], dry[1], wet[0], wet[1]];
        let mut previous = [0.0; 4];
        let mut out = wet;
        for (split, band) in self.splits.iter_mut().zip(&mut self.bands) {
            let low = split.process(input);
            let region = std::array::from_fn(|i| low[i] - previous[i]);
            band.apply(region, self.rise, &mut out);
            previous = low;
        }
        let high = std::array::from_fn(|i| input[i] - previous[i]);
        self.top.apply(high, self.rise, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::Processor;
    use std::f64::consts::TAU;

    #[test]
    fn equal_signals_null_exactly_at_all_rates() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let mut p = Processor::new(rate);
            for i in 0..4096 {
                let t = f64::from(i) * TAU / rate;
                let x = [(80.0 * t).cos(), (9800.0 * t).sin()];
                assert_eq!(p.tick(x, x), x);
            }
        }
    }

    #[test]
    fn dry_signal_cannot_leak_or_create_unbounded_makeup() {
        let mut p = Processor::new(48_000.0);
        for _ in 0..1024 {
            assert_eq!(p.tick([1.0; 2], [0.0; 2]), [0.0; 2]);
        }
        let [left, right] = p.tick([1.0; 2], [1e-10, -5e-11]);
        assert!((0.0..=5.1e-10).contains(&left));
        assert_eq!(right, left * -0.5);
    }

    #[test]
    fn dry_bass_suppresses_treble_in_wet_signal() {
        let mut p = Processor::new(48_000.0);
        let mut bass = 0.0;
        let mut treble = 0.0;
        for i in 0..4800 {
            let t = f64::from(i) * TAU / 48_000.0;
            let lo = (60.0 * t).sin();
            let hi = (10_000.0 * t).sin();
            let [out, _] = p.tick([lo; 2], [lo + hi; 2]);
            if i >= 2400 {
                bass += out * lo;
                treble += out * hi;
            }
        }
        assert!(bass > 1000.0);
        assert!(treble.abs() < bass * 0.1);
    }
}
