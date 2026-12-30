//! Use each dry band's envelope to articulate the same region of the wet signal.
//! Difference adjacent lowpasses in parallel so unity gains reconstruct the input.
use std::f64::consts::{PI, SQRT_2};

// Keep a little bias toward unity below the detector floor.
const FLOOR: f64 = 1e-12;
const MAX_GAIN: f64 = 5.0;
const BASS_BANDS: usize = 2;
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
            if s1.abs().max(s2.abs()) < 1e-30 {
                *s1 = 0.0;
                *s2 = 0.0;
            }
            *x = low;
        }
        frame
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Bass {
    Envelope,
    Signed,
}

#[derive(Debug)]
struct Envelope {
    weight: f64,
    dry: f64,
    wet: f64,
    gain: f64,
    mode: Bass,
}

impl Envelope {
    fn new(rate: f64, seconds: f64, mode: Bass) -> Self {
        Self {
            weight: 1.0 - (-1.0 / (rate * seconds)).exp(),
            dry: 0.0,
            wet: 0.0,
            gain: 1.0,
            mode,
        }
    }

    fn apply(&mut self, [dl, dr, wl, wr]: [f64; 4], rise: f64, out: &mut [f64; 2]) {
        self.dry += self.weight * (dl * dl + dr * dr - self.dry);
        self.wet += self.weight * (wl * wl + wr * wr - self.wet);
        if self.dry < 1e-30 {
            self.dry = 0.0;
        }
        if self.wet < 1e-30 {
            self.wet = 0.0;
        }
        let target = ((self.dry + FLOOR) / (self.wet + FLOOR))
            .sqrt()
            .min(MAX_GAIN);
        // Attenuate immediately when a loud carrier returns after a gap.
        self.gain = target.min(self.gain + rise * (target - self.gain));
        let gain = match self.mode {
            Bass::Envelope => self.gain,
            Bass::Signed => {
                // Find one scalar that puts the wet stereo pair as close as
                // possible to the dry pair. It may reverse both polarities.
                // Limit the fit near zero crossings with the running envelope.
                let fit = (dl * wl + dr * wr + FLOOR) / (wl * wl + wr * wr + FLOOR);
                let bound = MAX_GAIN.min(2.0 * self.gain);
                fit.clamp(-bound, bound)
            }
        };
        // Add only the change. Equal dry and wet always null exactly.
        out[0] += wl * (gain - 1.0);
        out[1] += wr * (gain - 1.0);
    }
}

#[derive(Debug)]
pub(super) struct Processor {
    splits: [Lowpass; SPLITS.len()],
    bands: [Envelope; SPLITS.len()],
    top: Envelope,
    rise: f64,
    broad: Envelope,
    broad_rise: f64,
}

impl Default for Processor {
    fn default() -> Self {
        Self::new(48_000., Bass::Signed)
    }
}

impl Processor {
    pub(super) fn new(rate: f64, bass: Bass) -> Self {
        Self {
            // The direct clean path can run at 8 kHz. Collapse unavailable
            // upper regions to zero width, keeping every pole below Nyquist.
            splits: SPLITS.map(|hz| Lowpass::new(rate, hz.min(0.45 * rate))),
            bands: std::array::from_fn(|i| {
                let mode = if i < BASS_BANDS { bass } else { Bass::Envelope };
                // Give bass more time. The short treble window keeps hats crisp.
                let seconds = (0.17 / SPLITS[i]).max(0.00035);
                Envelope::new(rate, seconds, mode)
            }),
            top: Envelope::new(rate, 0.00035, Bass::Envelope),
            broad: Envelope::new(rate, 0.003, Bass::Envelope),
            broad_rise: 1.0 - (-1.0 / (rate * 0.0006)).exp(),
            rise: 1.0 - (-1.0 / (rate * 0.00012)).exp(),
        }
    }

    pub(super) fn tick(&mut self, dry: [f64; 2], wet: [f64; 2], link: f64) -> [f64; 2] {
        let input = [dry[0], dry[1], wet[0], wet[1]];
        let mut previous = [0.0; 4];
        let mut out = wet;
        let mut linked = wet;
        for (i, (split, band)) in self.splits.iter_mut().zip(&mut self.bands).enumerate() {
            // Both paths share the two bass bands. Keep both sets of
            // upper envelopes running, even at the ends of the Link knob.
            if i == BASS_BANDS {
                linked = out;
                let upper = std::array::from_fn(|j| input[j] - previous[j]);
                self.broad.apply(upper, self.broad_rise, &mut linked);
            }
            let low = split.process(input);
            let region = std::array::from_fn(|i| low[i] - previous[i]);
            band.apply(region, self.rise, &mut out);
            previous = low;
        }
        let high = std::array::from_fn(|i| input[i] - previous[i]);
        self.top.apply(high, self.rise, &mut out);
        if link == 0.0 {
            out
        } else if link == 1.0 {
            linked
        } else {
            std::array::from_fn(|i| out[i] + link * (linked[i] - out[i]))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Bass, Envelope, Processor};
    use std::f64::consts::TAU;

    #[test]
    fn equal_signals_null_exactly_at_all_rates() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let mut p = Processor::new(rate, Bass::Envelope);
            let mut signed = Processor::new(rate, Bass::Signed);
            for i in 0..4096 {
                let t = f64::from(i) * TAU / rate;
                let x = [(80.0 * t).cos(), (9800.0 * t).sin()];
                assert_eq!(p.tick(x, x, 0.), x);
                assert_eq!(signed.tick(x, x, 0.36), x);
            }
        }
    }

    #[test]
    fn dry_signal_cannot_leak_or_create_unbounded_makeup() {
        let mut p = Processor::new(48_000.0, Bass::Envelope);
        for _ in 0..1024 {
            assert_eq!(p.tick([1.0; 2], [0.0; 2], 0.), [0.0; 2]);
        }
        let [left, right] = p.tick([1.0; 2], [1e-10, -5e-11], 0.);
        assert!((0.0..=5.1e-10).contains(&left));
        assert_eq!(right, left * -0.5);
    }

    #[test]
    fn linking_only_crossfades_the_upper_correction() {
        let mut separate = Processor::new(48_000., Bass::Signed);
        let mut partial = Processor::new(48_000., Bass::Signed);
        let mut linked = Processor::new(48_000., Bass::Signed);
        let mut difference = 0.;
        for i in 0..4096 {
            let t = f64::from(i) * TAU / 48_000.;
            let dry = [(75. * t).cos(), (1400. * t).sin()];
            let wet = [(2000. * t).cos(), (50. * t).sin()];
            let a = separate.tick(dry, wet, 0.);
            let b = linked.tick(dry, wet, 1.);
            let c = partial.tick(dry, wet, 0.4);
            for ch in 0..2 {
                assert!((c[ch] - (0.6 * a[ch] + 0.4 * b[ch])).abs() < 1e-12);
                difference += (a[ch] - b[ch]).abs();
            }
        }
        assert!(difference > 1.);
    }

    #[test]
    fn signed_bass_can_flip_both_channels_and_still_respects_the_gain_limit() {
        let mut band = Envelope::new(48_000., 0.0015, Bass::Signed);
        for _ in 0..4096 {
            let mut out = [0.125, -0.0625];
            band.apply([-0.25, 0.125, out[0], out[1]], 0.1, &mut out);
            assert!((out[0] + 0.25).abs() < 1e-9);
            assert_eq!(out[0], -2. * out[1]);
        }
        for _ in 0..4096 {
            let mut out = [1e-5, 0.];
            band.apply([-1., 0., out[0], out[1]], 0.1, &mut out);
            assert!((-5.01e-5..0.).contains(&out[0]));
            assert_eq!(out[1], 0.);
        }
    }

    #[test]
    fn dry_bass_suppresses_treble_in_wet_signal() {
        let mut p = Processor::new(48_000.0, Bass::Envelope);
        let mut bass = 0.0;
        let mut treble = 0.0;
        for i in 0..4800 {
            let t = f64::from(i) * TAU / 48_000.0;
            let lo = (60.0 * t).sin();
            let hi = (10_000.0 * t).sin();
            let [out, _] = p.tick([lo; 2], [lo + hi; 2], 0.);
            if i >= 2400 {
                bass += out * lo;
                treble += out * hi;
            }
        }
        assert!(bass > 1000.0);
        assert!(treble.abs() < bass * 0.1);
    }
}
