//! Stereo distortion with a finite charge for each new attack.
#![forbid(unsafe_code)]

use std::f64::consts::TAU;

use airwindows_dsp::{
    Kernel, Metadata, Parameter, Precision, math::smoothstep, noise::flush_tiny, ramp::Smoother,
};

const PARAMS: &[Parameter; 5] = &[
    Parameter::percent("Drive", 0.5),
    Parameter::new("Lifetime", 0.5).curve(lifetime).unit("ms"),
    Parameter::percent("Sensitivity", 0.5),
    Parameter::percent("Residue", 0.),
    Parameter::percent("Dry/Wet", 1.),
];

fn lifetime(value: f64) -> f64 {
    1.5 * (6. * value).exp2()
}

airwindows_dsp::plugin!(
    stereo,
    State,
    Metadata::stereo("Spit", PARAMS).with_tail(|_| 0)
);

#[derive(Default)]
struct Coefficients {
    split: f64,
    fast: f64,
    catch: f64,
    release: f64,
}

impl Coefficients {
    fn new(rate: f64) -> Self {
        // Include enough samples at low graph rates that individual noise
        // peaks don't keep buying new attacks on a sustained cymbal.
        let fast = (rate * 0.0005).max(18.);
        Self {
            split: 1. - (-TAU * 1900. / rate).exp(),
            fast: 1. - (-1. / fast).exp(),
            catch: 1. - (-1. / (fast + rate * 0.00065)).exp(),
            release: 1. - (-1. / (rate * 0.029)).exp(),
        }
    }
}

#[derive(Default)]
struct Band {
    power: f64,
    bed: f64,
    crest: f64,
}

impl Band {
    fn rise(&mut self, peak: f64, floor: f64, c: &Coefficients) -> f64 {
        // Flush each follower independently. The short window can reach
        // subnormal values well before the slower reference dies away.
        self.power = flush_tiny(self.power + c.fast * (peak * peak - self.power));
        let rise = self.power / (self.bed + floor);
        // Remember the crest of recent power, so periodic sharp edges like
        // those of a sawtooth count as one attack. Lag the crest just enough
        // for the leading edge of a new hit to overtake it.
        self.crest = flush_tiny(self.power.max(self.crest * (1. - c.release)));
        self.bed = flush_tiny(self.bed + c.catch * (self.crest - self.bed));
        rise
    }
}

#[derive(Default)]
struct Detector {
    low: [f64; 2],
    full: Band,
    bright: Band,
    peak: f64,
    charge: f64,
}

impl Detector {
    fn tick(&mut self, input: [f64; 2], c: &Coefficients, threshold: f64, cost: f64) -> f64 {
        let mut peak = 0_f64;
        let mut edge = 0_f64;
        for (x, low) in input.into_iter().zip(&mut self.low) {
            let x = x.clamp(-8., 8.);
            let high = x - *low;
            *low = flush_tiny(*low + c.split * high);
            peak = peak.max(x.abs());
            edge = edge.max(high.abs());
        }
        // Stereo-linked reference for the shaper. Keep a quiet hit quiet.
        self.peak = peak.max(self.peak * (1. - c.release)).clamp(1e-5, 1.);

        // A bright attack can cut through a much louder bass note. Give
        // that detector a small share of the full-band floor so the bass
        // itself doesn't fire it on each zero crossing.
        let floor = 1e-9 + 0.00075 * self.full.bed;
        let rise = self
            .full
            .rise(peak, 1e-10, c)
            .max(self.bright.rise(edge, floor, c));
        let refill = smoothstep(1.8 * (rise / threshold - 1.));
        self.charge = (self.charge - cost).max(refill);
        smoothstep(self.charge)
    }
}

// Average two curves along the last sample slope, centered on the current
// sample. Centering preserves an immediate attack and gives exact silence
// at zero even after a hot sample. This smooths rapid folds, not the dry path.
//
// With u = sqrt(1+x²), the primitives of sin(atan x) and sin(5 atan x)
// are u and u + 12/u - 16/(3 u³). Factor the difference of each primitive
// before dividing by the interval width so flat inputs work without a branch.
fn shape(x: f64, previous: f64, drive: f64, charge: f64) -> f64 {
    let slope = 0.5 * (x - previous);
    let ends = [x - slope, x + slope];
    let power = drive * drive;
    let gain = 1. + 18. * power;
    let [u, v] = ends.map(|z| (1. + (gain * z).powi(2)).sqrt());
    let clip = (2. * gain * x) / (u + v);

    // As the budget runs out, sweep the folds out towards the peaks.
    let fold_gain = 1.55 + 5.2 * charge * charge;
    let [u, v] = ends.map(|z| (1. + (fold_gain * z).powi(2)).sqrt());
    let p = u.recip();
    let q = v.recip();
    let fold = (2. * fold_gain * x) / (u + v)
        * (1. - p * q * (12. - (16. / 3.) * (p * p + p * q + q * q)));
    clip + 0.55 * power * (fold - clip)
}

#[derive(Default)]
struct State {
    rate: f64,
    coefficients: Coefficients,
    detector: Detector,
    previous: [f64; 2],
    drive: Smoother,
    cost: Smoother,
    threshold: Smoother,
    residue: Smoother,
    wet: Smoother,
}

impl State {
    fn tick(&mut self, dry: [f64; 2]) -> [f64; 2] {
        let drive = self.drive.advance();
        let residue = self.residue.advance();
        let attack = self.detector.tick(
            dry,
            &self.coefficients,
            self.threshold.advance(),
            self.cost.advance(),
        );
        let charge = residue + (1. - residue) * attack;
        let amount = self.wet.advance() * drive * (2. - drive) * charge;
        let previous = std::mem::replace(&mut self.previous, dry);
        if amount == 0. {
            return dry;
        }
        let scale = self.detector.peak;
        std::array::from_fn(|i| {
            let wet = scale * shape(dry[i] / scale, previous[i] / scale, drive, charge);
            dry[i] * (1. - amount) + amount * wet
        })
    }
}

impl Kernel<5> for State {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn render(
        &mut self,
        _: Precision,
        rate: f64,
        &[drive, time, sensitivity, residue, wet]: &[f32; 5],
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let ramp = if self.rate == rate {
            (rate * 0.003).round() as usize
        } else {
            *self = Self {
                rate,
                coefficients: Coefficients::new(rate),
                ..Self::default()
            };
            0
        };
        self.drive.set(f64::from(drive), ramp);
        self.cost
            .set(1000. / (rate * lifetime(f64::from(time))), ramp);
        self.threshold
            .set(1.52 + 1.88 * (1. - f64::from(sensitivity)).powi(2), ramp);
        self.residue.set(f64::from(residue), ramp);
        self.wet.set(f64::from(wet), ramp);
        for (l, r) in left.iter_mut().zip(right) {
            [*l, *r] = self.tick([*l, *r]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Kernel, Precision, State, TAU, shape};

    const HIT: [f32; 5] = [1., 0.5, 0.5, 0., 1.];

    fn process(rate: f64, controls: [f32; 5], input: &[f64]) -> Vec<f64> {
        let mut left = input.to_vec();
        let mut right = vec![0.; input.len()];
        State::default().render(Precision::Double, rate, &controls, &mut left, &mut right);
        assert!(right.iter().all(|&x| x == 0.));
        left
    }

    #[test]
    fn averaged_shaper_matches_integrating_the_two_waves() {
        for (x, previous) in [(0.2, 0.2), (0.3, 0.3 + 1e-12), (-0.1, 0.9), (0.6, -1.)] {
            for (drive, charge) in [(1., 1.), (0.65, 0.14), (0.8, 0.9)] {
                let mean = (0..8192)
                    .map(|i| {
                        let z: f64 = x + (x - previous) * ((f64::from(i) + 0.5) / 8192. - 0.5);
                        let clip = (z * (1. + 18. * drive * drive)).atan().sin();
                        let fold = (5. * (z * (1.55 + 5.2 * charge * charge)).atan()).sin();
                        clip + (fold - clip) * 0.55 * drive * drive
                    })
                    .sum::<f64>()
                    / 8192.;
                let y = shape(x, previous, drive, charge);
                assert!((y - mean).abs() < 1e-7);
                assert_eq!(-y, shape(-x, -previous, drive, charge));
            }
        }
    }

    #[test]
    fn attack_is_immediate_and_lifetime_is_in_milliseconds() {
        for rate in [8000., 44100., 47952.048, 96000., 192000.] {
            let step = vec![0.4; (rate * 0.12) as usize];
            for (time, ms) in [(0., 1.5), (0.5, 12.), (1., 96.)] {
                let mut controls = HIT;
                controls[1] = time;
                let output = process(rate, controls, &step);
                assert!((output[0] - step[0]).abs() > 0.01);
                let end = output
                    .iter()
                    .rposition(|&y| y != 0.4)
                    .expect("changed attack");
                // The step can still refill the budget for its first 3 ms.
                let elapsed = 1000. * (end + 1) as f64 / rate;
                assert!(
                    (ms..ms + 3.).contains(&elapsed),
                    "{rate} Hz, {ms} ms: {elapsed}"
                );
            }
        }
    }

    #[test]
    fn sustained_bright_noise_and_periodic_edges_run_out_of_charge() {
        let mut seed = 1_u32;
        let noise: Vec<_> = (0..24000)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                f64::from(seed) / f64::from(u32::MAX) - 0.5
            })
            .collect();
        let saw: Vec<_> = (0..24000)
            .map(|i| (f64::from(i) * 55. / 48000.).fract() - 0.5)
            .collect();
        for dry in [&noise, &saw] {
            let output = process(48000., HIT, dry);
            assert_ne!(output[..480], dry[..480]);
            assert_eq!(output[2400..], dry[2400..]);
            let with_residue = process(48000., [1.; 5], dry);
            assert_ne!(with_residue[12000..], dry[12000..]);
        }
    }

    #[test]
    fn repeated_hits_recharge_even_at_quiet_levels() {
        // Four strikes 50 ms apart, each ringing into the next.
        let roll: Vec<_> = (0..9600)
            .map(|i| {
                (TAU * 440. * f64::from(i) / 48000.).sin() * (-f64::from(i % 2400) / 480.).exp()
            })
            .collect();
        for gain in [0.003, 0.8] {
            let dry: Vec<_> = roll.iter().map(|x| x * gain).collect();
            let output = process(48000., HIT, &dry);
            for (a, b) in dry.chunks(2400).zip(output.chunks(2400)) {
                let difference = a
                    .iter()
                    .zip(b)
                    .map(|(x, y)| (x - y).abs())
                    .fold(0., f64::max);
                assert!(difference > gain * 0.2);
                assert_eq!(a[1200..], b[1200..]);
            }
        }
    }

    #[test]
    fn a_quiet_bright_hit_can_reopen_a_sub_in_the_other_channel() {
        let bass: Vec<_> = (0..9600)
            .map(|i| 0.6 * (TAU * f64::from(i) / 800.).sin())
            .collect();
        let render = |sensitivity| {
            let mut left = bass.clone();
            let mut right: Vec<_> = (0..9600)
                .map(|i| {
                    if i < 4800 {
                        0.
                    } else {
                        0.09 * (TAU * f64::from(i) / 8.).sin()
                    }
                })
                .collect();
            let mut controls = HIT;
            controls[2] = sensitivity;
            State::default().render(Precision::Double, 48000., &controls, &mut left, &mut right);
            left
        };
        let high = render(1.);
        assert_eq!(bass[2400..4800], high[2400..4800]);
        assert_ne!(bass[4800..5400], high[4800..5400]);
        assert_eq!(bass[7200..], high[7200..]);
        assert_eq!(bass[2400..], render(0.)[2400..]);
    }

    #[test]
    fn overload_does_not_ring_into_silence() {
        let peak = f64::from(f32::MAX);
        for rate in [8000., 48000., 192000.] {
            let output = process(rate, [1.; 5], &[peak, -peak, 0., 0., 0.]);
            assert!(output.iter().all(|x| x.abs() <= 1.));
            assert_eq!(output[2..], [0.; 3]);
        }
    }

    #[test]
    fn bypass_is_exact_and_automation_ignores_callback_splits() {
        let dry: Vec<_> = (0..2048)
            .map(|i| 0.8 * (0.071 * f64::from(i)).cos())
            .collect();
        for index in [0, 4] {
            let mut p = [1.; 5];
            p[index] = 0.;
            assert_eq!(dry, process(48000., p, &dry));
        }
        let render = |block| {
            let mut state = State::default();
            let mut left = dry.clone();
            let mut right: Vec<_> = dry.iter().map(|x| -x).collect();
            for ((a, b), p) in left.chunks_mut(512).zip(right.chunks_mut(512)).zip([
                HIT,
                [1.; 5],
                [0.; 5],
                [0.9, 0.1, 0.6, 0.3, 0.8],
            ]) {
                for (l, r) in a.chunks_mut(block).zip(b.chunks_mut(block)) {
                    state.render(Precision::Double, 48000., &p, l, r);
                }
            }
            assert!(left.iter().zip(&right).all(|(&l, &r)| l == -r));
            assert_eq!(left[1168..1536], dry[1168..1536]);
            left
        };
        assert_eq!(render(1), render(512));
        assert_eq!(render(37), render(512));
    }
}
