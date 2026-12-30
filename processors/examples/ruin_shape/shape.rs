//! Let the dry hits open a gate on the entire ruined signal.

const MAX_GAIN: f64 = 8.;

#[derive(Debug)]
pub(super) struct Processor {
    hit: Envelope,
    body: Envelope,
}

impl Processor {
    pub(super) fn new(rate: f64) -> Self {
        Self {
            hit: Envelope::new(rate, 0.0014),
            body: Envelope::new(rate, 0.040),
        }
    }

    pub(super) fn tick(&mut self, dry: [f64; 2], wet: [f64; 2]) -> [f64; 2] {
        let hit = self.hit.power_ratio(dry, wet);
        let body = self.body.power_ratio(dry, wet);

        // Match short-term RMS, then push the gaps down further when the
        // wet signal fills them in. Cap the extra attack at about +2.6 dB.
        let gate = (hit / body).min(1.35);
        let gain = (hit.sqrt() * gate).min(MAX_GAIN);
        wet.map(|x| x * gain)
    }
}

// Keep both detectors above the subnormal range and approach unity in silence.
const FLOOR: f64 = 1e-20;

#[derive(Debug)]
struct Envelope {
    step: f64,
    dry: f64,
    wet: f64,
}

impl Envelope {
    fn new(rate: f64, seconds: f64) -> Self {
        Self {
            step: 1. - (-1. / (rate * seconds)).exp(),
            dry: FLOOR,
            wet: FLOOR,
        }
    }

    fn power_ratio(&mut self, dry: [f64; 2], wet: [f64; 2]) -> f64 {
        let power = |[l, r]: [f64; 2]| l * l + r * r + FLOOR;
        self.dry += self.step * (power(dry) - self.dry);
        self.wet += self.step * (power(wet) - self.wet);
        self.dry / self.wet
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_GAIN, Processor};

    #[test]
    fn identical_inputs_are_unchanged() {
        let mut shape = Processor::new(48_000.);
        for frame in [[0.; 2], [0.75, -0.1], [0.; 2], [-0.003, 0.01]] {
            assert_eq!(shape.tick(frame, frame), frame);
        }
    }

    #[test]
    fn follows_hits_without_mixing_in_dry_or_moving_the_stereo_image() {
        let wet = [0.25, -0.125];
        for rate in [44_100., 48_000., 96_000., 192_000.] {
            let mut shape = Processor::new(rate);
            let dry = [0.125, 0.25];
            assert_eq!(shape.tick(dry, wet), wet);
            for _ in 0..(rate * 0.05) as usize {
                shape.tick(dry, wet);
            }
            let mut gap = wet;
            for _ in 0..(rate * 0.005) as usize {
                gap = shape.tick([0.; 2], wet);
            }
            assert!(gap[0] < 0.01 * wet[0]);
            assert_eq!(gap[0], -2. * gap[1]);
            let attack = shape.tick(dry, wet);
            assert!(attack[0] > gap[0]);
            assert_eq!(attack[0], -2. * attack[1]);
        }
    }

    #[test]
    fn recovers_after_a_long_pause() {
        let mut shape = Processor::new(48_000.);
        shape.tick([1.; 2], [0.; 2]);
        for _ in 0..144_000 {
            assert_eq!(shape.tick([0.; 2], [0.; 2]), [0.; 2]);
        }
        let dry = [0.25, -0.125];
        let wet = dry.map(|x| x * 4.);
        let [l, r] = shape.tick(dry, wet);
        assert!((l - dry[0]).abs() < 1e-12);
        assert_eq!(r, -0.5 * l);
    }

    #[test]
    fn deep_nulls_cannot_demand_unbounded_gain() {
        let mut shape = Processor::new(48_000.);
        assert_eq!(shape.tick([1.; 2], [0.; 2]), [0.; 2]);
        let wet = [1e-12, 0.];
        assert_eq!(shape.tick([1.; 2], wet), wet.map(|x| x * MAX_GAIN));
    }
}
