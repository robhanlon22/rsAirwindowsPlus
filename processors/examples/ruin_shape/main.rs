//! Audition output treatments after the original SpectralRuin distortion.
#![forbid(unsafe_code)]

#[path = "../audio/mod.rs"]
mod audio;
#[path = "../../../plugins/spectral_ruin/src/restore.rs"]
mod bands;
mod match_gain;
mod shape;

use airwindows_plus::find;
use audio::{BLOCK, RATE};
use std::{env, error::Error, io};

type Frame = [f64; 2];
const USAGE: &str =
    "usage: ruin_shape <current|match|shape|bands|signed> <ruin> [drive [tune [link]]]
link is only available in signed mode";

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let mode = args.next().ok_or(USAGE)?;
    let ruin = args.next().ok_or(USAGE)?.parse()?;
    let drive = args.next().map(|v| v.parse()).transpose()?.unwrap_or(1.);
    let tune = args.next().map(|v| v.parse()).transpose()?.unwrap_or(0.5);
    let link = args.next().map(|v| v.parse::<f64>()).transpose()?;
    // All treatments start from the v5 carrier. Apply restoration only once.
    let params = [drive, tune, ruin, 1., 0., 0.36];
    if args.next().is_some()
        || link.is_some_and(|v| mode != "signed" || !(0.0..=1.0).contains(&v))
        || params.iter().any(|p| !(0.0..=1.0).contains(p))
    {
        return Err(USAGE.into());
    }

    let desc = find("SpectralRuin")
        .ok_or("missing SpectralRuin")?
        .descriptor();
    let mut effect = (desc.activate)(RATE);
    let mut post = treatment(&mode, RATE, link.unwrap_or(0.))?;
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

fn treatment(mode: &str, rate: f64, link: f64) -> Result<Treatment, &'static str> {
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
        "bands" | "signed" => {
            let bass = if mode == "signed" {
                bands::Bass::Signed
            } else {
                bands::Bass::Envelope
            };
            let mut bands = bands::Processor::new(rate, bass);
            Ok(Box::new(move |dry, wet| bands.tick(dry, wet, link)))
        }
        _ => Err(USAGE),
    }
}

#[cfg(test)]
mod tests {
    use super::treatment;

    #[test]
    fn every_mode_responds_on_the_first_frame_and_runs_without_allocations() {
        for (mode, link) in [
            ("current", 0.),
            ("match", 0.),
            ("shape", 0.),
            ("bands", 0.),
            ("signed", 0.),
            ("signed", 0.36),
            ("signed", 1.),
        ] {
            for rate in [44_100., 48_000., 96_000., 192_000.] {
                let mut tick = treatment(mode, rate, link).expect("known mode");
                let activity = allocation_counter::measure(|| {
                    assert_eq!(tick([0.; 2], [0.; 2]), [0.; 2]);
                    let frame = tick([0.125, -0.125], [0.5, -0.5]);
                    assert!(frame[0] > 0.);
                    assert_eq!(frame[1], -frame[0]);
                    for i in 0..4096 {
                        let v = (f64::from(i) * 0.05).sin();
                        let output = tick([v, -v], [v * 0.3, -v * 0.4]);
                        assert!(output.into_iter().all(f64::is_finite));
                    }
                });
                assert_eq!(activity, allocation_counter::AllocationInfo::default());
            }
        }
    }
}
