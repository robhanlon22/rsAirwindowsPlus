//! Stereo spectral distortion with a causal sliding DFT.
#![forbid(unsafe_code)]

mod restore;
#[path = "../../../native/sliding.rs"]
mod sliding;
mod spectrum;

use airwindows_dsp::{Kernel, Metadata, Parameter, Precision, ramp::Smoother};
use sliding::{Frame, Grid, LOW_HZ, Spectrum};
const PARAMS: &[Parameter; 6] = &[
    Parameter::new("Drive", 0.)
        .linear(0., 120. * std::f64::consts::LOG10_2)
        .unit("dB"),
    Parameter::new("Tune", 0.5).curve(tune).unit("Hz"),
    Parameter::percent("Ruin", 0.),
    Parameter::percent("Dry/Wet", 1.),
    Parameter::percent("Restore", 1.),
    Parameter::percent("Link", 0.36),
];

fn tune(value: f64) -> f64 {
    LOW_HZ * (4. * value).exp2()
}

// Allow the slowest crossover (110 Hz) to decay below the filter's
// 1e-30 state floor after the last sample leaves the longest DFT.
fn tail(rate: f64) -> u32 {
    Grid::tail(rate) + (0.2 * rate).ceil() as u32
}

airwindows_dsp::plugin!(
    stereo,
    State,
    Metadata::stereo("SpectralRuin", PARAMS).with_tail(tail)
);

#[derive(Default)]
struct State {
    current: Spectrum,
    next: Spectrum,
    transition: usize,
    rate: f64,
    drive: Smoother,
    ruin: Smoother,
    wet: Smoother,
    restore: Smoother,
    link: Smoother,
    bands: restore::Processor,
}

fn blend(a: Frame, b: Frame, mix: f64) -> Frame {
    if mix == 0. {
        a
    } else if mix == 1. {
        b
    } else {
        std::array::from_fn(|ch| (1. - mix) * a[ch] + mix * b[ch])
    }
}

impl State {
    fn tick(&mut self, dry: Frame, target: Grid, fade: usize) -> Frame {
        let drive = self.drive.advance();
        let ruin = self.ruin.advance();
        let wet = self.wet.advance();
        // Extreme host values can swamp a sliding sum for another turn.
        // Keep >72 dB of headroom on the wet input, preserving stereo ratios.
        let peak = dry[0].abs().max(dry[1].abs());
        let gain = if peak > 4096. {
            drive * (4096. / peak)
        } else {
            drive
        };
        let input = dry.map(|x| x * gain);
        let mut output = self.current.tick(input, ruin);

        // Warm a second transform on live input. Finish any fade already
        // under way before taking the latest target from a dense Tune sweep.
        if self.transition == 0 && target != self.current.grid {
            self.next.start(target);
            self.transition = target.period() + fade;
        }
        if self.transition > fade {
            self.next.warm(input);
            self.transition -= 1;
        } else if self.transition == fade && target == self.current.grid {
            // Wait until the fade boundary before canceling. Even sample-rate
            // modulation can only start a new window once per turn.
            self.transition = 0;
        } else if self.transition != 0 {
            let next = self.next.tick(input, ruin);
            self.transition -= 1;
            output = blend(output, next, 1. - self.transition as f64 / fade as f64);
            if self.transition == 0 {
                std::mem::swap(&mut self.current, &mut self.next);
            }
        }
        // Keep the restoration detector warm through dry and unprocessed
        // passages. Bound only its reference, preserving the dry path.
        let reference = if peak > 4096. {
            dry.map(|sample| sample * (4096. / peak))
        } else {
            dry
        };
        let restored = self.bands.tick(reference, output, self.link.advance());
        blend(dry, blend(output, restored, self.restore.advance()), wet)
    }
}

impl Kernel<6> for State {
    fn reset(&mut self) {
        // The next nonempty call starts fresh at its loaded controls.
        self.rate = 0.;
        self.transition = 0;
    }

    fn render(
        &mut self,
        _: Precision,
        rate: f64,
        &[drive, tuning, ruin, wet, restore, link]: &[f32; 6],
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let target = Grid::new(rate, tune(f64::from(tuning)));
        let fade = (rate * 0.003).round() as usize;
        let ramp = if self.rate != rate {
            self.current.start(target);
            self.bands = restore::Processor::new(rate, restore::Bass::Signed);
            self.transition = 0;
            self.rate = rate;
            0
        } else {
            fade
        };
        self.drive.set((6. * f64::from(drive)).exp2(), ramp);
        self.ruin.set(f64::from(ruin), ramp);
        self.wet.set(f64::from(wet), ramp);
        self.restore.set(f64::from(restore), ramp);
        self.link.set(f64::from(link), ramp);
        for (l, r) in left.iter_mut().zip(right) {
            [*l, *r] = self.tick([*l, *r], target, fade);
        }
    }
}
