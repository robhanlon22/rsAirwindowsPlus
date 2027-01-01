//! Fold the audio in time with beating partials.
#![forbid(unsafe_code)]

use std::f64::consts::TAU;

use airwindows_dsp::{Kernel, Metadata, Parameter, Precision, noise::flush_tiny, ramp::Smoother};

const BANDS: usize = 22;
const PARAMS: &[Parameter; 4] = &[
    Parameter::new("Drive", 0.6).linear(0., 36.).unit("dB"),
    Parameter::percent("Depth", 0.8),
    Parameter::new("Speed", 2. / 3.).curve(speed).unit("Hz"),
    Parameter::percent("Dry/Wet", 1.),
];

fn speed(value: f64) -> f64 {
    0.5 * (6. * value).exp2()
}

airwindows_dsp::plugin!(
    stereo,
    State,
    Metadata::stereo("Beating", PARAMS).with_tail(|_| 0)
);

#[derive(Default)]
struct Band {
    cosine: f64,
    sine: f64,
    gain: f64,
    // Two complex one-poles per channel, tuned to the same positive frequency.
    filters: [[[f64; 2]; 2]; 2],
    fast: f64,
    slow: f64,
    rising: f64,
    falling: f64,
}

impl Band {
    fn new(rate: f64, index: usize) -> Self {
        // Three overlapping windows per octave from 20 Hz to 2.56 kHz.
        let angle = TAU * 20. * (index as f64 / 3.).exp2() / rate;
        let radius = (-0.2 * angle).exp();
        Self {
            cosine: radius * angle.cos(),
            sine: radius * angle.sin(),
            gain: 1. - radius,
            ..Self::default()
        }
    }

    fn power(&mut self, input: [f64; 2]) -> f64 {
        let mut sum = 0.;
        for (filters, sample) in self.filters.iter_mut().zip(input) {
            let mut next = [sample, 0.];
            for state in filters {
                let [x, y] = *state;
                next = [
                    self.cosine * x - self.sine * y + self.gain * next[0],
                    self.sine * x + self.cosine * y + self.gain * next[1],
                ];
                next = next.map(flush_tiny);
                *state = next;
            }
            sum += next[0] * next[0] + next[1] * next[1];
        }
        sum
    }

    fn beat(&mut self, input: [f64; 2], step: f64) -> (f64, f64) {
        let power = self.power(input);
        self.fast = flush_tiny(self.fast + step * (power - self.fast));
        self.slow = flush_tiny(self.slow + step * (self.fast - self.slow));
        // The difference of consecutive lowpasses peaks at Speed. Require
        // motion in both directions before a fresh rise can open the fold.
        let swing = self.fast - self.slow;
        let rise = swing.max(0.);
        let decay = 0.3 * step;
        self.rising = flush_tiny(self.rising + decay * (rise - self.rising));
        self.falling = flush_tiny(self.falling + decay * ((-swing).max(0.) - self.falling));
        let activity = self.rising.min(self.falling);
        let crest = rise.min(4. * activity);
        (1.5 * crest, self.slow)
    }
}

#[derive(Default)]
struct State {
    bands: [Band; BANDS],
    rate: f64,
    drive: Smoother,
    depth: Smoother,
    step: Smoother,
    wet: Smoother,
}

impl State {
    fn movement(&mut self, input: [f64; 2]) -> (f64, f64) {
        let step = self.step.advance();
        let mut movement = 0.;
        let mut power = 0.;
        for band in &mut self.bands {
            let (beat, level) = band.beat(input, step);
            movement += beat;
            power += level;
        }
        // Steady carriers leave a small negative-frequency image. Ignore it.
        // The knee keeps progressively stronger beats distinct on chords.
        let pulse = (movement / (power + 1e-10) - 0.037).max(0.);
        let beat = (pulse * 5. / (1. + 3. * pulse)).min(1.);
        // Reference the phase excursion to local level. The floor lets
        // quiet tails die away without driving the fold into overdrive.
        (beat, 0.28 / (0.04 + power.sqrt()))
    }

    fn tick(&mut self, dry: [f64; 2]) -> [f64; 2] {
        let input = dry.map(|sample| sample.clamp(-16., 16.));
        let (beat, reference) = self.movement(input);
        let drive = self.drive.advance();
        let intensity = self.depth.advance() * beat;
        let mix = self.wet.advance() * intensity;
        if mix == 0. || drive == 0. {
            return dry;
        }
        // Bend the transfer more deeply as the partials reinforce each
        // other. Limit the phase excursion to two turns on hot inputs.
        let gain = intensity * reference * drive;
        std::array::from_fn(|ch| {
            let x = input[ch] * gain;
            let phase = x / (1. + (x / (2. * TAU)).powi(2)).sqrt();
            // This odd transfer never increases the input sample magnitude.
            dry[ch] * (1. + mix * (phase.cos() - 1.))
        })
    }
}

impl Kernel<4> for State {
    fn reset(&mut self) {
        self.rate = 0.;
    }

    fn render(
        &mut self,
        _: Precision,
        rate: f64,
        &[drive, depth, tuning, wet]: &[f32; 4],
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let ramp = if self.rate != rate {
            self.bands = std::array::from_fn(|index| Band::new(rate, index));
            self.rate = rate;
            0
        } else {
            (rate * 0.003).round() as usize
        };
        self.drive
            .set(10_f64.powf(1.8 * f64::from(drive)) - 1., ramp);
        self.depth.set(f64::from(depth), ramp);
        self.step
            .set(1. - (-TAU * speed(f64::from(tuning)) / rate).exp(), ramp);
        self.wet.set(f64::from(wet), ramp);
        for (l, r) in left.iter_mut().zip(right) {
            [*l, *r] = self.tick([*l, *r]);
        }
    }
}

#[cfg(test)]
mod tests;
