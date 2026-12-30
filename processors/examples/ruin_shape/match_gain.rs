//! Slow, stereo-linked loudness compensation. K-weighting is confined to the
//! detector. This is a running energy ratio, not a gated LUFS meter.
use std::f64::consts::PI;

#[derive(Debug)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [[f64; 2]; 4],
}

impl Biquad {
    // BS.1770 K-weighting stages with the corner frequencies prewarped
    // at the host rate. Keep the RLB numerator at [1, -2, 1].
    fn shelf(rate: f64) -> Self {
        let k = (PI * 1681.974450955533 / rate).tan();
        let t = k / 0.7071752369554196;
        let high = 10_f64.powf(3.999843853973347 / 20.0);
        let mid = high.powf(0.4996667741545416);
        let d = 1.0 + t + k * k;
        Self {
            b: [
                (high + mid * t + k * k) / d,
                2.0 * (k * k - high) / d,
                (high - mid * t + k * k) / d,
            ],
            a: [2.0 * (k * k - 1.0) / d, (1.0 - t + k * k) / d],
            z: [[0.0; 2]; 4],
        }
    }

    fn highpass(rate: f64) -> Self {
        let k = (PI * 38.13547087602444 / rate).tan();
        let t = k / 0.5003270373238773;
        let d = 1.0 + t + k * k;
        Self {
            b: [1.0, -2.0, 1.0],
            a: [2.0 * (k * k - 1.0) / d, (1.0 - t + k * k) / d],
            z: [[0.0; 2]; 4],
        }
    }

    fn process(&mut self, mut frame: [f64; 4]) -> [f64; 4] {
        for (sample, state) in frame.iter_mut().zip(&mut self.z) {
            let x = *sample;
            let y = self.b[0] * x + state[0];
            state[0] = self.b[1] * x - self.a[0] * y + state[1];
            state[1] = self.b[2] * x - self.a[1] * y;
            if state[0].abs().max(state[1].abs()) < 1e-30 {
                *state = [0.0; 2];
            }
            *sample = y;
        }
        frame
    }
}

#[derive(Debug)]
pub(super) struct Processor {
    shelf: Biquad,
    highpass: Biquad,
    average: f64,
    smooth: f64,
    energy: [f64; 2],
    gain: f64,
    weight: f64,
}

impl Processor {
    pub(super) fn new(rate: f64) -> Self {
        Self {
            shelf: Biquad::shelf(rate),
            highpass: Biquad::highpass(rate),
            average: 1.0 - (-1.0 / (rate * 0.4)).exp(),
            smooth: 1.0 - (-1.0 / (rate * 0.06)).exp(),
            energy: [0.0; 2],
            gain: 1.0,
            weight: 0.0,
        }
    }

    pub(super) fn tick(&mut self, dry: [f64; 2], wet: [f64; 2]) -> [f64; 2] {
        let sidechain = self.shelf.process([dry[0], dry[1], wet[0], wet[1]]);
        let [dl, dr, wl, wr] = self.highpass.process(sidechain);
        let power = [dl * dl + dr * dr, wl * wl + wr * wr];
        for (energy, p) in self.energy.iter_mut().zip(power) {
            *energy += self.average * (p - *energy);
            if *energy < 1e-30 {
                *energy = 0.0;
            }
        }

        // Normalize the smoother by its accumulated weight at startup so
        // attenuation needn't wait 60 ms. Ease in the +12 dB boost ceiling.
        let [reference, effect] = self.energy;
        if reference.max(effect) > 1e-9 {
            self.weight += self.smooth * (1.0 - self.weight);
            let target = ((reference + 1e-10) / (effect + 1e-10))
                .sqrt()
                .clamp(1.0 / 64.0, 1.0 + 3.0 * self.weight);
            self.gain += self.smooth / self.weight * (target - self.gain);
        } else {
            self.weight = 0.0;
        }
        wet.map(|sample| sample * self.gain)
    }
}

#[cfg(test)]
mod tests {
    use super::{Biquad, Processor};
    use std::f64::consts::TAU;

    #[test]
    fn reproduces_bs1770_coefficients_at_48_khz() {
        let shelf = Biquad::shelf(48_000.0);
        let hp = Biquad::highpass(48_000.0);
        let reference = [
            1.53512485958697,
            -2.69169618940638,
            1.19839281085285,
            -1.69065929318241,
            0.73248077421585,
            1.0,
            -2.0,
            1.0,
            -1.99004745483398,
            0.99007225036621,
        ];
        let coefficients = shelf.b.into_iter().chain(shelf.a).chain(hp.b).chain(hp.a);
        for (value, expected) in coefficients.zip(reference) {
            assert!((value - expected).abs() < 1e-12);
        }
    }

    #[test]
    fn corrects_a_uniform_level_change_without_moving_the_stereo_image() {
        for rate in [44_100, 48_000, 96_000, 192_000] {
            let mut processor = Processor::new(f64::from(rate));
            for i in 0..rate {
                let x = 0.2 * (TAU * 1000.0 * f64::from(i) / f64::from(rate)).cos();
                let [l, r] = processor.tick([x, -x * 0.5], [4.0 * x, -2.0 * x]);
                assert_eq!(r, -l * 0.5);
                if i > rate / 2 {
                    assert!((l - x).abs() < 1e-6);
                }
            }
        }
    }

    #[test]
    fn relearns_the_cut_after_a_long_pause() {
        let mut processor = Processor::new(48_000.0);
        processor.tick([0.5; 2], [0.5; 2]);
        for _ in 0..480_000 {
            processor.tick([0.0; 2], [0.0; 2]);
        }
        let [l, _] = processor.tick([0.0625; 2], [0.5; 2]);
        assert!((l - 0.0625).abs() < 1e-4);
    }

    #[test]
    fn silence_stays_silent_and_near_silence_cannot_cause_runaway_makeup() {
        let mut processor = Processor::new(48_000.0);
        for i in 0..48_000 {
            let x = if i % 2 == 0 { 0.5 } else { -0.5 };
            assert_eq!(processor.tick([x; 2], [0.0; 2]), [0.0; 2]);
        }
        let [l, r] = processor.tick([0.5; 2], [1e-12, -1e-12]);
        assert!((3.99e-12..=4e-12).contains(&l));
        assert_eq!(r, -l);
    }
}
