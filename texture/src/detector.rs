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
    knee: f64,
    envelope: f64,
    release: f64,
    drift: f64,
}

impl Smoothing {
    fn new(hop_ms: f64, memory_ms: f64, detector: Detector) -> Self {
        let memory = 1.0 - (-hop_ms / memory_ms).exp();
        // Short memory leaves more uncertainty in the energy ratio.
        // Scale the soft knee with the approximate noise deviation of
        // the smoother. Keep the original hard threshold on Kalman.
        let (phase_ms, knee) = match detector {
            Detector::Phase => (7.0, 0.18 * memory.sqrt()),
            Detector::Kalman => (16.0, 0.0),
        };
        Self {
            memory,
            phase: 1.0 - (-hop_ms / phase_ms).exp(),
            knee,
            envelope: 1.0 - (-hop_ms / 20.0).exp(),
            release: (-hop_ms / 12.0).exp(),
            // Choose Q/R so that stationary noise gives a steady-state
            // Kalman gain equal to the memory smoother's update coefficient.
            drift: memory * memory / (1.0 - memory),
        }
    }
}

// Normalized Hann inner products at offsets of one and two hops.
const R1: f64 = 0.659_154_943_093_148_7;
const R2: f64 = 1.0 / 6.0;

// Expected prediction error for unit white noise, in the constant-gain
// bin-center model. Quarter-hop Hann windows correlate at lags 1, 2 and 3.
// In a moving bin this is a calibration, not a probability.
fn noise_factor(gain: f64) -> f64 {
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
    continuity: f64,
    // Only the local estimate carries over. The next two fields are
    // scratch for the frequency fit, independent of the gain settings.
    predictable: f64,
    blend: f64,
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

// Near DC and Nyquist a real tone contributes both counter-rotating
// phasors to a bin. A single rotation cannot follow their sum. Keep an
// extra observation only for the two bins at each end of the spectrum.
#[derive(Default)]
pub(super) struct EdgePairs {
    low: [Pair; 2],
    high: [Pair; 2],
}

#[derive(Default)]
struct Pair {
    older: Stereo,
    cross: f64,
    power: f64,
    frames: u8,
}

impl Pair {
    // Both rotations obey x[n] + x[n-2] = c x[n-1] with c = 2 cos(angle).
    // Estimate one real coefficient for both channels by weighted least
    // squares. Score each observation with the preceding fit only.
    fn observe(&mut self, x: Stereo, last: Stereo, distance: usize, alpha: f64) -> Option<f64> {
        if energy(x) < FLOOR {
            *self = Self::default();
            return None;
        }
        let older = std::mem::replace(&mut self.older, last);
        self.frames = self.frames.saturating_add(1);
        if self.frames < 3 {
            return None;
        }
        let c = (self.cross / (self.power + FLOOR)).clamp(-2.0, 2.0);
        let sum = [x[0] + older[0], x[1] + older[1]];
        let dot = (sum[0] * last[0].conj() + sum[1] * last[1].conj()).re;
        self.cross = release(self.cross + alpha * (dot - self.cross));
        self.power = release(self.power + alpha * (energy(last) - self.power));
        // An isolated impulse occupies at most four overlapping windows.
        // Wait for two complete observations of the recurrence so a click
        // keeps the same treatment across the entire spectrum.
        if self.frames <= 4 {
            return None;
        }
        let error = [sum[0] - last[0] * c, sum[1] - last[1] * c];
        // White-noise power of [1, -c, 1] on overlapping Hann frames.
        // One bin in, a quarter-hop rotates by ±π/2. The lag-one real
        // correlation vanishes and the lag-two term changes sign.
        let scale = if distance == 0 {
            2.0 + c * c + 2.0 * R2 - 4.0 * c * R1
        } else {
            2.0 + c * c - 2.0 * R2
        };
        Some(energy(error) / scale)
    }
}

// During an onset, a jump in level alone can bury the pitched decay in
// Texture for the entire Memory interval. Rotation preserves the previous
// norm, so the squared change in norm is the part of the prediction error
// that even a perfectly aligned observation would produce. Ease out just
// that part above twice the preceding envelope. Keep angular errors intact.
fn phase_error(error: f64, power: f64, previous: f64, envelope: f64) -> f64 {
    let threshold = 2.0 * envelope;
    if power <= threshold {
        return error;
    }
    let rise = 1.0 - threshold / power;
    let level_change = power.sqrt() - previous.sqrt();
    (error - rise.powi(2) * level_change.powi(2)).max(0.0)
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

    fn rotation_noise(
        &mut self,
        x: Stereo,
        previous_power: f64,
        detector: Detector,
        time: &Smoothing,
    ) -> Option<f64> {
        let strength = self.cross.norm_sqr();
        if strength <= FLOOR * FLOOR {
            return None;
        }
        let power = self.evidence.instant;
        let rotation = self.cross / strength.sqrt();
        let prior = match detector {
            Detector::Phase => self.last,
            Detector::Kalman => self.estimate,
        };
        let predicted = prior.map(|z| z * rotation);
        let error = [x[0] - predicted[0], x[1] - predicted[1]];
        let error_power = energy(error);
        Some(match detector {
            Detector::Phase => {
                let residual =
                    phase_error(error_power, power, previous_power, self.evidence.baseline);
                residual * noise_factor(1.0)
            }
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
                self.estimate = [
                    release_complex(predicted[0] + error[0] * gain),
                    release_complex(predicted[1] + error[1] * gain),
                ];
                error_power * noise_factor(gain)
            }
        })
    }

    fn observe(&mut self, x: Stereo, detector: Detector, time: &Smoothing, paired: Option<f64>) {
        let power = energy(x);
        if power < FLOOR {
            *self = Self::default();
            return;
        }
        let previous_power = self.evidence.instant;
        self.evidence.instant = power;
        self.evidence.baseline = self.envelope;
        self.envelope += time.envelope * (power - self.envelope);

        let noise = paired.or_else(|| self.rotation_noise(x, previous_power, detector, time));
        if let Some(noise) = noise {
            self.evidence.noise =
                release(self.evidence.noise + time.memory * (noise - self.evidence.noise));
            self.evidence.power += time.memory * (power - self.evidence.power);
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

    fn classify(&mut self, energy: Evidence, time: &Smoothing) {
        // The shared positive flux detector takes the first share of a
        // rising bin. Predictability divides the rest between Body and Texture.
        let reference = 2.0 * energy.baseline;
        let rise = (energy.instant - reference) / (energy.instant + reference + FLOOR);
        self.attack = release(rise.max(self.attack * time.release));
        let score = 1.0 - energy.noise / (energy.power + FLOOR);
        // Join the linear score with matching value and slope. A hard
        // threshold can make isolated bins appear and disappear in hiss.
        let knee = time.knee;
        let local = if knee > 0.0 && score < knee {
            knee * knee / (2.0 * knee - score)
        } else {
            score.clamp(0.0, 1.0)
        };
        if knee == 0.0 {
            self.predictable = local;
            return;
        }

        // Partly compensate for the loss of definition around moving
        // partials when grouping. This adds at most 1/27 to the Body
        // fraction and leaves both endpoints and the slope at zero alone.
        let local = local + 0.25 * local.powi(2) * (1.0 - local);
        // Let onsets replace old predictions quickly. Between attacks
        // steady the fraction before sharing evidence across frequencies.
        let strength = time.release * (1.0 - self.attack);
        self.continuity = release(local + strength * (self.continuity - local));
        self.predictable = self.continuity;
    }

    fn gain(&self, [body, attack, texture]: [f64; 3]) -> f64 {
        let steady = texture + self.predictable * (body - texture);
        steady + self.attack * (attack - steady)
    }
}

// Return the weight between k and k+1. Read only the per-bin histories,
// since the fit overwrites the predictions in order from DC to Nyquist.
fn neighbor_link(bins: &[Bin], k: usize, hop_ms: f64) -> f64 {
    let Some(next) = bins.get(k + 1) else {
        return 0.0;
    };
    let current = &bins[k];
    let a = current.evidence.power + FLOOR;
    let b = next.evidence.power + FLOOR;
    let lo = a.min(b);
    let similarity = release((lo / a.max(b)).powi(2));

    // Extend the fit through diffuse sound and groups of partials.
    // Look one Hann main-lobe width beyond each side for other tones.
    // Counting the same peak again at DC would smear isolated bass notes.
    let left = k.checked_sub(4).map_or(0.0, |j| bins[j].continuity);
    let right = bins.get(k + 5).map_or(0.0, |b| b.continuity);
    let tonal = (left + right).min(1.0);
    let diffuse = 1.0 - current.continuity.max(next.continuity);
    let agreement = 1.0 - (current.continuity - next.continuity).abs();
    let support = release((agreement * diffuse.max(tonal)).powi(4));

    // Approximate an auditory filter width as 24.7 + 0.108 f Hz.
    // Each FFT bin spans 250 / hop_ms Hz at quarter-window hops.
    let erb = 24.7 * hop_ms / 250.0 + 0.108 * k as f64;
    (6.0 + erb) * lo * (similarity + 16.0 * support)
}

// Penalize sharp changes of mask between adjacent bins. For local
// predictions p, powers w and neighbor links c, find the q minimizing
// sum w[k] (q[k] - p[k])² + sum c[k] (q[k] - q[k+1])².
// This strictly convex fit preserves the power-weighted sum of p. The
// links are nonnegative so every solution stays in the range of p.
fn group_predictions(bins: &mut [Bin], hop_ms: f64) {
    let mut carry = 0.0;
    let mut weighted = 0.0;
    for k in 0..bins.len() {
        let energy = bins[k].evidence.power + FLOOR;
        let link = neighbor_link(bins, k, hop_ms);

        // Eliminate this row of the tridiagonal system. Carry only
        // positive terms, avoiding cancellation at low signal levels.
        let bin = &mut bins[k];
        let diagonal = energy + carry;
        let inverse = 1.0 / (diagonal + link);
        bin.blend = link * inverse;
        bin.predictable = (energy * bin.predictable + weighted) * inverse;
        carry = diagonal * bin.blend;
        weighted = link * bin.predictable;
    }
    // Back-substitute from Nyquist to DC, bounding roundoff at unity.
    let mut higher = 0.0;
    for bin in bins.iter_mut().rev() {
        bin.predictable = (bin.predictable + bin.blend * higher).min(1.0);
        higher = bin.predictable;
    }
}

pub(super) fn apply(
    bins: &mut [Bin],
    edges: &mut EdgePairs,
    spectrum: &mut [Complex64],
    detector: Detector,
    hop_ms: f64,
    memory_ms: f64,
    gains: [f64; 3],
) {
    let time = Smoothing::new(hop_ms, memory_ms, detector);
    let size = spectrum.len();
    for (k, bin) in bins.iter_mut().enumerate() {
        // Pack stereo as left + i*right for one FFT. These two coefficients
        // are L+iR and L-iR, preserving stereo inner products up to scale.
        let mirror = (size - k) & (size - 1);
        let x = [spectrum[k], spectrum[mirror].conj()];
        let distance = k.min(size / 2 - k);
        let paired = if detector == Detector::Phase && distance < 2 {
            let pair = if k < 2 {
                &mut edges.low[distance]
            } else {
                &mut edges.high[distance]
            };
            pair.observe(x, bin.last, distance, time.envelope)
        } else {
            None
        };
        bin.observe(x, detector, &time, paired);
    }

    for k in 0..bins.len() {
        let adjacent = bins[k].evidence.smooth(
            bins[k.saturating_sub(1)].evidence,
            bins[(k + 1).min(bins.len() - 1)].evidence,
        );
        bins[k].classify(adjacent, &time);
    }
    if detector == Detector::Phase && gains[0] != gains[2] {
        group_predictions(bins, hop_ms);
    }
    for (k, bin) in bins.iter().enumerate() {
        let delta = bin.gain(gains) - 1.0;
        spectrum[k] *= delta;
        // A real, symmetric gain preserves stereo phase and channel ratios.
        if k > 0 && k < size / 2 {
            spectrum[size - k] *= delta;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Bin, Complex64, Detector, Smoothing, group_predictions};

    #[test]
    fn grouping_preserves_the_weighted_mean_and_isolates_a_loud_partial() {
        let mut bins = [Bin::default(); 16];
        for bin in &mut bins {
            bin.evidence.power = 1.0;
        }
        bins[3].predictable = 0.2;
        bins[8].predictable = 1.0;
        bins[8].evidence.power = 100.0;
        for bin in &mut bins {
            bin.continuity = bin.predictable;
        }
        group_predictions(&mut bins, 5.0);
        assert!(bins[2].predictable > 0.0 && bins[4].predictable > 0.0);
        assert!(bins[3].predictable < 0.2);
        assert!(bins[8].predictable > 0.999);
        let sum = bins
            .iter()
            .map(|b| b.evidence.power * b.predictable)
            .sum::<f64>();
        assert!((sum - 100.2).abs() < 1e-12);
    }

    #[test]
    fn a_low_partial_needs_a_distinct_neighbor_for_wider_grouping() {
        let mut bins = [Bin::default(); 12];
        for bin in &mut bins {
            bin.evidence.power = 1.0;
        }
        // The pair is too close to DC for a separate peak on its left.
        bins[1].continuity = 0.9;
        bins[2].continuity = 0.8;
        let isolated = super::neighbor_link(&bins, 1, 5.0);
        bins[0].continuity = 0.9;
        assert_eq!(super::neighbor_link(&bins, 1, 5.0), isolated);
        bins[6].continuity = 0.9;
        assert!(super::neighbor_link(&bins, 1, 5.0) > 4.0 * isolated);
    }

    #[test]
    fn an_onset_discount_only_removes_level_error() {
        // A unit phasor grows to three times its amplitude. Reversing
        // its phase adds 12 to the squared error, even at full onset.
        assert_eq!(super::phase_error(4., 9., 1., 0.), 0.);
        assert_eq!(super::phase_error(16., 9., 1., 0.), 12.);
        assert_eq!(super::phase_error(4., 9., 1., 2.25), 3.);
        assert_eq!(super::phase_error(4., 9., 1., 4.5), 4.);
    }

    #[test]
    fn edge_pairs_score_the_new_observation_with_the_previous_fit() {
        let mut pair = super::Pair::default();
        let mut last = [Complex64::ZERO; 2];
        let one = [Complex64::ONE, Complex64::ZERO];
        let minus = [-Complex64::ONE, Complex64::ZERO];
        // +1, +1, -1, -1 repeats for a coefficient of zero.
        for x in [one, one, minus, minus] {
            assert_eq!(pair.observe(x, last, 0, 0.25), None);
            last = x;
        }
        // A -1 instead of +1 has squared error 4 and Hann noise scale 7/3.
        let noise = pair.observe(minus, last, 0, 0.25).unwrap();
        assert!((noise - 12.0 / 7.0).abs() < 1e-12);
    }

    #[test]
    fn a_reversed_phase_increment_is_an_error_in_both_models() {
        for model in [Detector::Phase, Detector::Kalman] {
            let time = Smoothing::new(5., 85., model);
            let mut bin = Bin::default();
            for x in [Complex64::ONE, Complex64::I, Complex64::ONE] {
                bin.observe([x, Complex64::ZERO], model, &time, None);
            }
            // A 90° advance predicted -1, the new observation was +1.
            // Using this frame's increment would suppress this error entirely.
            assert!(bin.evidence.noise > bin.evidence.power);
        }
    }

    #[test]
    fn stationary_bins_can_decay_to_zero_while_input_is_nonzero() {
        for model in [Detector::Phase, Detector::Kalman] {
            let time = Smoothing::new(5., 85., model);
            let mut bin = Bin::default();
            for _ in 0..8192 {
                bin.observe([Complex64::ONE; 2], model, &time, None);
                bin.classify(bin.evidence, &time);
            }
            assert_eq!(bin.attack, 0.);
            assert_eq!(bin.evidence.noise, 0.);
            assert!(bin.variance.is_finite() && bin.variance > 0.);
        }
    }
}
