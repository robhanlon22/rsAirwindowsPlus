//! Offline host for Plus listening comparisons. Input and output are interleaved
//! stereo f64le at 48 kHz. Uses the actual Plus descriptors.
mod audio;

use airwindows_plus::find;
use audio::RATE;
use std::{env, error::Error};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let name = args.next().ok_or("missing processor")?;
    let params = args
        .map(|s| s.parse::<f32>())
        .collect::<Result<Vec<_>, _>>()?;
    let desc = find(&name).ok_or("missing processor")?.descriptor();
    if params.len() != desc.params.len() || params.iter().any(|p| !(0.0..=1.0).contains(p)) {
        return Err(format!("expected {} normalized settings", desc.params.len()).into());
    }
    let mut effect = (desc.activate)(RATE);
    let skip = desc.configured_latency(RATE, |i| params[i]) as usize;
    audio::stream(skip, |left, right| {
        effect.process(RATE, &params, left, right);
        Ok(())
    })?;
    Ok(())
}
