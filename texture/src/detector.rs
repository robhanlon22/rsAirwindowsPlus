//! Frequency-bin models used only for analysis. Stereo observations share
//! a phase advance, covariance and mask but retain separate complex states.

use super::{Complex64, Detector};

type Stereo = [Complex64; 2];

fn energy(x: Stereo) -> f64 {
    x[0].norm_sqr() + x[1].norm_sqr()
}

struct Smoothing {
    memory: f64,
    phase: f64,
    envelope: f64,
    release: f64,
    drift: f64,
}

impl Smoothing {
    fn new(hop_ms: f64, memory_ms: f64) -> Self {
        let memory = 1.0 - (-hop_ms / memory_ms).exp();
        Self {
            memory,
            phase: 1.0 - (-hop_ms / 16.0).exp(),
            envelope: 1.0 - (-hop_ms / 20.0).exp(),
            release: (-hop_ms / 12.0).exp(),
            // Choose Q/R so that stationary noise gives a steady-state
            // Kalman gain equal to the memory smoother's update coefficient.
            drift: memory * memory / (1.0 - memory),
        }
    }
}

// Expected prediction error for unit white noise, in the constant-gain
// bin-center model. Quarter-hop Hann windows correlate at lags 1, 2 and 3.
// In a moving bin this is a calibration, not a probability.
fn noise_factor(gain: f64) -> f64 {
    const R1: f64 = 0.659_154_943_093_148_7;
    const R2: f64 = 1.0 / 6.0;
    const R3: f64 = 2.0 / 3.0 - R1;
    let retain = 1.0 - gain;
    let cross = gain * (R1 + retain * (R2 + retain * R3));
    // The predictor weights are gain * retain^(lag - 1). Its variance
    // is (gain + 2 * retain * cross) / (2 - gain). Invert the variance
    // of the difference between the observation and this predictor.
    (2.0 - gain) / (2.0 * (1.0 - cross))
}

#[derive(Clone, Copy, Default)]
struct Evidence {
    power: f64,
    noise: f64,
    instant: f64,
    baseline: f64,
}

impl Evidence {
    // Smooth the evidence over adjacent bins before taking ratios. Quiet
    // neighbors then have little influence on an isolated strong component.
    fn smooth(self, left: Self, right: Self) -> Self {
        Self {
            power: left.power + 2.0 * self.power + right.power,
            noise: left.noise + 2.0 * self.noise + right.noise,
            instant: left.instant + 2.0 * self.instant + right.instant,
            baseline: left.baseline + 2.0 * self.baseline + right.baseline,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Bin {
    last: Stereo,
    cross: Complex64,
    estimate: Stereo,
    variance: f64,
    observation_noise: f64,
    innovation_power: f64,
    envelope: f64,
    attack: f64,
    evidence: Evidence,
}

const FLOOR: f64 = 1e-40;

// A perfectly steady input can leave the energy nonzero while the attack,
// innovation or one component of a phasor decays indefinitely.
fn release(x: f64) -> f64 {
    if x.abs() < FLOOR * FLOOR { 0.0 } else { x }
}

fn release_complex(x: Complex64) -> Complex64 {
    Complex64::new(release(x.re), release(x.im))
}

impl Bin {
    // Both channels have the same scalar Kalman gain. The phase transition
    // has unit magnitude, so it preserves the previous covariance.
    fn kalman_gain(&mut self, time: &Smoothing) -> f64 {
        let power = self.evidence.power;
        // Estimate R from single-step phase errors. If the Kalman predictor
        // has extra error (e.g. when pitch bends), match the lagged innovation
        // covariance S ≈ P⁻ + R by raising the process variance. Keep the
        // nominal drift as a lower bound. Neither term sees this frame yet.
        let observed = self.observation_noise.clamp(0.05 * power, power);
        let prior = (self.variance + time.drift * power).max(self.innovation_power - observed);
        let gain = prior / (prior + observed);
        let retain = 1.0 - gain;
        self.variance = retain * retain * prior + gain * gain * observed;
        gain
    }

    fn observe(&mut self, x: Stereo, detector: Detector, time: &Smoothing) {
        let power = energy(x);
        if power < FLOOR {
            *self = Self::default();
            return;
        }
        self.evidence.instant = power;
        self.evidence.baseline = self.envelope;
        self.envelope += time.envelope * (power - self.envelope);

        let strength = self.cross.norm_sqr();
        if strength > FLOOR * FLOOR {
            let rotation = self.cross / strength.sqrt();
            let predicted = self.estimate.map(|z| z * rotation);
            let error = [x[0] - predicted[0], x[1] - predicted[1]];
            let error_power = energy(error);
            let gain = match detector {
                Detector::Phase => 1.0,
                Detector::Kalman => {
                    let gain = self.kalman_gain(time);
                    let single = [
                        x[0] - self.last[0] * rotation,
                        x[1] - self.last[1] * rotation,
                    ];
                    let observed = energy(single) * noise_factor(1.);
                    self.observation_noise = release(
                        self.observation_noise + time.memory * (observed - self.observation_noise),
                    );
                    self.innovation_power = release(
                        self.innovation_power + time.memory * (error_power - self.innovation_power),
                    );
                    gain
                }
            };
            let noise = error_power * noise_factor(gain);
            self.evidence.noise =
                release(self.evidence.noise + time.memory * (noise - self.evidence.noise));
            self.evidence.power += time.memory * (power - self.evidence.power);
            self.estimate = match detector {
                Detector::Phase => x,
                Detector::Kalman => [
                    release_complex(predicted[0] + error[0] * gain),
                    release_complex(predicted[1] + error[1] * gain),
                ],
            };
        } else {
            // Wait for two observations before trusting a phase advance.
            self.estimate = x;
            self.variance = power;
            self.observation_noise = power;
            self.innovation_power = power;
            self.evidence.power = power;
            self.evidence.noise = power;
        }
        // This frame's increment may only predict subsequent observations.
        let cross = x[0] * self.last[0].conj() + x[1] * self.last[1].conj();
        self.cross = release_complex(self.cross + (cross - self.cross) * time.phase);
        self.last = x;
    }

    fn gain(&mut self, energy: Evidence, decay: f64, [body, attack, texture]: [f64; 3]) -> f64 {
        // The shared positive flux detector takes the first share of a
        // rising bin. Predictability divides the rest between Body and Texture.
        let reference = 2.0 * energy.baseline;
        let rise = (energy.instant - reference) / (energy.instant + reference + FLOOR);
        self.attack = release(rise.max(self.attack * decay));
        let predictable = (1.0 - energy.noise / (energy.power + FLOOR)).clamp(0.0, 1.0);
        let steady = texture + predictable * (body - texture);
        steady + self.attack * (attack - steady)
    }
}

pub(super) fn apply(
    bins: &mut [Bin],
    spectrum: &mut [Complex64],
    detector: Detector,
    hop_ms: f64,
    memory_ms: f64,
    gains: [f64; 3],
) {
    let time = Smoothing::new(hop_ms, memory_ms);
    let size = spectrum.len();
    for (k, bin) in bins.iter_mut().enumerate() {
        // Pack stereo as left + i*right for one FFT. These two coefficients
        // are L+iR and L-iR, preserving stereo inner products up to scale.
        let mirror = (size - k) & (size - 1);
        let x = [spectrum[k], spectrum[mirror].conj()];
        bin.observe(x, detector, &time);
    }

    for k in 0..bins.len() {
        let adjacent = bins[k].evidence.smooth(
            bins[k.saturating_sub(1)].evidence,
            bins[(k + 1).min(bins.len() - 1)].evidence,
        );
        let delta = bins[k].gain(adjacent, time.release, gains) - 1.0;
        spectrum[k] *= delta;
        // A real, symmetric gain preserves stereo phase and channel ratios.
        if k > 0 && k < size / 2 {
            spectrum[size - k] *= delta;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Bin, Complex64, Detector, Smoothing};

    #[test]
    fn a_reversed_phase_increment_is_an_error_in_both_models() {
        let time = Smoothing::new(5., 85.);
        for model in [Detector::Phase, Detector::Kalman] {
            let mut bin = Bin::default();
            for x in [Complex64::ONE, Complex64::I, Complex64::ONE] {
                bin.observe([x, Complex64::ZERO], model, &time);
            }
            // A 90° advance predicted -1, the new observation was +1.
            // Using this frame's increment would suppress this error entirely.
            assert!(bin.evidence.noise > bin.evidence.power);
        }
    }

    #[test]
    fn stationary_bins_can_decay_to_zero_while_input_is_nonzero() {
        let time = Smoothing::new(5., 85.);
        for model in [Detector::Phase, Detector::Kalman] {
            let mut bin = Bin::default();
            for _ in 0..8192 {
                bin.observe([Complex64::ONE; 2], model, &time);
                bin.gain(bin.evidence, time.release, [1.; 3]);
            }
            assert_eq!(bin.attack, 0.);
            assert_eq!(bin.evidence.noise, 0.);
            assert!(bin.variance.is_finite() && bin.variance > 0.);
        }
    }
}
