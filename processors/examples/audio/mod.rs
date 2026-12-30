//! Stream interleaved stereo f64le through a fixed-size offline host.
use std::io::{self, Read, Write};

pub(super) const RATE: f64 = 48_000.;
pub(super) const BLOCK: usize = 256;

pub(super) fn stream(
    mut skip: usize,
    mut process: impl FnMut(&mut [f64], &mut [f64]) -> io::Result<()>,
) -> io::Result<()> {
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
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "incomplete stereo frame",
            ));
        }
        for (i, frame) in buffer[..count].as_chunks::<16>().0.iter().enumerate() {
            left[i] = f64::from_le_bytes(frame[..8].try_into().expect("eight bytes"));
            right[i] = f64::from_le_bytes(frame[8..].try_into().expect("eight bytes"));
        }
        let frames = count / 16;
        process(&mut left[..frames], &mut right[..frames])?;
        for (&l, &r) in left[..frames].iter().zip(&right).skip(skip) {
            output.write_all(&l.to_le_bytes())?;
            output.write_all(&r.to_le_bytes())?;
        }
        skip = skip.saturating_sub(frames);
        if count < buffer.len() {
            break;
        }
    }
    output.flush()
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
