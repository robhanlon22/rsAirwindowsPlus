//! Pitch memory and audio storage are independent. Holding an imprint
//! fixes the tuning and excitation weights, never the feedback gain.
use std::f64::consts::TAU;

use airwindows_dsp::{noise::flush_tiny, ramp::Smoother};
use rustfft::num_complex::Complex64;

use super::{
    Frame, VOICES,
    spectrum::{Peak, Peaks},
};

#[derive(Default)]
pub(super) struct Bank {
    voices: [Voice; VOICES],
    peak: Frame,
    release: f64,
}

#[derive(Default)]
struct Voice {
    pitch: Peak,
    freshness: f64,
    current: Mode,
    retiring: Mode,
    excitation: Smoother,
    fade: Smoother,
}

#[derive(Default)]
struct Mode {
    rotation: Complex64,
    state: [Complex64; 2],
}

impl Mode {
    fn tick(&mut self, input: Frame, gain: f64, radius: f64) -> Frame {
        let rotation = self.rotation * radius;
        std::array::from_fn(|i| {
            let z = self.state[i] * rotation;
            self.state[i] = Complex64::new(flush_tiny(z.re), flush_tiny(z.im + input[i] * gain));
            self.state[i].re
        })
    }
}

impl Voice {
    fn tune(&mut self, peak: Peak, rate: f64, hop: usize) {
        if self.matches(peak) {
            // Ignore the taper of a note that is falling out of the window.
            if peak.power < self.pitch.power * 0.1 {
                return;
            }
            self.pitch.hz += (peak.hz - self.pitch.hz) * 0.6;
            self.pitch.power = peak.power.max(self.pitch.power * 0.85);
        } else {
            // Never transpose a ringing state. Fade it to zero before
            // this slot can be stolen again on the next analysis hop.
            self.retiring = std::mem::take(&mut self.current);
            self.excitation.set(0., 0);
            self.fade.set(1., 0);
            self.fade.set(0., hop);
            self.pitch = peak;
        }
        self.freshness = 1.;
        self.current.rotation = Complex64::from_polar(1., TAU * self.pitch.hz / rate);
    }

    fn matches(&self, peak: Peak) -> bool {
        self.freshness > 0. && (self.pitch.hz - peak.hz).abs() < (peak.hz * 0.008).max(7.)
    }

    fn rank(&self) -> f64 {
        self.pitch.power * self.freshness * self.freshness
    }
}

impl Bank {
    pub(super) fn start(&mut self, rate: f64) {
        *self = Self {
            release: (-1. / (rate * 0.065)).exp(),
            ..Self::default()
        };
    }

    pub(super) fn imprinted(&self) -> bool {
        self.voices.iter().any(|v| v.freshness > 0.)
    }

    pub(super) fn clear_audio(&mut self) {
        self.peak = [0.; 2];
        for voice in &mut self.voices {
            voice.current.state = [Complex64::default(); 2];
            voice.retiring = Mode::default();
            voice.fade.set(0., 0);
        }
    }

    pub(super) fn learn(&mut self, peaks: Peaks, rate: f64, hop: usize, memory: f64) {
        for voice in &mut self.voices {
            voice.freshness = (voice.freshness - hop as f64 / (memory * rate)).max(0.);
        }
        for peak in peaks.into_iter().filter(|p| p.power > 0.) {
            if let Some(voice) = self.voices.iter_mut().find(|v| v.matches(peak)) {
                voice.tune(peak, rate, hop);
            } else if let Some(voice) = self
                .voices
                .iter_mut()
                .min_by(|a, b| a.rank().total_cmp(&b.rank()))
                && peak.power > 1.5 * voice.rank()
            {
                voice.tune(peak, rate, hop);
            }
        }

        let power: f64 = self.voices.iter().map(Voice::rank).sum();
        for voice in &mut self.voices {
            let gain = voice.freshness * (voice.rank() / power.max(1e-15)).sqrt();
            voice.excitation.set(gain, hop);
        }
    }

    pub(super) fn tick(&mut self, input: Frame, radius: f64) -> Frame {
        // A normalized continuous drive keeps sustained notes singing.
        // The rising edge of each new note acts like a hammer, exciting
        // even the pitches missing from its own spectrum.
        let drive = std::array::from_fn(|i| {
            let level = input[i].abs();
            let rise = (level - self.peak[i]).max(0.);
            self.peak[i] = flush_tiny(level.max(self.peak[i] * self.release));
            2.8 * (1. - radius) * input[i] + 0.5 * rise
        });
        let mut result = [0.; 2];
        for voice in &mut self.voices {
            let current = voice
                .current
                .tick(drive, voice.excitation.advance(), radius);
            let fade = voice.fade.advance();
            let retiring = if fade > 0. {
                voice.retiring.tick([0.; 2], 0., radius)
            } else {
                [0.; 2]
            };
            for i in 0..2 {
                result[i] += current[i] + fade * retiring[i];
            }
        }
        result
    }
}
