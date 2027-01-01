# Validation

## Local checks

Run from the workspace root with the pinned toolchain. Linux LV2 verification
uses `lilv-utils`. Install `lv2-dev` and `sordi` for the separate Turtle check.

```sh
cargo xtask check
cargo xtask test
cargo test --locked -p airwindows-plus
cargo doc --locked --workspace --all-features --no-deps
python3 -B -m unittest discover -s .agents/skills/airwindows-plus-sync/scripts
cargo xtask release
```

## Staged plug-ins

Use a fresh output directory. The package task never installs plug-ins.
Verification uses release kernels for optimized bundles. For local debug
builds, give both package and verify the `--debug` flag.
Verification opens the staged binaries and compares every entry with its
kernel. Run on Windows, Linux or macOS for the corresponding native formats.
The additional variant suite exercises automation, latency and filter
responses through VST3.

```sh
cargo xtask package all --out target/staged
cargo xtask verify all --out target/staged
RSAIRWINDOWS_BUNDLES="$PWD/target/staged" cargo test --locked --release -p airwindows-plus --test variants -- --ignored
```

On Linux, check the declarations with
`lv2_validate "$PWD"/target/staged/lv2/rsAirwindowsPlus.lv2/*.ttl`.
The [LV2 host test](lv2/tests/packaged.rs) checks the exported processors
using their public URIs. The CLAP, VST3 and AUv2 hosts use the suite’s
validation library. Testing a format locally requires a matching host OS.

## Migration baseline

The three [variant designs](validation/design-rates.csv) come from
[rsAirwindows v693](https://github.com/robhanlon22/rsAirwindows/tree/d4ae1b4c5171d479419a2055ab4f54b5983ccbc4).
All six implementation and metadata files matched their v693 source at
transfer. The [profile and identity tests](processors/tests/variants.rs)
and [staged VST3 checks](processors/tests/variants/native.rs) preserve
the behavior behind those IDs. The three LV2 URIs and all 24 port
definitions also matched the old manifest.

A side-by-side Rust render compared the old and new registries using
the same 8,192-frame stereo stimulus per case. It included varying block
sizes, automation, impulses, silence, swept tones, noise and overloads.
Each case repeated after reset.

| Variant | Cases | Identical output samples, counting both channels |
| --- | ---: | ---: |
| ClipOnly3Mod | 73 | 2,392,064 |
| Madoggy | 432 | 14,155,776 |
| Slew4Mod | 51 | 1,671,168 |
| Total | 556 | 18,219,008 |

There were no differing samples. The comparison included single- and
double-precision host paths, clean and plug-in modes, seeded clipping
and Madoggy’s eight circuit/oversampling combinations. Native rates were
44,100, 47,952.048, 48,000, 88,200, 96,000, 144,000, 176,400 and 192,000 Hz.
Lower graph rates of 8,000, 22,050 and 32,000 Hz were tested where supported.
These results concern the migration. Future changes still need regression tests.

## Texture experiment

The [controlled comparison](texture/README.md) uses known components,
identical edits and a common Attack detector. The [listening comparison](listening/README.md)
uses the original C++ Kalman and Stonefire processors. The
[registry tests](processors/tests/catalog.rs) also verify neutral delay,
reset, memory and gain mapping, detector selection, unique identities,
and agreement with the manual.

## SpectralRuin

Run the [independent transform checks](processors/tests/spectralruin.rs) and
time one stereo instance on your computer.

```sh
cargo test --locked -p airwindows-plus --test spectralruin --test restoration
cargo run --locked --release -p airwindows-plus --example time_spectralruin
```

The reference recomputes every coefficient from the sample history. At
48 kHz the driven setting uses 256 samples, including the one just
received. At 44.1 kHz it uses 235, which catches mistakes in weighting
the highest positive frequency. The tests cover both precisions, a
change to future input, retuning, reset, the dry path, stereo linking,
overload recovery, allocation and the host’s reported tail.

For v5, three stereo excerpts at 48 kHz compared the original driven
prototype with the release kernel. All 1,153,536 channel samples matched
before listening trims. Use `[1, 0.5, 0, 1, 0, 0.36]` in v7. The
listening examples had about 14 dB of attenuation after the effect.
The processor applies no matching trim.

For v7, six four-second excerpts at 48 kHz matched the driven v5
output with **Restore** at 0%. At 100% the same excerpts matched
the v6 `signed` example at **Link** settings of 0%, 36% and 100%.
The host stores a single-precision setting. Giving the example the
same setting produced identical samples. With 0.36 in double precision
the largest absolute difference was below 5.1 × 10⁻⁹.

The [restoration tests](processors/tests/restoration.rs) keep short
references from v6 and measure the correlation with a 70 Hz note
under stereo noise at full **Ruin**. They also compare each sample
during automation with three continuously running processors. Checks
for zero latency, overload recovery and tail length cover project
rates from 8 to 192 kHz.

Longer windows interleave independent transforms. At 192 kHz the lowest
**Tune** setting uses 32 transforms of 128 samples each. The regression
compares every frame with its own lower-rate reference, including a
partial final window. The [developer guide](docs/manual/developers.md)
explains the audible tradeoff.

The v5 measurements give the median elapsed time as a percentage of the
audio duration for three runs of about one second on an AMD EPYC 9V74
virtual machine with Rust 1.101.0. Each callback processes 256 frames.
The first callback is excluded. **Drive** and **Dry/Wet** are at maximum.

| Project rate | Tune 187.5 Hz, Ruin 0% | Tune 187.5 Hz, Ruin 100% | Tune 46.875 Hz, Ruin 100% | Moving Tune, Ruin 85% |
| --- | ---: | ---: | ---: | ---: |
| 48 kHz | 6.8% | 13.8% | 28.1% | 33.3% |
| 96 kHz | 13.6% | 30.1% | 30.0% | 32.3% |
| 192 kHz | 13.2% | 26.0% | 35.7% | 33.9% |

The v7 runs use the same timing procedure. **Link** stays at 36%.
The first two columns of results have **Restore** at 0%. The other
three have it at 100%. Both sets of envelopes keep running at either
end of the control.

| Project rate | Original crush | Original full Ruin | Restored full Ruin | Restored at 46.875 Hz | Restored sweep |
| --- | ---: | ---: | ---: | ---: | ---: |
| 48 kHz | 9.2% | 16.0% | 13.9% | 26.5% | 28.2% |
| 96 kHz | 14.2% | 28.4% | 30.6% | 38.3% | 31.0% |
| 192 kHz | 20.1% | 29.3% | 30.6% | 33.5% | 43.8% |

The sweep changes **Tune** between 46.875 and about 53.85 Hz once per
block. It includes the work of filling and crossfading a second window.
These are throughput measurements. Individual callbacks can take longer,
especially on a busy machine.

## Spit, Friction, Beating, Fray and Afterimage

The [catalog checks](processors/tests/catalog.rs) compare the direct
graph with the native block path during control changes. The five
effects run at the project rate. The standalone tests exercise the
kernels before the packaged host checks.

- **Spit** returns to dry after the last attack with **Residue** at
  0%. The tests include a bright accent over a held bass note and
  a sustained sawtooth. High **Sensitivity** can retrigger on a low,
  sharp waveform.
- **Friction** at 100% **Dry/Wet** and **Left/Right** silences either
  input alone. The [reference](processors/tests/friction.rs) computes
  three complete Fourier transforms to check the newest sample at 8,
  44.1, 48 and 192 kHz. A second test drives both inputs with the
  same full-scale impulse. The spectral path rounds coincident peaks
  above 0.8 after drive compensation.
- **Beating** follows the 9 Hz pulse of two notes one step apart in
  31 equal divisions of the octave near 400 Hz. The tests also check
  a glide to unison, a single tone and a pair panned hard apart.
  High drive can produce aliasing, especially at low project rates.
- **Fray** leaves the mono sum intact. A steady 500 Hz input produces
  a 1 kHz side signal with no measurable 500 Hz component in the test.
  The [release test](plugins/fray/src/tests.rs) drops **Drive** while
  the repeats ring to catch any gain change applied to stored audio.
- **Afterimage** recalls pitches on a later unpitched attack, even
  when the original chord has opposite polarity in the two channels.
  The tests distinguish learning, holding, forgetting and the 14 s
  audio tail. Close pitches can merge, and a loud harmonic can take
  the place of a fundamental.

Run the [timing example](processors/examples/time_plus.rs) to estimate
the cost of one stereo instance. It reports the median of three
one-second passes in 256-frame blocks, including copies into the
buffers. The two Friction rows use **Spectrum** at 0% and 100%.

```sh
cargo run --locked --release -p airwindows-plus --example time_plus
```

In two runs on a shared Linux x86-64 machine at 48 kHz, the full
spectral comparison used 6.8–8.0% of one core. At 192 kHz it used
40–44%. For lower cost use **Spectrum** at 0%. Both analysis windows
stay current, but the processor skips the inverse transforms.
