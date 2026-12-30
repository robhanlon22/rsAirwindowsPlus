//! Offline host for listening/compare.py. Input and output are interleaved
//! stereo f64le at 48 kHz. Uses the actual Plus descriptors.
use airwindows_plus::find;
use std::{
    env,
    error::Error,
    io::{self, Read, Write},
};

const RATE: f64 = 48_000.;
const BLOCK: usize = 256;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let name = args.next().ok_or("missing processor")?;
    if !matches!(
        name.as_str(),
        "TexturePhase" | "TextureKalman" | "SpectralRuin"
    ) {
        return Err("expected TexturePhase, TextureKalman or SpectralRuin".into());
    }
    let params = args
        .map(|s| s.parse::<f32>())
        .collect::<Result<Vec<_>, _>>()?;
    if params.len() != 4 || params.iter().any(|p| !(0.0..=1.0).contains(p)) {
        return Err("expected four normalized settings".into());
    }
    let desc = find(&name).ok_or("missing processor")?.descriptor();
    let mut effect = (desc.activate)(RATE);
    let mut skip = desc.latency_at(RATE) as usize;
    // The caller already includes room for the overlap-add tail. Feed
    // one extra delay of silence to compensate without shortening the file.
    let mut input = io::stdin()
        .lock()
        .chain(io::repeat(0).take((skip * 16) as u64));
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut buffer = [0_u8; BLOCK * 16];
    let mut left = [0.; BLOCK];
    let mut right = [0.; BLOCK];
    loop {
        let count = read_block(&mut input, &mut buffer)?;
        if !count.is_multiple_of(16) {
            return Err("incomplete stereo frame".into());
        }
        for (i, frame) in buffer[..count].as_chunks::<16>().0.iter().enumerate() {
            left[i] = f64::from_le_bytes(frame[..8].try_into()?);
            right[i] = f64::from_le_bytes(frame[8..].try_into()?);
        }
        let frames = count / 16;
        effect.process(RATE, &params, &mut left[..frames], &mut right[..frames]);
        for (&l, &r) in left[..frames].iter().zip(&right).skip(skip) {
            output.write_all(&l.to_le_bytes())?;
            output.write_all(&r.to_le_bytes())?;
        }
        skip = skip.saturating_sub(frames);
        if count < buffer.len() {
            break;
        }
    }
    output.flush()?;
    Ok(())
}

fn read_block(input: &mut impl Read, buffer: &mut [u8]) -> io::Result<usize> {
    let mut count = 0;
    while count < buffer.len() {
        match input.read(&mut buffer[count..]) {
            Ok(0) => break,
            Ok(n) => count += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(count)
}
