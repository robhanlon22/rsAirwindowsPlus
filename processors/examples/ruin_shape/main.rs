//! Audition output treatments after the unmodified SpectralRuin processor.
#![forbid(unsafe_code)]

#[path = "../audio/mod.rs"]
mod audio;
mod bands;
mod match_gain;
mod shape;

use airwindows_plus::find;
use audio::{BLOCK, RATE};
use std::{env, error::Error, io};

type Frame = [f64; 2];
const USAGE: &str = "usage: ruin_shape <current|match|shape|bands> <ruin> [drive [tune]]";

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let mode = args.next().ok_or(USAGE)?;
    let ruin = args.next().ok_or(USAGE)?.parse()?;
    let drive = args.next().map(|v| v.parse()).transpose()?.unwrap_or(1.);
    let tune = args.next().map(|v| v.parse()).transpose()?.unwrap_or(0.5);
    let params = [drive, tune, ruin, 1.];
    if args.next().is_some() || params.iter().any(|p| !(0.0..=1.0).contains(p)) {
        return Err(USAGE.into());
    }

    let desc = find("SpectralRuin")
        .ok_or("missing SpectralRuin")?
        .descriptor();
    let mut effect = (desc.activate)(RATE);
    let mut post = treatment(&mode, RATE)?;
    audio::stream(0, |left, right| {
        let mut dry = [[0.; 2]; BLOCK];
        for (frame, (&l, &r)) in dry.iter_mut().zip(left.iter().zip(right.iter())) {
            if !l.is_finite() || !r.is_finite() || l.abs().max(r.abs()) > 4096. {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid input sample",
                ));
            }
            *frame = [l, r];
        }
        effect.process(RATE, &params, left, right);
        for (input, (l, r)) in dry.into_iter().zip(left.iter_mut().zip(right)) {
            [*l, *r] = post(input, [*l, *r]);
        }
        Ok(())
    })?;
    Ok(())
}

type Treatment = Box<dyn FnMut(Frame, Frame) -> Frame>;

fn treatment(mode: &str, rate: f64) -> Result<Treatment, &'static str> {
    match mode {
        "current" => Ok(Box::new(|_, wet| wet)),
        "match" => {
            let mut gain = match_gain::Processor::new(rate);
            Ok(Box::new(move |dry, wet| gain.tick(dry, wet)))
        }
        "shape" => {
            let mut envelope = shape::Processor::new(rate);
            Ok(Box::new(move |dry, wet| envelope.tick(dry, wet)))
        }
        "bands" => {
            let mut bands = bands::Processor::new(rate);
            Ok(Box::new(move |dry, wet| bands.tick(dry, wet)))
        }
        _ => Err(USAGE),
    }
}
