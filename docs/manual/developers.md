# rsAirwindowsPlus for developers

The [Plus processor API](https://robhanlon22.github.io/rsAirwindows/api/airwindows_plus/)
lets you run the eleven effects on audio buffers in Rust. They use the same
[processor types](https://robhanlon22.github.io/rsAirwindows/api/airwindows_dsp/direct/)
as the individual Airwindows ports.

<h2 id="signal-path">Why two notes clip so differently</h2>

Keep your monitors down for this test. Turn **Restore** down to 0% in
[SpectralRuin](https://robhanlon22.github.io/rsAirwindows/plugins/spectralruin/)
and leave the other controls at their defaults. At 48 kHz, feed it
a full-scale cosine at 375 Hz. After the first 256 samples, its peak
amplitude has fallen to 1/128. Change the frequency to 468.75 Hz and
much more of the sound comes through. You can check this offline
without playing either tone.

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

On a drum loop, turn **Drive** and **Ruin** all the way up. The kick
can turn into a burst of noise. Following the input level can put the
attack back in the right place and still leave you without a note.

The [restoration stage](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/plugins/spectral_ruin/src/restore.rs)
compares the input before **Drive** with the crushed signal in seven
bands. In the two lowest bands, split at 110 and 300 Hz, it fits a
gain to each stereo sample. A negative gain flips both channels
together. That lets a bass note follow the peaks and troughs of the
original waveform. If the wet and dry signals have very different
stereo images, the note can still fall away.

With **Link** at 0%, each of the five upper bands follows the level
of the corresponding input band.
At 100% they share one gain based on a 3 ms average of the dry and wet
power above 300 Hz. The default 36% blends the two corrections. The
bass uses the same settings throughout. **Restore** blends from the
original crush at 0% to full correction at 100%. **Dry/Wet** mixes
in the dry signal last. The filters have a short decay and add no
lookahead or processing delay. Leave headroom for the combined peaks.

<h2 id="tuning">What changes with the project rate</h2>

**Tune** sets a target spacing. The window has to fit a whole number
of samples. Long windows can use several transforms in turn to keep
the work per frame down. At 48 kHz and 46.875 Hz, one transform takes
the even samples and another takes the odd ones. Each holds 512
samples. Every input frame contributes to the output at its own time.

This changes which high frequencies fall into the same band. You can
hear a change in tone and level when the number of transforms changes.
On a **Tune** move, the new window fills before a 3 ms crossfade.
For the [original driven sound](https://robhanlon22.github.io/rsAirwindows/plus/#crush),
use a 48 kHz project and normalized controls `[1, 0.5, 0, 1, 0, 0.36]`.
That uses one 256-sample transform. For full **Ruin** with the kick
restored, try `[1, 0.5, 1, 1, 1, 0.36]`. The order is **Drive**,
**Tune**, **Ruin**, **Dry/Wet**, **Restore**, **Link**.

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

<h2 id="timing">How long does each effect keep playing?</h2>

Spit and Beating produce no audio once their inputs go silent.
Friction allows 200 ms for the crossover and transform to clear.
Fray allows 800 ms for the repeats. Afterimage stops ringing after
14 s of silence. **Hold** can keep the tuning beyond that point
until you release it or reset the processor. All five report zero
latency. Use the tail length when rendering offline.

<h2 id="rust">Use an effect in Rust</h2>

Look up the effect with
[find](https://robhanlon22.github.io/rsAirwindows/api/airwindows_plus/fn.find.html).
Prepare one processor per instance before playback and keep it between
buffers. Use the descriptor key to save the selection. Check the
configured latency before mixing in a parallel signal. Madoggy’s
**Oversampling** setting can change that delay.

The [render example](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/processors/examples/render.rs)
shows how to set the controls and process stereo audio. Enable the
`manual` feature to use the same listening notes as Consolidated.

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

For changes to the other processors, see the
[variant checks](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/VALIDATION.md)
and the [Texture comparison](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/texture/README.md).
To check the workspace and load the native plug-ins without installing
them, use a fresh output folder.

```sh
cargo xtask check
cargo xtask test
cargo xtask package all --out target/staged
cargo xtask verify all --out target/staged
```
