# rsAirwindowsPlus for developers

To process a stereo buffer, start with the
[Plus processor API](https://robhanlon22.github.io/rsAirwindows/api/airwindows_plus/).
The example uses Spit. If you’re checking a render, look up the
[delay and tail](#timing) or [run the reference tests](#local-checks).

<h2 id="rust">Use an effect in Rust</h2>

Add the `airwindows-plus` crate from the [Plus source](https://github.com/robhanlon22/rsAirwindowsPlus)
to your project. It uses the same
[processor types](https://robhanlon22.github.io/rsAirwindows/api/airwindows_dsp/direct/)
as the individual Airwindows ports.

1. Call [find](https://robhanlon22.github.io/rsAirwindows/api/airwindows_plus/fn.find.html)
   with `"Spit"` or `"rsSpit"`. Save the descriptor key to recall the
   effect. The position in a list can change when you combine catalogs.
2. Call `prepare` outside the audio callback. Use `Mode::Plugin` to
   follow the plug-in’s double-precision processing or `Mode::Clean`
   for frame-by-frame control. Check `entry.rates(mode)` before picking
   a sample rate. Both modes support 48 kHz.
3. Pass one value from 0 to 1 per control, in descriptor order. For
   Spit, `[0.9, 0.5, 0.5, 0.0, 1.0]` means **Drive** 90%, **Lifetime**
   12 ms, **Sensitivity** 50%, **Residue** 0% and **Dry/Wet** 100%.
4. Pass the left and right buffers to `process`. Keep the same processor
   between calls. Resetting it clears the sound history, including any
   tuning that Afterimage learned.

Enable the `manual` feature for the listening guides that Consolidated
shows offline. To trace a variant back to the Airwindows implementation,
see the [porting notes](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/PORTING.md).

<h3 id="render">Render a snare hit from the command line</h3>

The [render example](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/processors/examples/render.rs)
reads and writes raw stereo samples at 48 kHz. Use interleaved
little-endian 64-bit floats, left then right, with no WAV header.
With a file called `snare.f64le` in the Plus source folder, run this
in a POSIX shell.

```sh
cargo run --locked --release -p airwindows-plus --example render -- Spit 0.9 0.5 0.5 0 1 < snare.f64le > spit.f64le
```

The example uses the native plug-in descriptor. It compensates for
latency and writes exactly as many frames as it reads. To include a
reverb tail, add silence to the end of the **input** file.

<h2 id="signal-path">Why two notes clip so differently</h2>

Run this test offline with monitoring off. At 48 kHz, send a
full-scale cosine at 375 Hz through
[SpectralRuin](https://robhanlon22.github.io/rsAirwindows/plugins/spectralruin/).
Set **Restore** to 0% and leave the other controls at their defaults.
Measure the peak immediately after the effect. Once the first 256
samples have passed, it’s 1/128. Repeat at 468.75 Hz and much more
of the tone comes through.

1. **Tune** starts at 187.5 Hz. The
   [processor](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/plugins/spectral_ruin/src/lib.rs)
   divides 48,000 by 187.5 to get a window of 256 samples. It includes
   the sample you just handed it.
2. At 375 Hz exactly two cycles fit. The
   [Fourier transform](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/native/sliding.rs)
   puts the tone in a pair of bins, each with magnitude 128. At
   **Ruin** 0%, the clipper reduces each magnitude to 1. The inverse
   divides their sum by 256.
3. At 468.75 Hz the window holds two and a half cycles. The ends
   don’t meet. The tone spreads across many bins and each gets its
   own turn at the same ceiling.

The louder channel in each bin sets the gain for both. The processor
reconstructs just the current stereo frame. It updates the transform
by subtracting the oldest frame and adding the newest one. Each turn
through the buffer it replaces those running sums with fresh ones to
limit rounding error.

<h2 id="restore">How the kick gets its pitch back</h2>

With **Restore** at 0%, high **Drive** and **Ruin** settings can turn
a kick into a burst of noise. Matching its level brings back the
attack, but the note can still be missing. To hear the difference,
[try the drum loop](https://robhanlon22.github.io/rsAirwindows/plus/#crush)
at a low monitoring level.

The [restoration stage](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/plugins/spectral_ruin/src/restore.rs)
compares the input before **Drive** with the crushed signal in seven
bands. In the two lowest bands, split at 110 and 300 Hz, it fits a
gain to each stereo sample. A negative gain flips both channels
together. That lets a bass note follow the peaks and troughs of the
original waveform. If the wet and dry signals have very different
stereo images, the note can still fall away.

With **Link** at 0%, each of the five upper bands follows the level
of the corresponding input band. At 100% they share one gain based
on a 3 ms average of the dry and wet power above 300 Hz. The default
36% blends the two corrected signals.
The two bass bands get the same treatment at every **Link** setting.
At low sample rates, the processor caps each crossover at 45% of the
rate. Some high bands then have zero width.

**Restore** blends from the original crush at 0% to full correction
at 100%. **Dry/Wet** mixes in the dry signal last. The filters have
a short decay and add no lookahead or processing delay. Leave headroom for the combined peaks.

<h2 id="tuning">What changes with the project rate</h2>

**Tune** sets a target spacing. The window has to fit a whole number
of samples. Long windows can use several transforms in turn to keep
the work per frame down. At 48 kHz and 46.875 Hz, one transform takes
the even samples and another takes the odd ones. Each holds 512
samples. Every input frame contributes to the output at its own time.

This changes which high frequencies fall into the same band. You can
hear a change in tone and level when the number of transforms changes.
On a **Tune** move, the new window fills before a 3 ms crossfade.

Turn down your monitors before trying either setting below.
For the [original driven sound](https://robhanlon22.github.io/rsAirwindows/plus/#crush),
use a 48 kHz project and normalized controls `[1, 0.5, 0, 1, 0, 0.36]`.
That uses one 256-sample transform. For full **Ruin** with the kick
restored, try `[1, 0.5, 1, 1, 1, 0.36]`. The order is **Drive**,
**Tune**, **Ruin**, **Dry/Wet**, **Restore**, **Link**.

<h2 id="attacks">What triggers Spit and Beating?</h2>

[Spit](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/plugins/spit/src/lib.rs)
compares a short average of the signal’s power with recent peaks.
It does this twice, once across the full signal and once for the
treble. Either detector can start distortion on both channels. A
second hit can renew it before **Lifetime** runs out. At 0% **Residue**,
the processor returns to dry audio once the burst ends.

[Beating](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/plugins/beating/src/lib.rs)
looks for repeated rises and falls in power across 22 overlapping
bands. **Speed** sets the rate the detector responds to most strongly.
The input sets the actual pulse. For example, the
[31-step tuning test](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/plugins/beating/src/tests.rs)
mixes a 400 Hz tone with a second tone one step above it in 31 equal
divisions of the octave. The distortion pulses about nine times a
second, the difference between the two frequencies. Give each speaker
one tone in isolation and the power in each channel stays steady.

<h2 id="friction">What survives when you mute one input?</h2>

At 100% **Dry/Wet** with **Inputs** on **Left/Right**, Friction
returns the same interaction signal to both outputs. At 0% **Spectrum**,
call the driven samples `a` and `b`. For `f(x) = x / sqrt(1 + x²)`,
the return before level compensation is `f(a) + f(b) − f(a + b)`.
This polarity reinforces two identical signals. A missing input or
two equal and opposite inputs give silence. When the parts overlap,
the return can contain their original pitches too.

At 100% **Spectrum**, apply the same calculation to each complex
Fourier coefficient, using squared magnitude in the denominator.
The [sliding transform](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/native/sliding.rs)
works on the last 128 samples at 48 kHz and above. At lower rates
the window follows the nearest whole number of samples to 1/375 s.
The forward and inverse transforms each divide by the square root
of the window length. You hear the current sample straight away.
After muting one send, allow one window for the last overlap to pass.

Both paths divide the result by the square root of the drive gain.
The spectral path softens peaks above 0.8. With **Inputs** on **Bands**,
each channel supplies both parts from a low-pass filter and the
difference between its input and output.

<h2 id="fray">Why the added width disappears in mono</h2>

[Fray](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/plugins/fray/src/lib.rs)
uses two even curves. A steady sine gives even harmonics in the
return. A chord can also generate sum and difference tones.
The processor averages each curve over the interval between successive
samples, then filters and delays the two returns differently.
It adds their difference to the left channel and subtracts it from
the right. The sum is unchanged within rounding error. Leave headroom
after Fray so clipping on one channel doesn’t spoil the cancellation.

<h2 id="memory">What does Afterimage remember?</h2>

[Afterimage](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/plugins/afterimage/src/lib.rs)
uses a [separate analysis path](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/plugins/afterimage/src/spectrum.rs)
to tune up to eight resonators. At 48 kHz the detector works at
12 kHz, checking 1,024 samples every 128 samples. The reverb still
processes the input at 48 kHz. A pitch can take time to register
even though the audio path adds no delay.

**Hold** preserves the tuning. The sound keeps decaying, so another
hit can excite the same pitches after a long silence. A preset saves
the **Hold** switch. The pitches live in the processor, so changing
presets on a running instance can leave the old tuning in place.
On a new instance or after a reset, **Hold** set to **On** captures
the first pitched sound. To reproduce a take, include the
[chord and the switch to Hold](https://robhanlon22.github.io/rsAirwindows/plus/#hold)
at the start of the render.

<h2 id="timing">How long does each effect keep playing?</h2>

Spit and Beating produce no audio once their inputs go silent.
Friction allows 200 ms for the crossover and transform to clear.
Fray allows 800 ms for the repeats. Afterimage stops ringing after
14 s of silence. **Hold** can keep the tuning beyond that point
until you release it or reset the processor. All five report zero
latency. Use the tail length when rendering offline.

SpectralRuin also reports zero latency. Allow for the longest transform
window plus 200 ms of filter decay. TexturePhase and TextureKalman both
delay the output by one window. At 48 kHz that’s 1,024 samples. The
[Texture API](https://robhanlon22.github.io/rsAirwindows/api/airwindows_texture/)
shows how to flush the last two windows and remove the initial delay.

For a parallel track, check `entry.configured_latency_frames` with
the actual controls. Stop playback before changing Madoggy’s
**Oversampling**. The default **4×** adds 80 samples. See the
[variant timings](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/PORTING.md#madoggy)
for the other settings.

<h2 id="local-checks">Check a change</h2>

Follow the [build instructions](https://robhanlon22.github.io/rsAirwindows/plus/#download).
From the Plus source folder, run the
[SpectralRuin tests](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/processors/tests/spectralruin.rs).
They compare the sliding transform with a fresh calculation, check the
two notes above, and verify that changing future samples leaves the
output so far untouched. The
[restoration tests](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/processors/tests/restoration.rs)
check the sound against the v6 example and follow the gain changes
as you turn **Restore** and **Link**.

```sh
cargo test --locked -p airwindows-plus --test spectralruin --test restoration
```

The [catalog tests](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/processors/tests/catalog.rs)
check the combined directory, names and control settings. The
[exporter](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/processors/examples/export_catalog.rs)
prints the same eleven entries used to build the effect pages.

```sh
cargo test --locked -p airwindows-plus --features manual --test catalog --example export_catalog
cargo run --locked --quiet -p airwindows-plus --features manual --example export_catalog
```

For changes to the other processors, see the
[validation results](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/VALIDATION.md)
and the [Texture comparison](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/texture/README.md).
To check the workspace and load the native plug-ins without installing
them, use a fresh output folder.

```sh
cargo xtask check
cargo xtask test
cargo xtask package all --out target/staged
cargo xtask verify all --out target/staged
```
