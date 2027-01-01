# Validation

To check a sound change, start with the processor’s tests. To check
a build, [load the staged plug-ins](#staged-plug-ins). For a change to
an Airwindows parent, [identify the right reference](PORTING.md#checking-a-change)
before comparing samples.

## Local checks

Run from the workspace root with the [pinned Rust toolchain](rust-toolchain.toml).
Pick the smallest test that covers the change.

| Change | Focused check |
| --- | --- |
| A single processor, such as Madoggy | `cargo test --locked -p rs-madoggy` |
| [The three variants](#migration-baseline) and their saved identities | `cargo test --locked -p airwindows-plus --test variants` |
| Processor order, controls, rates and the combined manual | `cargo test --locked -p airwindows-plus --features manual --test catalog` |
| [Texture detectors](#texture-experiment) | `cargo test --locked -p airwindows-texture` |
| Shared sliding transform and SpectralRuin restoration | `cargo test --locked -p airwindows-plus --test spectralruin --test restoration --test friction` |
| [The five v8 processors](#spit-friction-beating-fray-and-afterimage) | `cargo test --locked -p rs-spit -p rs-friction -p rs-beating -p rs-fray -p rs-afterimage` |

The full checks below also cover formatting, Clippy, the registry with
and without the optional manual, Rust documentation and the suite
dependency pins. The release rehearsal needs a full Git checkout.

```sh
cargo xtask check
cargo xtask test
cargo test --locked -p airwindows-plus
cargo doc --locked --workspace --all-features --no-deps
python3 -B .agents/skills/airwindows-plus-sync/scripts/upstream_delta.py --pin
python3 -B -m unittest discover -s .agents/skills/airwindows-plus-sync/scripts
cargo xtask release
```

## Staged plug-ins

Use a fresh output directory. Packaging leaves installed plug-ins alone.
Verification opens each staged binary and compares its output with its
Rust kernel. Run on the target operating system for CLAP and VST3, on
macOS for AUv2 and on Linux for LV2. Linux verification needs
`lilv-utils`. Install `lv2-dev` and `sordi` for the separate Turtle check.

The final command runs additional [VST3 checks](processors/tests/variants/native.rs)
on the three variants. These cover automation, reported delay and filter
responses. The shell syntax below works on Linux and macOS.

```sh
cargo xtask package all --out target/staged
cargo xtask verify all --out target/staged
RSAIRWINDOWS_BUNDLES="$PWD/target/staged" cargo test --locked --release -p airwindows-plus --test variants -- --ignored
```

In PowerShell, set `$env:RSAIRWINDOWS_BUNDLES = "$PWD/target/staged"`
and run the last line starting at `cargo test`. For debug builds, add
`--debug` to both package and verify and omit `--release` from the VST3
test. Verification uses an optimized reference for an optimized bundle.

On Linux, validate the declarations separately.

```sh
lv2_validate "$PWD"/target/staged/lv2/rsAirwindowsPlus.lv2/*.ttl
```

The [LV2 host test](lv2/tests/packaged.rs) checks the exported processors
using their public URIs. The CLAP, VST3 and AUv2 hosts use the suite’s
validation library.

## Migration baseline

The [Plus v2 comparison](https://github.com/robhanlon22/rsAirwindowsPlus/blob/c5b3b24cb7b441974e6a647e1cedd78a5c702936/VALIDATION.md#migration-baseline)
tested whether the three [variants](PORTING.md#airwindows-variants)
survived the move from [rsAirwindows v693](https://github.com/robhanlon22/rsAirwindows/tree/d4ae1b4c5171d479419a2055ab4f54b5983ccbc4).
All six implementation and metadata files matched the v693 files at
transfer. The three LV2 URIs and all 24 port definitions also matched
the old manifest. The suite’s [earlier comparisons](https://github.com/robhanlon22/rsAirwindows/blob/d4ae1b4c5171d479419a2055ab4f54b5983ccbc4/VALIDATION.md#fork-variants)
used local VST3 and AU renders of the same designs. Neither comparison
measures agreement with Chris Johnson’s C++ parents.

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

For later changes, the [registry tests](processors/tests/variants.rs)
check keys, Audio Unit subtypes, parent links, rates and seed handling.
They also check the delay of all eight Madoggy configurations. In
`Mode::Clean`, ClipOnly3Mod and Slew4Mod accept graph rates down to 8 kHz
and convert to 44.1 kHz below that design rate. Madoggy starts at
44.1 kHz. In `Mode::Plugin`, all three accept 44.1–192 kHz.

### Regression targets

These values come from tests of the variants. They help distinguish
a change in the sound from a change in the reported delay.

| Processor | What the test requires |
| --- | --- |
| [ClipOnly3Mod](plugins/clip_only3_mod/src/lib.rs) | A 0.8 impulse reaches the output at the reported delay in both modes. Its peak stays at 0.8 with **Moving Ceiling** off and falls to about 0.444 with it on. |
| [Madoggy](plugins/madoggy/src/lib.rs) | At 48 kHz and 4×, the 20 Hz response relative to 1 kHz stays within 0.01 dB of the software reference. Raising **Input Trim** from 0 to +40 dB moves **1202** from −0.025 to −1.438 dB. **Mackity** stays at −1.584 dB. |
| [Slew4Mod](plugins/slew4_mod/src/lib.rs) | With a 12,013 Hz tone and **Slew Reduction** at 87%, the third harmonic or its alias stays below −130 dBFS at the tested levels. The test also checks the fundamental at 44.1, 48 and 96 kHz. |

## Texture experiment

The [controlled comparison](texture/README.md) measures error against a
known edit made before mixing. The [streaming tests](texture/tests/stream.rs)
check recombination, stereo behavior, reset, artifacts and matching
**Attack** edits. The [registry tests](processors/tests/catalog.rs)
check detector selection, **Memory**, gain mapping and the exact delay
at neutral settings. At 48 kHz this delay is 1,024 samples for both
processors.

The [listening comparison](listening/README.md) also renders the
original C++ Kalman and Stonefire. It matches playback levels.
The controls and signal paths of the four effects differ.

## SpectralRuin

Run the [independent transform checks](processors/tests/spectralruin.rs)
and [restoration tests](processors/tests/restoration.rs). The second
command times one stereo instance on your computer.

```sh
cargo test --locked -p airwindows-plus --test spectralruin --test restoration
cargo run --locked --release -p airwindows-plus --example time_spectralruin
```

The reference recomputes every coefficient from the sample history. At
48 kHz the driven setting uses 256 samples, including the one just
received. At 44.1 kHz it uses 235. With an odd window length the highest
positive frequency has a negative-frequency partner. The tests check
that both count in the output. They also cover both precisions, a
change to future input, retuning, reset, the dry path, stereo linking,
overload recovery, allocation and the host’s reported tail.

Longer windows interleave independent transforms. At 192 kHz the lowest
**Tune** setting uses 32 transforms of 128 samples each. The regression
compares each sequence with a separate 48 kHz render, including a
partial final window. The [developer guide](docs/manual/developers.md)
explains the audible tradeoff.

### Release comparisons

For [v5](https://github.com/robhanlon22/rsAirwindowsPlus/blob/48b67a0eab3b25278ccc60b4ffa714a7372a91d3/VALIDATION.md#spectralruin),
three stereo excerpts at 48 kHz compared the original driven prototype
with the release kernel. All 1,153,536 channel samples matched before
listening trims. The listening examples had about 14 dB of attenuation
after the effect. The processor applies no matching trim.

Turn down your monitors before replaying the driven sound. From v7 on,
use normalized settings `[1, 0.5, 0, 1, 0, 0.36]` for **Drive**, **Tune**,
**Ruin**, **Dry/Wet**, **Restore** and **Link** in that order.

For [v7](https://github.com/robhanlon22/rsAirwindowsPlus/blob/094635e8c50e1b470b7d80313be95632dc1d5afd/VALIDATION.md#spectralruin),
six four-second excerpts at 48 kHz matched the driven v5 output with
**Restore** at 0%. At 100% the same excerpts matched the
[v6 `signed` example](processors/examples/ruin_shape/README.md) at
**Link** settings of 0%, 36% and 100%. The host stores a single-precision
setting. Giving the example the same setting produced identical samples.
With 0.36 in double precision the largest absolute difference was below
5.1 × 10⁻⁹.

The restoration tests keep short references from v6 and measure the
correlation with a 70 Hz note under stereo noise at full **Ruin**. In
each channel the test requires absolute correlation below 0.05 with
**Restore** at 0% and positive correlation above 0.3 at 100%. A separate
test compares every sample during automation with three continuously
running processors. Checks for zero latency, overload recovery and tail
length cover project rates from 8 to 192 kHz.

### Timing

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
graph in blocks of up to 41 samples with longer native blocks during
control changes. At 48 kHz the required difference is below 10⁻¹² per
sample. All five run at the project rate and report zero latency. The
tests check tail lengths separately. In `Mode::Clean` the supported
range is 8–192 kHz. In `Mode::Plugin` it is 44.1–192 kHz.

- [**Spit**](plugins/spit/src/lib.rs) returns to dry after the last
  attack with **Residue** at 0%. The tests include a bright accent
  over a held bass note and a sustained sawtooth. High **Sensitivity**
  can retrigger on a low, sharp waveform.
- [**Friction**](processors/tests/friction.rs) at 100% **Dry/Wet** in
  **Left/Right** mode returns silence when either input runs alone.
  At 0% **Spectrum** this happens immediately. With spectral processing,
  the previous overlap must first leave the window. The reference
  computes complete forward and inverse transforms for each input
  and their sum at 8, 44.1, 48 and 192 kHz. A separate test sends
  coincident impulses to both inputs. The spectral path rounds peaks
  above 0.8 after drive compensation.
- [**Beating**](plugins/beating/src/tests.rs) follows the roughly 9 Hz
  pulse between two notes one step apart in 31 equal divisions of the
  octave near 400 Hz. The tests also check a glide through unison, a
  single tone and a pair panned hard apart. High **Drive** can produce
  aliasing, especially at low project rates.
- [**Fray**](plugins/fray/src/tests.rs) preserves the mono sum within
  rounding error. With a 500 Hz sine at 48 kHz, the test requires
  a side amplitude above 0.002 at 1 kHz and below 10⁻¹² at 500 Hz.
  Dropping **Drive** during the repeats must change the peak of
  the stored reflections by less than 1%.
- [**Afterimage**](plugins/afterimage/src/tests.rs) recalls pitches on
  a later unpitched attack, even when the original chord has opposite
  polarity in the two channels. The tests distinguish learning,
  holding, forgetting and the 14 s audio tail. Close pitches can merge,
  and a loud harmonic can take the place of a fundamental.

### Timing the five effects

Run the [timing example](processors/examples/time_plus.rs) to estimate
the cost of one stereo instance. It reports the median of three
one-second passes in 256-frame blocks, including copies into the
buffers. The two Friction rows use **Spectrum** at 0% and 100%.

```sh
cargo run --locked --release -p airwindows-plus --example time_plus
```

In two runs on a shared Linux x86-64 machine, Friction with
**Spectrum** at 100% used 6.8–8.0% of one core at 48 kHz and 40–44%
at 192 kHz. At 0% both analysis windows stay current, but the
processor skips the inverse transforms.
