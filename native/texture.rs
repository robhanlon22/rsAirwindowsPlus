//! Single native adapter shared by the two texture detectors.
use super::DETECTOR;
use airwindows_dsp::{Kernel, Metadata, Parameter, Precision, Preparation};
use airwindows_texture::{Texture, latency_frames};

fn memory(value: f64) -> f64 {
    15.0 * (500.0_f64 / 15.0).powf(value)
}

const PARAMS: &[Parameter; 4] = &[
    Parameter::new("Memory", 0.5).curve(memory).unit("ms"),
    Parameter::new("Body", 0.5).gain_db(2.0, 1.0),
    Parameter::new("Attack", 0.5).gain_db(2.0, 1.0),
    Parameter::new("Texture", 0.5).gain_db(2.0, 1.0),
];

pub(super) const fn metadata(name: &'static str) -> Metadata {
    Metadata::stereo(name, PARAMS)
        .with_rate_dependent_latency(latency_frames, 1024)
        // One window of compensation and up to another of overlap-add.
        .with_tail(|rate| 2 * latency_frames(rate))
}

pub(super) struct State(Texture);

impl Default for State {
    fn default() -> Self {
        Self(Texture::new(44100., DETECTOR))
    }
}

impl Kernel<4> for State {
    fn prepared(clock: Preparation) -> Self {
        Self(Texture::new(clock.rate().unwrap_or(44100.), DETECTOR))
    }

    fn reset(&mut self) {
        self.0.reset();
    }

    fn render(
        &mut self,
        _: Precision,
        rate: f64,
        &[time, body, attack, texture]: &[f32; 4],
        left: &mut [f64],
        right: &mut [f64],
    ) {
        self.0.set_rate(rate);
        let ms = memory(f64::from(time));
        let gains = [body, attack, texture].map(|value| f64::from(value) * 2.);
        for (l, r) in left.iter_mut().zip(right) {
            [*l, *r] = self.0.process([*l, *r], ms, gains);
        }
    }
}
