//! A stereo room whose resonators remember pitches from the input.
#![forbid(unsafe_code)]

#[path = "../../../native/return_level.rs"]
mod return_level;
use return_level::limit_return;

mod modes;
mod room;
mod spectrum;

use airwindows_dsp::{
    Kernel, Menu, Metadata, Parameter, Precision, clip::soft_limit, noise::flush_tiny,
    ramp::Smoother,
};

type Frame = [f64; 2];
const VOICES: usize = 8;
const LOG_60_DB: f64 = -3. * std::f64::consts::LN_10;
const HOLD: Menu = Menu::indexed(&["Off", "On"]);
const PARAMS: &[Parameter; 5] = &[
    Parameter::new("Memory", 0.5).curve(memory).unit("s"),
    Parameter::new("Decay", 0.6).curve(decay).unit("s"),
    Parameter::percent("Resonance", 0.68),
    Parameter::new("Hold", 0.).menu(HOLD),
    Parameter::percent("Dry/Wet", 0.35),
];

fn memory(value: f64) -> f64 {
    0.25 * (6. * value).exp2()
}

fn decay(value: f64) -> f64 {
    0.2 * (5. * value).exp2()
}

// More than two 60 dB decays even at the longest setting. Only the
// tuning can outlast this point, including with Hold engaged.
fn tail(rate: f64) -> u32 {
    (14. * rate).ceil() as u32
}

airwindows_dsp::plugin!(
    stereo,
    State,
    Metadata::stereo("Afterimage", PARAMS).with_tail(tail)
);

#[derive(Default)]
struct State {
    spectrum: spectrum::Spectrum,
    modes: modes::Bank,
    room: room::Room,
    rate: f64,
    radius: Smoother,
    resonance: Smoother,
    wet: Smoother,
    remaining: u32,
    capture: usize,
}

impl Kernel<5> for State {
    fn reset(&mut self) {
        self.rate = 0.;
    }

    fn render(
        &mut self,
        _: Precision,
        rate: f64,
        &[remember, length, resonance, hold, wet]: &[f32; 5],
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let ramp = if self.rate != rate {
            self.spectrum.start(rate);
            self.modes.start(rate);
            self.room.start(rate);
            self.rate = rate;
            self.remaining = 0;
            self.capture = 0;
            0
        } else {
            (rate * 0.005).round() as usize
        };
        let decay_samples = decay(f64::from(length)) * rate;
        self.room.decay(decay_samples, ramp);
        self.radius.set((LOG_60_DB / decay_samples).exp(), ramp);
        self.resonance.set(f64::from(resonance), ramp);
        self.wet.set(f64::from(wet), ramp);
        let memory = memory(f64::from(remember));
        let hold = HOLD.index(hold) == 1;
        if !hold {
            self.capture = 0;
        }
        let hop = self.spectrum.interval();
        let limit = tail(rate);
        for (l, r) in left.iter_mut().zip(right) {
            let dry = [*l, *r];
            let input = dry.map(|x| soft_limit(flush_tiny(x), 4.));
            if let Some(peaks) = self.spectrum.push(input) {
                // A preset loaded with Hold on waits through leading silence,
                // then captures one window starting at the first stable pitch.
                if hold && !self.modes.imprinted() {
                    self.capture = spectrum::HOPS;
                }
                if !hold || self.capture > 0 {
                    self.modes.learn(peaks, rate, hop, memory);
                    self.capture = self.capture.saturating_sub(1);
                }
            }
            if input != [0.; 2] {
                self.remaining = limit;
            } else if self.remaining > 0 {
                self.remaining -= 1;
                if self.remaining == 0 {
                    self.modes.clear_audio();
                    self.room.clear();
                }
            }
            let modes = self.modes.tick(input, self.radius.advance());
            let room = self.room.tick(input);
            let blend = self.resonance.advance();
            let wet = self.wet.advance();
            if wet > 0. {
                [*l, *r] = std::array::from_fn(|i| {
                    let reverb = (1. - blend) * room[i] + blend * modes[i];
                    (1. - wet) * dry[i] + wet * limit_return(reverb)
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
