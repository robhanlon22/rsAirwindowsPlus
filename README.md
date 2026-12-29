# rsAirwindowsPlus

Independent Rust processors for the [rsAirwindows](https://github.com/robhanlon22/rsAirwindows)
family. The upstream ports stay in the suite. This workspace contains the
three original fork variants and a pair of spectral texture experiments.

| Processor | Starting point |
| --- | --- |
| rsClipOnly3Mod | Compare consecutive clipped peaks with Moving Ceiling off and on. |
| rsMadoggy | Compare the Mackity and 1202 input circuits. Stop playback before changing oversampling. |
| rsSlew4Mod | Soften fast changes while keeping the dry signal on the same clock. |
| rsTexturePhase | Divide the spectrum by phase continuity and rising energy. |
| rsTextureKalman | Use a covariance-tracking predictor with the same windows and controls. |

## Try the experiment

Loop a plucked instrument or a drum room. Start with the three levels at
0 dB. Lower **Texture** by 3 dB, listen to the tails, then switch detectors
at the same settings. **Body** adjusts predictable sound. **Attack** adjusts
rapid increases in energy. **Memory** controls how long the detector averages
the evidence. The labels describe tendencies. A pitch bend can appear in
Texture and a steady hiss can contribute to Body.

Both versions share a stereo gain per frequency bin. At unity the output is
the exact input delayed by one window, 1,024 samples at 48 kHz. Account for
this delay in parallel signals. The comparison is experimental.

## Build

Use the pinned toolchain with rustup. Cargo fetches the shared DSP and host
crates at the revision recorded in [Cargo.toml](Cargo.toml).

```sh
cargo xtask check
cargo xtask test
cargo build --locked --release -p rs-texture-phase -p rs-texture-kalman --features clap
```

Use the `airwindows-plus` crate for direct Rust processing. Its `entries()`
and `find()` use the suite's descriptor and processor types. Opt into its
`manual` feature for the corresponding offline directory.

See [installation and migration](INSTALL.txt) and [credits](THIRD_PARTY.md).
