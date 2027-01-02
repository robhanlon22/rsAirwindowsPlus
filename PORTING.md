# Where the Plus effects come from

For ClipOnly3Mod, Madoggy and Slew4Mod, use the
[rsAirwindows v693 implementations](https://github.com/robhanlon22/rsAirwindows/tree/d4ae1b4c5171d479419a2055ab4f54b5983ccbc4/plugins)
as the reference for an existing session. To understand why a variant
sounds different, compare it with its [Airwindows parent](#airwindows-variants).
The [other eight effects](#original-plus-designs) began in Plus and have
their own reference tests.

## Airwindows variants

Chris Johnson wrote ClipOnly3, Mackity and Slew4. Each remains available
in [rsAirwindows](https://github.com/robhanlon22/rsAirwindows). The suite
gave the three variants separate plug-in IDs and recorded the design
choices as [I004–I006](https://github.com/robhanlon22/rsAirwindows/blob/d4ae1b4c5171d479419a2055ab4f54b5983ccbc4/validation/provenance.csv#L198-L200).
[Plus v2](https://github.com/robhanlon22/rsAirwindowsPlus/commit/c5b3b24cb7b441974e6a647e1cedd78a5c702936)
took over those IDs and the corresponding code. The
[registry comparison](VALIDATION.md#migration-baseline) checks that transfer.
See [Open an older project](INSTALL.txt) for format and bundle compatibility.

| Record | Original C++ | Suite port | Plus variant |
| --- | --- | --- | --- |
| I004 | [ClipOnly3](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/plugins/LinuxVST/src/ClipOnly3/ClipOnly3Proc.cpp) | [rsClipOnly3](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/plugins/clip_only3/src/lib.rs) | [ClipOnly3Mod](#cliponly3mod) |
| I005 | [Mackity](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/plugins/LinuxVST/src/Mackity/MackityProc.cpp) | [rsMackity](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/plugins/mackity/src/lib.rs) | [Madoggy](#madoggy) |
| I006 | [Slew4](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/plugins/LinuxVST/src/Slew4/Slew4Proc.cpp) | [rsSlew4](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/plugins/slew4/src/lib.rs) | [Slew4Mod](#slew4mod) |

The [design-rate table](validation/design-rates.csv) explains why all
three use 44.1 kHz as a reference. For ClipOnly3Mod and Slew4Mod this
was a design choice. For Madoggy the evidence comes from the response
of Mackity’s filters. The reference rate describes how to tune the
processor even when the project runs at a different rate.

## ClipOnly3Mod

[Chris describes](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/Airwindopedia.txt#L1182-L1192)
how noise changes the entry into clipping and the release. ClipOnly3
also applies a second ceiling that falls as the signal gets steeper.
[ClipOnly3Mod](plugins/clip_only3_mod/src/lib.rs) keeps the randomized
transition but makes that ceiling optional. **Moving Ceiling** starts
at **Off**, which still clips peaks. With the control **On**, the steeper
change on either side of the delayed sample sets the second limit.
Switching takes 5 ms.

Each pending sample carries the sign of its own threshold crossing.
If the next peak swings to the opposite extreme, the release calculation
limits that new value before interpolating. This matters on consecutive
clipped peaks and rapid polarity reversals.

The [shared delay](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/dsp/src/clip/timed.rs)
uses the interval Chris describes for
[ClipOnly2](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/Airwindopedia.txt#L1180).
One sample period at 44.1 kHz lasts just over one sample at 48 kHz.
The Rust code aligns the one- and two-sample results before blending
them. Both ceiling settings report two samples of latency at 48 kHz.

## Madoggy

[Chris based Mackity](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/Airwindopedia.txt#L4049-L4057)
on the input stage of a pre-VLZ Mackie 1202, listening at the insert.
[Madoggy](plugins/madoggy/src/lib.rs) offers two input circuits with
the same Mackity saturation curve. **Mackity** uses the parent’s bass
response. **1202**, the default, models the line input, trim capacitor
and insert load from the MS1202 Rev K schematic. Changing **Input Trim**
also changes bass response in this model. Its comparison is against a
software reference. The model hasn’t been verified against a physical
mixer. The code also limits what an overload can store in the simulated
capacitors and lets them discharge in silence so a later boost won’t
bring back the previous phrase.

Only the saturation stage runs at the selected multiple of the project
rate. The [filters around it](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/dsp/src/console/mackity/bandwidth.rs)
run at the project rate and separately match the two 19.16 kHz sections
of Mackity at 44.1 kHz. This keeps the level hitting saturation and the
filtering of the generated harmonics consistent across rates.

**Oversampling** is a [setup parameter](plugins/madoggy/src/metadata.rs).
Changing it resets both channels. Stop playback and let the host
update delay compensation. At 1×, 2×, 4× and 8×, the delays are 0, 64,
80 and 84 samples respectively. New instances start at 4×.

## Slew4Mod

[Slew4](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/Airwindopedia.txt#L5462-L5472)
looks two samples ahead to choose how much averaging to apply.
The parent scales the depth with the project rate. Its lookahead
stays at two host samples.

[Slew4Mod](plugins/slew4_mod/src/lib.rs) keeps the detector and averaging
windows on the time scale of the 44.1 kHz design. Each channel advances
all eight averaging stages in sequence, even when the selected depth
uses only the first few. It oversamples at 4× below 88.2 kHz and 2×
from 88.2 kHz up.

Only the difference between the smoothed and unsmoothed signals goes
through the return filters. The processor adds it to the delayed input
at the project rate. At 0% **Slew Reduction** the difference vanishes.
The [reported latency](plugins/slew4_mod/src/metadata.rs) still includes
lookahead, oversampling and the final filter. It drops from 121 samples
at 88,199 Hz to 110 at 88,200 Hz when the oversampling factor changes.

## Original Plus designs

**TexturePhase and TextureKalman** started as a comparison of two ways
to separate a pitched sound from noise. They share the [windowing and
gain stages](texture/src/lib.rs) and the same attack detector.
[TexturePhase](texture/src/detector.rs) measures phase continuity.
TextureKalman updates a complex prediction and its uncertainty. Both
use the estimate to set gains on the input spectrum. Chris’s
[Kalman](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/Airwindopedia.txt#L3502-L3532)
and [Stonefire](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/Airwindopedia.txt#L5837-L5845)
provide the C++ [listening references](listening/README.md). Both
Texture detectors were written for Plus.

**SpectralRuin** grew out of a question raised by
[Meltdown](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/Airwindopedia.txt#L4127-L4143).
Can a spectral effect return the current sample without adding delay?
[Meltdown scans the host buffer](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/plugins/LinuxVST/src/Meltdown/MeltdownProc.cpp#L12-L56)
for peaks before processing. [SpectralRuin](plugins/spectral_ruin/src/lib.rs)
uses only the current sample and its history. It distorts individual
Fourier bins and reconstructs the newest sample. The [v6 comparison](processors/examples/ruin_shape/README.md)
led to the [signed bass correction](plugins/spectral_ruin/src/restore.rs)
and adjustable upper-band linking in v7.

[Plus v8](https://github.com/robhanlon22/rsAirwindowsPlus/commit/728ec2355eaadd336656f864e0d5c76ecf60fefd)
introduced five more designs.

| Effect | What drives the processing |
| --- | --- |
| [Spit](plugins/spit/src/lib.rs) | A sudden rise in full-band or high-frequency power can trigger a short burst of saturation and folding. A new attack can extend it. |
| [Friction](plugins/friction/src/lib.rs) | The wet path subtracts the distortion of the sum from the sum of the two separately distorted signals. The same operation works on samples or Fourier coefficients. |
| [Beating](plugins/beating/src/lib.rs) | Changes in energy across overlapping bands drive the fold. Two close notes in one channel can supply the pulse. |
| [Fray](plugins/fray/src/lib.rs) | Two even waveshapers feed different short delays. Adding their difference with opposite signs on the two channels preserves the mono sum within rounding error. |
| [Afterimage](plugins/afterimage/src/lib.rs) | Spectral peaks tune a bank of resonators. Later sounds can excite those pitches even after the original audio has decayed. |

## SpectralRuin

At 48 kHz, Tune 187.5 Hz selects a 256-sample window. With Ruin and Restore at 0%, a full-scale 375 Hz cosine occupies two bins of magnitude 128; clipping each to 1 yields peak amplitude 1/128 after the window fills. A 468.75 Hz cosine spans 2.5 cycles and leaks across more bins, yielding a higher output. These are deterministic [offline reference tests](processors/tests/spectralruin.rs).

The [sliding DFT](native/sliding.rs) removes the oldest sample and adds the newest. The louder channel in each bin determines shared clip gain; reconstruction uses only the newest stereo frame. Running sums are periodically recalculated to limit numeric drift.

### Restoration

[Restoration](plugins/spectral_ruin/src/restore.rs) compares pre-Drive input with the crushed signal across seven bands. The two lowest bands, split at 110 and 300 Hz, fit a signed gain per stereo sample; negative gains invert both channels. This preserves low-frequency waveform polarity where the input and processed stereo images permit it. In the five upper bands, Link 0% uses independent power matching; Link 100% uses shared gain based on a 3 ms average of dry and wet power above 300 Hz. Default Link 36% blends the results. The low bands are independent of Link. Crossovers are capped at 45% of the sample rate. Restore blends crush and correction; Dry/Wet mixes dry audio last. No lookahead or added processing delay; output may exceed full scale.

### Window topology

Tune sets target bin spacing; window length is rounded to whole samples. Long windows use interleaved DFTs. At 48 kHz and Tune 46.875 Hz, two 512-sample DFTs process alternating frames. A topology change can change coloration and level. Tuning changes fill the new window before a 3 ms crossfade.

## Spit and Beating

[Spit](plugins/spit/src/lib.rs) compares short-term power with recent peaks in full-band and treble detectors. Either can trigger clipping and folding on both channels; subsequent transients renew the burst. Residue 0% returns to dry after Lifetime expires.

[Beating](plugins/beating/src/lib.rs) detects periodic power variation across 22 overlapping bands. Speed controls detector sensitivity to beat rate, not an independent oscillator. The [31-EDO reference test](plugins/beating/src/tests.rs) uses a 400 Hz tone and the next step to produce about 9 Hz beating. Separating the tones into independent channels removes the per-channel variation.

## Friction

At Inputs Left/Right, Dry/Wet 100% and Spectrum 0%, the input samples a and b are processed as f(a) + f(b) − f(a+b), with f(x) = x / sqrt(1+x²). Either input missing or a = −b gives zero. Equal inputs reinforce. In Spectrum 100%, use the same calculation on complex coefficients, with squared magnitude in the denominator. At 48 kHz and above, the sliding transform uses 128 samples; below 48 kHz, its length approximates 1/375 s. The forward and inverse transforms each divide by sqrt(window length). Output is the current sample; the residual overlap clears within one window of muting an input.

Both paths divide by sqrt(drive gain); the spectral path soft-saturates peaks above 0.8. Inputs Bands splits each channel into low-pass and residual components instead of using L/R as the two operands.

## Fray

Two even waveshapers generate even harmonics and intermodulation. Each is averaged over successive-sample intervals, then filtered and delayed differently. Their difference is added to L and subtracted from R, preserving the dry mono sum within rounding error. Subsequent asymmetric clipping can defeat that cancellation.

## Afterimage

The [pitch analyzer](plugins/afterimage/src/spectrum.rs) tunes up to eight resonators. At a 48 kHz project rate, the detector runs at 12 kHz with a 1,024-sample window and 128-sample hop. The audio path remains at 48 kHz and has no added latency, but pitch acquisition is not instantaneous.

Hold retains tuning while the reverb decays. Presets store the Hold switch, not learned pitches; loading a preset into a running instance can retain the previous tuning. When enabled on a new or reset instance, Hold captures the first pitched input. To reproduce a render, include the tuning signal and Hold change in the input/control sequence.

## Processor timing

| Effect | Tail or flush | Reported latency |
| --- | --- | --- |
| Spit, Beating | None after silent input | 0 |
| Friction | 200 ms | 0 |
| Fray | 800 ms | 0 |
| Afterimage | 14 s; Hold retains tuning beyond decay | 0 |
| SpectralRuin | Maximum transform window + 200 ms | 0 |
| TexturePhase, TextureKalman | Two windows | One window (1,024 samples at 48 kHz) |

Query configured latency with actual parameters; Madoggy oversampling changes latency (default 4×: 80 samples). See [Madoggy](#madoggy) and [Texture API](https://robhanlon22.github.io/rsAirwindows/api/airwindows_texture/).

## Offline renderer

[Example renderer](processors/examples/render.rs) accepts interleaved stereo little-endian f64 samples at 48 kHz, without a WAV header. Parameters are normalized values in descriptor order. It compensates reported latency and returns the input frame count; append silence to input for tails.

```sh
cargo run --locked --release -p airwindows-plus --example render -- Spit 0.9 0.5 0.5 0 1 < input.f64le > output.f64le
```

## Shared code

The [registry](processors/src/lib.rs) includes the same source files
as the standalone plug-ins. [Cargo.toml](Cargo.toml) pins the suite’s
DSP helpers, native adapters and validation tools to one revision.
Check that revision when investigating a change in a shared filter,
host parameter or sample-rate conversion.

The [Texture adapter](native/texture.rs) maps controls for both Texture
effects. [SpectralRuin and Friction share a sliding transform](native/sliding.rs)
but use different window lengths and nonlinearities.
[Friction and Afterimage share a peak curve](native/return_level.rs)
on synthesized returns. Test both callers when changing a shared stage.

## Checking a change

Compare a parent with the original C++ using the
[suite’s reference procedure](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/validation/README.md#fork-variants).
For the variant, compare the same input against its previous release
with matching controls, rate, seed where applicable and automation.
Align the renders by reported latency. Keep the results separate so
an intentional difference remains visible.

Start with the [focused checks](VALIDATION.md#local-checks). If a
variant changes deliberately, update the [manual’s comparison notes](docs/manual/differences.json)
and keep its existing provenance ID. See [Contributing](CONTRIBUTING.md)
for release and review steps.
