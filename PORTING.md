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
