//! Streaming stereo texture controls. Both detectors analyze the same spectra.
//! Their scores change the gains applied to the original complex coefficients.
//!
//! Allocate one [Texture] per signal path outside the audio callback. The first
//! input frame emerges after [latency_frames] at neutral gains. To finish an
//! offline render, feed zeros for two windows and remove the initial delay.
//! Nonuniform gains can spread a transient within its analysis windows.
//!
//! ```
//! use airwindows_texture::{Detector, Texture, latency_frames};
//!
//! let mut texture = Texture::new(48_000.0, Detector::Phase);
//! let gains = [1.0; 3];
//! let _ = texture.process([0.5, -0.5], 85.0, gains);
//! for _ in 1..latency_frames(48_000.0) {
//!     let _ = texture.process([0.0; 2], 85.0, gains);
//! }
//! assert_eq!(texture.process([0.0; 2], 85.0, gains), [0.5, -0.5]);
//! ```
#![forbid(unsafe_code)]

mod detector;

use std::{
    fmt,
    sync::{Arc, OnceLock},
};

use detector::{Bin, EdgePairs};
use rustfft::{Fft, FftPlanner, num_complex::Complex64};

/// How to predict a bin from its previous observations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Detector {
    /// Rotate the previous observation by the estimated phase advance.
    Phase,
    /// Rotate a recursively estimated complex state and propagate its uncertainty.
    Kalman,
}

const SIZES: [usize; 3] = [1024, 2048, 4096];
const CAPACITY: usize = SIZES[2];

fn plan_index(rate: f64) -> usize {
    usize::from(rate >= 72_000.0) + usize::from(rate >= 144_000.0)
}

/// Processing delay in samples, one window at the selected sample rate in Hz.
///
/// Standard rates in each octave use the same physical analysis time.
#[must_use]
pub fn latency_frames(rate: f64) -> u32 {
    SIZES[plan_index(supported_rate(rate))] as u32
}

struct Plan {
    forward: Arc<dyn Fft<f64>>,
    inverse: Arc<dyn Fft<f64>>,
    hann: Box<[f64]>,
}

impl Plan {
    fn all() -> &'static [Self; 3] {
        static PLANS: OnceLock<[Plan; 3]> = OnceLock::new();
        PLANS.get_or_init(|| {
            let mut planner = FftPlanner::new();
            SIZES.map(|size| Self {
                forward: planner.plan_fft_forward(size),
                inverse: planner.plan_fft_inverse(size),
                hann: (0..size)
                    .map(|n| 0.5 - 0.5 * (std::f64::consts::TAU * n as f64 / size as f64).cos())
                    .collect(),
            })
        })
    }

    fn scratch_len(&self) -> usize {
        self.forward
            .get_inplace_scratch_len()
            .max(self.inverse.get_inplace_scratch_len())
    }
}

/// Stereo short-time Fourier analysis with a shared gain for each frequency.
///
/// All history, scratch space and FFT plans are prepared in [Self::new].
/// Processing, rate changes and reset use only previously allocated storage.
pub struct Texture {
    detector: Detector,
    rate: f64,
    plans: &'static [Plan; 3],
    plan: &'static Plan,
    input: Box<[Complex64]>,
    output: Box<[Complex64]>,
    spectrum: Box<[Complex64]>,
    scratch: Box<[Complex64]>,
    bins: Box<[Bin]>,
    edges: EdgePairs,
    cursor: usize,
    control_sum: [f64; 4],
}

impl fmt::Debug for Texture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Texture")
            .field("detector", &self.detector)
            .field("rate", &self.rate)
            .field("window", &self.plan.hann.len())
            .finish_non_exhaustive()
    }
}

fn supported_rate(rate: f64) -> f64 {
    if rate.is_finite() {
        rate.clamp(44_100.0, 192_000.0)
    } else {
        48_000.0
    }
}

fn audio(x: f64) -> f64 {
    if (1e-40..=f64::from(f32::MAX)).contains(&x.abs()) {
        x
    } else {
        0.0
    }
}

impl Texture {
    /// Prepare the detector at a sample rate in Hz, clamped to 44.1–192 kHz.
    #[must_use]
    pub fn new(rate: f64, detector: Detector) -> Self {
        let rate = supported_rate(rate);
        let plans = Plan::all();
        let scratch_len = plans.iter().map(Plan::scratch_len).max().unwrap_or(0);
        let buffer = |len| vec![Complex64::ZERO; len].into_boxed_slice();
        Self {
            detector,
            rate,
            plans,
            plan: &plans[plan_index(rate)],
            input: buffer(CAPACITY),
            output: buffer(CAPACITY),
            spectrum: buffer(CAPACITY),
            scratch: buffer(scratch_len),
            bins: vec![Bin::default(); CAPACITY / 2 + 1].into_boxed_slice(),
            edges: EdgePairs::default(),
            cursor: 0,
            control_sum: [0.0; 4],
        }
    }

    /// Clear the active histories in place. Scratch space is overwritten on use.
    pub fn reset(&mut self) {
        let size = self.plan.hann.len();
        self.cursor = 0;
        self.control_sum = [0.0; 4];
        self.input[..size].fill(Complex64::ZERO);
        self.output[..size].fill(Complex64::ZERO);
        self.bins[..=size / 2].fill(Bin::default());
        self.edges = EdgePairs::default();
    }

    /// Reset on a change of sample rate. Repeated calls at the same rate are free of side effects.
    pub fn set_rate(&mut self, rate: f64) {
        let rate = supported_rate(rate);
        if rate != self.rate {
            self.rate = rate;
            self.plan = &self.plans[plan_index(rate)];
            self.reset();
        }
    }

    /// Process one stereo frame, in channel order left, right.
    ///
    /// Memory sets the power averaging time in milliseconds (15–500). Gains
    /// are linear multipliers for Body, Attack and Texture, each in 0–2.
    /// Controls are averaged over each hop, smoothing edits across overlapping
    /// frames without depending on the host block size. Nonfinite samples and
    /// values outside the audio range of a float are replaced with silence.
    pub fn process(&mut self, input: [f64; 2], memory_ms: f64, gains: [f64; 3]) -> [f64; 2] {
        let [left, right] = input.map(audio);
        let dry = std::mem::replace(&mut self.input[self.cursor], Complex64::new(left, right));
        let mixed = dry + std::mem::take(&mut self.output[self.cursor]);
        let [body, attack, texture] = gains;
        for (sum, value) in self
            .control_sum
            .iter_mut()
            .zip([memory_ms, body, attack, texture])
        {
            *sum += value;
        }
        let size = self.plan.hann.len();
        self.cursor = (self.cursor + 1) & (size - 1);
        if self.cursor.is_multiple_of(size / 4) {
            self.transform();
        }
        [mixed.re, mixed.im]
    }

    fn transform(&mut self) {
        let hann = &self.plan.hann;
        let size = hann.len();
        let hop = size / 4;
        let spectrum = &mut self.spectrum[..size];
        let (before, after) = self.input[..size].split_at(self.cursor);
        for ((bin, sample), window) in spectrum
            .iter_mut()
            .zip(after.iter().chain(before))
            .zip(hann)
        {
            *bin = sample * window;
        }
        self.plan
            .forward
            .process_with_scratch(spectrum, &mut self.scratch);

        let [ms, body, attack, texture] =
            std::mem::take(&mut self.control_sum).map(|s| s / hop as f64);
        let ms = if ms.is_finite() {
            ms.clamp(15.0, 500.0)
        } else {
            85.0
        };
        let gains = [body, attack, texture].map(|g| {
            if g.is_finite() {
                g.clamp(0.0, 2.0)
            } else {
                1.0
            }
        });
        detector::apply(
            &mut self.bins[..=size / 2],
            &mut self.edges,
            spectrum,
            self.detector,
            hop as f64 * 1000.0 / self.rate,
            ms,
            gains,
        );

        // Synthesize the change from unity. At 0 dB the delayed signal is
        // exact. Continue analysis there so leaving unity has no cold start.
        if gains == [1.0; 3] {
            return;
        }
        self.plan
            .inverse
            .process_with_scratch(spectrum, &mut self.scratch);
        // The sum of four squared periodic Hann windows is 3/2. RustFFT
        // leaves an extra factor of the transform length after the round trip.
        let scale = 2.0 / (3.0 * size as f64);
        let (before, after) = self.output[..size].split_at_mut(self.cursor);
        for ((out, sample), window) in after.iter_mut().chain(before).zip(spectrum).zip(hann) {
            *out += *sample * (window * scale);
        }
    }
}
