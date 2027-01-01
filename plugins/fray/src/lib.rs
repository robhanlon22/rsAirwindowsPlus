//! Spread even nonlinear products without changing the mono sum.
#![forbid(unsafe_code)]

use airwindows_dsp::{Kernel, Metadata, Parameter, Precision, ramp::Smoother};
use std::f64::consts::{LOG10_2, PI};

const PARAMS: &[Parameter; 5] = &[
    Parameter::new("Drive", 0.5)
        .linear(0., 100. * LOG10_2)
        .unit("dB"),
    Parameter::percent("Brightness", 0.65),
    Parameter::percent("Spread", 0.75),
    Parameter::new("Decay", 0.4).curve(decay).unit("ms"),
    Parameter::percent("Width", 0.5),
];

fn decay(x: f64) -> f64 {
    8. * (5. * x).exp2()
}

// Three times the longest 60 dB decay, plus the short diffuser.
fn tail(rate: f64) -> u32 {
    (0.8 * rate).ceil() as u32
}

airwindows_dsp::plugin!(
    stereo,
    State,
    Metadata::stereo("Fray", PARAMS).with_tail(tail)
);

#[derive(Default)]
struct Filter(f64);

impl Filter {
    fn low(&mut self, x: f64, k: f64) -> f64 {
        let step = (x - self.0) * k;
        let low = self.0 + step;
        self.0 = low + step;
        if self.0.abs() < 1e-24 {
            self.0 = 0.;
        }
        low
    }

    fn high(&mut self, x: f64, k: f64) -> f64 {
        x - self.low(x, k)
    }
}

fn coefficient(rate: f64, hz: f64) -> f64 {
    let g = (PI * (hz / rate).min(0.45)).tan();
    g / (1. + g)
}

// Average two even curves over a sample interval. The first saturates,
// the second folds back towards zero. Both have zero gain at the origin
// and a sine produces no fundamental in either residual. With
// p(x) = x / sqrt(1 + x²), their primitives are x - p(x) and p(x)³.
fn harmonics(x: f64, prev: f64) -> [f64; 2] {
    let bend = |v: f64| v / (1. + v * v).sqrt();
    if (x - prev).abs() < 1e-6 {
        let z = 0.5 * (x + prev);
        let den = (1. + z * z).recip();
        let slope = den * den.sqrt();
        return [1. - slope, 3. * z * z * den * slope];
    }
    let (p, q) = (bend(x), bend(prev));
    let slope = (p - q) / (x - prev);
    [1. - slope, slope * (p * p + p * q + q * q)]
}

struct Delay {
    data: Box<[f64]>,
    length: usize,
    pos: usize,
}

impl Default for Delay {
    fn default() -> Self {
        // The longest loop is under 8 ms at 192 kHz.
        Self {
            data: vec![0.; 1536].into_boxed_slice(),
            length: 1,
            pos: 0,
        }
    }
}

impl Delay {
    fn clear(&mut self) {
        self.data[..self.length].fill(0.);
        self.pos = 0;
    }

    fn resize(&mut self, rate: f64, ms: f64) {
        self.length = (ms * rate * 0.001).round() as usize;
        self.clear();
    }

    fn read(&self) -> f64 {
        self.data[self.pos]
    }
    fn push(&mut self, x: f64) {
        self.data[self.pos] = if x.abs() < 1e-24 { 0. } else { x };
        self.pos += 1;
        if self.pos == self.length {
            self.pos = 0;
        }
    }
}

#[derive(Default)]
struct Voice {
    input: Filter,
    previous: f64,
    cut: [Filter; 2],
    air: Filter,
    diffuser: Delay,
    repeat: Delay,
    feedback: Smoother,
}

#[derive(Clone, Copy)]
struct Color {
    drive: f64,
    bass: f64,
    cut: f64,
    air: f64,
    spread: f64,
}

impl Voice {
    fn clear(&mut self) {
        self.input = Filter::default();
        self.previous = 0.;
        self.cut = [Filter::default(), Filter::default()];
        self.air = Filter::default();
        self.diffuser.clear();
        self.repeat.clear();
    }

    fn tick(&mut self, x: f64, c: Color, fold: f64, phase: f64) -> f64 {
        let z = self.input.high(x.clamp(-16., 16.), c.bass) * c.drive;
        let [a, b] = harmonics(z, self.previous);
        self.previous = z;
        let mut y = a + fold * (b - a);
        for hp in &mut self.cut {
            y = hp.high(y, c.cut);
        }
        let dry = self.air.low(y, c.air);

        // A short all-pass scatters the attack before the longer loop.
        // Compensate the loop's injection for the number of repeats.
        let early = self.diffuser.read() - phase * dry;
        self.diffuser.push(dry + phase * early);
        let g = self.feedback.advance();
        let late = self.repeat.read();
        self.repeat.push(early * (1. - g * g).sqrt() + g * late);
        let diffuse = 0.6 * early + 0.8 * late;
        dry + c.spread * (diffuse - dry)
    }
}

#[derive(Default)]
struct State {
    rate: f64,
    voices: [Voice; 2],
    drive: Smoother,
    width: Smoother,
    air: Smoother,
    spread: Smoother,
    quiet: u32,
}

impl Kernel<5> for State {
    fn reset(&mut self) {
        self.rate = 0.;
    }

    fn render(
        &mut self,
        _: Precision,
        rate: f64,
        &[drive, bright, spread, time, width]: &[f32; 5],
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let ramp = if self.rate != rate {
            self.rate = rate;
            for (v, (a, b)) in self.voices.iter_mut().zip([(1.13, 5.41), (1.79, 7.73)]) {
                v.diffuser.resize(rate, a);
                v.repeat.resize(rate, b);
                v.clear();
            }
            self.quiet = 0;
            0
        } else {
            (0.004 * rate).round() as usize
        };
        self.width.set(width.into(), ramp);
        self.spread.set(spread.into(), ramp);
        self.drive.set((5. * f64::from(drive)).exp2(), ramp);
        let seconds = 0.001 * decay(time.into());
        for v in &mut self.voices {
            let roundtrip = v.repeat.length as f64 / rate;
            v.feedback.set(0.001_f64.powf(roundtrip / seconds), ramp);
        }
        let bass = coefficient(rate, 230.);
        let cut = coefficient(rate, 940.);
        let bright = 1400. * ((0.45 * rate).min(18000.) / 1400.).powf(bright.into());
        self.air.set(coefficient(rate, bright), ramp);
        let limit = tail(rate);
        for (l, r) in left.iter_mut().zip(right) {
            let c = Color {
                drive: self.drive.advance(),
                bass,
                cut,
                air: self.air.advance(),
                spread: self.spread.advance(),
            };
            let width = self.width.advance();
            let a = self.voices[0].tick(*l, c, 0.18, 0.42);
            let b = self.voices[1].tick(*r, c, 0.84, -0.53);
            if *l == 0. && *r == 0. {
                if self.quiet == limit {
                    continue;
                }
                self.quiet += 1;
                if self.quiet == limit {
                    for voice in &mut self.voices {
                        voice.clear();
                    }
                    continue;
                }
            } else {
                self.quiet = 0;
            }
            let side = width * (a - b) / c.drive.sqrt();
            *l += side;
            *r -= side;
        }
    }
}
