//! Return only the nonlinearity the two inputs produce together.
#![forbid(unsafe_code)]

#[path = "../../../native/return_level.rs"]
mod return_level;
use return_level::limit_return;

#[path = "../../../native/sliding.rs"]
mod sliding;

use airwindows_dsp::{Kernel, Menu, Metadata, Parameter, Precision, ramp::Smoother};
use sliding::{Frame, Grid, Spectrum};
use std::f64::consts::{LOG10_2, PI};

const INPUTS: Menu = Menu::indexed(&["Bands", "Left/Right"]);
const PARAMS: &[Parameter; 5] = &[
    Parameter::new("Inputs", 0.).menu(INPUTS),
    Parameter::new("Split", 0.5).curve(split).unit("Hz"),
    Parameter::new("Drive", 0.5)
        .linear(0., 120. * LOG10_2)
        .unit("dB"),
    Parameter::percent("Spectrum", 0.),
    Parameter::percent("Dry/Wet", 0.35),
];

fn split(x: f64) -> f64 {
    60. * (6. * x).exp2()
}

// At the lowest split frequency a 60 Hz pole takes under 180 ms to
// reach the state floor, even after an overload. Include the DFT history.
fn tail(rate: f64) -> u32 {
    (rate * 0.2).ceil() as u32
}

airwindows_dsp::plugin!(
    stereo,
    State,
    Metadata::stereo("Friction", PARAMS).with_tail(tail)
);

#[derive(Default)]
struct State {
    rate: f64,
    route: Smoother,
    cutoff: Smoother,
    drive: Smoother,
    spectral: Smoother,
    wet: Smoother,
    channels: [Channel; 2],
}

#[derive(Default)]
struct Channel {
    integrator: f64,
    bins: Spectrum,
    active: [usize; 2],
}

// f(x) = -x / sqrt(1+|x|²). Polarity reinforces in-phase inputs at
// low drive. The linear components of f(a+b) - f(a) - f(b) cancel.
fn interact([a, b]: Frame) -> f64 {
    let bend = |x: f64| x / (1. + x * x).sqrt();
    (bend(a) + bend(b)) - bend(a + b)
}

impl Channel {
    fn bands(&mut self, x: f64, cutoff: f64) -> Frame {
        // Trapezoidal one-pole. The two components sum to the input.
        let step = cutoff * (x - self.integrator);
        let low = self.integrator + step;
        self.integrator = low + step;
        if self.integrator.abs() < 1e-24 {
            self.integrator = 0.;
        }
        [low, x - low]
    }

    fn spectral(&mut self, pair: Frame, enabled: bool) -> f64 {
        let grid = self.bins.grid;
        for (age, x) in self.active.iter_mut().zip(pair) {
            *age = if x == 0. {
                age.saturating_sub(1)
            } else {
                grid.period()
            };
        }
        // Keep the transform hot while bypassed. Gate on the actual window
        // so accumulated roundoff cannot leak a solo source into the return.
        if !enabled || self.active.contains(&0) {
            self.bins.warm(pair);
            return 0.;
        }
        // Unitary scaling keeps broadband drive comparable as the number
        // of samples changes. Scale whole complex vectors to retain phase.
        let n = grid.points() as f64;
        let mut sum = 0.;
        self.bins.advance(pair, |bin, [c, s], weight| {
            let [ar, br] = bin.re;
            let [ai, bi] = bin.im;
            let a = (ar * c + ai * s) / (n + bin.power(0)).sqrt();
            let b = (br * c + bi * s) / (n + bin.power(1)).sqrt();
            let (re, im) = (ar + br, ai + bi);
            let both = (re * c + im * s) / (n + (re * re + im * im)).sqrt();
            sum += weight * ((a + b) - both);
        });
        sum / n.sqrt()
    }
}

impl Kernel<5> for State {
    fn reset(&mut self) {
        self.rate = 0.;
    }

    fn render(
        &mut self,
        _: Precision,
        rate: f64,
        &[route, frequency, drive, spectral, wet]: &[f32; 5],
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let ramp = if rate != self.rate {
            self.rate = rate;
            for ch in &mut self.channels {
                ch.integrator = 0.;
                ch.active = [0; 2];
                // Use at most 128 contiguous frames. At higher rates the
                // window shortens rather than folding ultrasonics into it.
                ch.bins.start(Grid::new(rate, (rate / 128.).max(375.)));
            }
            0
        } else {
            (0.003 * rate).round() as usize
        };
        self.route.set(INPUTS.index(route) as f64, ramp);
        let g = (PI * split(frequency.into()) / rate).tan();
        self.cutoff.set(g / (1. + g), ramp);
        self.drive.set((6. * f64::from(drive)).exp2(), ramp);
        self.spectral.set(spectral.into(), ramp);
        self.wet.set(wet.into(), ramp);

        for (l, r) in left.iter_mut().zip(right) {
            let dry = [*l, *r];
            let route = self.route.advance();
            let cutoff = self.cutoff.advance();
            let drive = self.drive.advance();
            let spectral = self.spectral.advance();
            let wet = self.wet.advance();
            let trim = drive.sqrt().recip();
            // Only the effect path needs headroom protection.
            let input = dry.map(|x| x.clamp(-4096., 4096.));
            for ((out, ch), x) in [l, r].into_iter().zip(&mut self.channels).zip(input) {
                let bands = ch.bands(x, cutoff);
                let pair =
                    std::array::from_fn(|j| drive * ((1. - route) * bands[j] + route * input[j]));
                let local = trim * interact(pair);
                let bins = limit_return(trim * ch.spectral(pair, spectral != 0. && wet != 0.));
                *out = (1. - wet) * *out + wet * ((1. - spectral) * local + spectral * bins);
            }
        }
    }
}
