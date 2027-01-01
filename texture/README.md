# TexturePhase and TextureKalman

Which detector keeps a repeated note intact as you turn down the noise
around it? Start with TexturePhase. In the tests below it came closer to
the target on all 11 mixtures at the default **Memory** setting. The
difference was especially large on the rising sweep.

Turn the monitors down and try a piano chord with a cymbal behind it.
Use **Memory** 86.6 ms, **Body** +3.01 dB, **Attack** 0 dB and **Texture**
−3.01 dB. Put a meter just after the plug-in and trim the level to match
bypass. Switch to TextureKalman at the same settings. Listen for a change
in pitch as the chord fades, or little whistles in the cymbal tail.
Large cuts and solos can still sound watery.

Both are Plus designs. The [listening comparison](../listening/README.md)
also includes Chris Johnson’s original Kalman and Stonefire. The scores
here cover only the two Plus detectors, called Phase and Kalman below.

## Making the comparison

Run the tests and [comparison](examples/compare.rs) from the Plus root.
The example prints scores, transient measurements and timings. The last
command runs just the timing probe. For WAV files, use the listening
comparison above.

```sh
cargo test --locked -p airwindows-texture
cargo run --release --locked -p airwindows-texture --example compare
cargo run --release --locked -p airwindows-texture --example compare -- --timing-only
```

The [synthetic mixtures](examples/compare/signals.rs) give us a known
target. We label pitched sounds **Body**, short noise bursts **Attack**
and continuous independent noise **Texture**. A real instrument can have
all three. The pitched sound and continuous noise each have an RMS level
of 0.08 across both channels. Where present, the bursts have an RMS
level of 0.03.

We make the edit above on the separate parts, then mix them to get the
reference. The detectors have to make the same edit on the mixed audio.
The second task is a **Body** solo, with **Body** at 0 dB and the other
two parts muted.

The score in dB is `10 log10(dry squared error / processed squared error)`.
Both errors use the same reference. Positive scores mean the processor
got closer than dry. In the terminal, a positive `K-P` favors Kalman.
We use 48 kHz and compensate for the reported delay, with no fitted timing
or gain changes. We pool errors from both channels and three independent
noise seeds over the middle second of each two-second test.

## Results in dB

The first four mixtures were held out for the
[original v3 comparison](https://github.com/robhanlon22/rsAirwindowsPlus/blob/d146c8953cb0703ca0b1ae15ebf16b5d2ffab5e7/texture/README.md).
They use separate seeds and low-passed noise. We used them again while
developing v4, so they now measure regressions. The tables retain the
historical v3 edit scores. The example runs the v4 revision of Phase
and the unchanged Kalman detector. Both solo columns use these detectors.

| Original holdout | Edit Phase v3 | Edit Phase v4 | Edit Kalman | Body solo Phase | Body solo Kalman |
| --- | ---: | ---: | ---: | ---: | ---: |
| Repeated 726 Hz decays | 4.42 | 4.86 | 2.58 | 6.07 | 4.24 |
| Crossing sweeps | 2.40 | 2.35 | −0.70 | 5.22 | 2.13 |
| 2,137 and 4,274 Hz partials | 11.64 | 12.32 | 11.70 | 15.41 | 14.71 |
| Vibrato with changing depth | 7.48 | 8.29 | 5.28 | 11.24 | 8.17 |

On the crossing sweeps, the Kalman edit scored −0.70 dB. Leaving the
mixture dry came closer to the target. Phase improved most over v3 on
the rising sweep, but lost 0.51 dB on the dense mixture and 0.05 dB on
the crossing sweeps. These scores measure the error against our chosen
edit. Try the level-matched files to decide which sound you prefer.

| Development mixture | Edit Phase v3 | Edit Phase v4 | Edit Kalman | Body solo Phase | Body solo Kalman |
| --- | ---: | ---: | ---: | ---: | ---: |
| 443 Hz and white noise | 17.30 | 17.86 | 17.16 | 21.29 | 20.47 |
| 443 Hz and low-passed noise | 8.82 | 9.30 | 8.81 | 12.27 | 11.74 |
| Beating pair | 13.46 | 14.43 | 7.83 | 17.07 | 10.49 |
| Vibrato | 16.76 | 17.74 | 14.10 | 21.17 | 17.19 |
| Rising sweep | 7.06 | 9.96 | 0.90 | 12.95 | 3.78 |
| Steady tone and short bursts | 13.82 | 13.88 | 13.48 | 21.13 | 20.55 |
| Several moving tones, bursts and low-passed noise | 3.69 | 3.18 | 1.04 | 6.63 | 4.50 |

Shorter **Memory** helped both detectors on the dense mixture. Longer
averaging helped the steady tone. Each cell gives the edit scores for
Phase / Kalman.

| Development mixture | 20 ms | 86.6 ms | 300 ms |
| --- | ---: | ---: | ---: |
| Steady tone | 15.99 / 14.26 | 17.86 / 17.16 | 17.88 / 17.36 |
| Vibrato | 15.99 / 13.85 | 17.74 / 14.10 | 17.63 / 13.50 |
| Dense | 3.92 / 1.39 | 3.18 / 1.04 | 2.19 / 0.43 |

## Listening for artifacts

Listen for chirps in steady hiss and extra notes when nearby pitches beat
against each other. The [streaming tests](tests/stream.rs) stress Phase
at 48 kHz with **Memory** at 32 ms and linear gains of 2 for **Body**,
0.355 for **Attack** and 0.126 for **Texture**. That puts **Body** about
24 dB above **Texture**.

| Measurement | Phase v3 | Phase v4 |
| --- | ---: | ---: |
| Spectral concentration of independent stereo hiss | 4.33 | 2.13 |
| Spectral concentration of dual-mono hiss | 5.41 | 2.41 |
| Power outside three sustained tones, relative to those tones | 0.458% | 0.214% |

Concentration is mean squared bin power divided by the square of mean
bin power. White noise gives about 2. Narrow peaks raise the score.
The test uses bins 1 through 399 of the left channel. After 24 warmup
windows it averages the concentration over 48 Hann windows of 1,024
samples each. The three-tone test measures modulation products over an
integer number of periods in the final 8,192 samples.

These are measurements from the v3 and v4 comparison. The v4 output
attenuated both noise fixtures by more than 12 dB. The tests require
concentration below 2.8, power outside the tones below 0.32% of tone
power and at least 10 dB of noise attenuation. They do not score the
sound of an instrument.

## Inside the detectors

A shared onset detector gives **Attack** the first share of a rise in
energy. Predictability divides the rest between **Body** and **Texture**.
Both detectors apply one real gain per frequency bin to the original
left and right signals. The prediction itself never enters the output.
Changing only **Attack** gives identical audio on both paths.

[Phase](src/detector.rs) usually rotates the last stereo observation by
the recent phase advance. A sudden jump in level gets a smaller penalty
while errors in phase or stereo direction still count. Near DC and
Nyquist, the two rotations of a real tone overlap. One rotation can
mistake a sustained bass note for noise. In the two bins at each end,
Phase uses the real coefficient in `x[n] + x[n−2] = 2 cos(θ) x[n−1]`
once it has four previous observations above the noise floor.

Phase smooths the split over time and fits neighboring bins together
using their power and agreement. The fit spreads further through diffuse
sound or a group of partials. It protects isolated peaks by weakening
the link across a jump in power. This takes two linear passes and no
additional lookahead. Phase skips the fit when **Body** and **Texture**
have equal gains.

Kalman rotates its estimate for each channel and uses one error
covariance for both. It estimates measurement variance from previous
single-step errors. When prediction errors exceed the expected uncertainty,
it raises the process variance so the estimate can follow the change.
Overlapping windows correlate observations. The model uses a white-noise
calibration for that overlap, so its predictability score is approximate.

The [streaming engine](src/lib.rs) uses periodic Hann windows with 75%
overlap. It averages controls over each hop and adds the spectral gain
change to the delayed dry signal. At steady neutral gains the output
matches the delayed input exactly. At 48, 96 and 192 kHz the delay is
1,024, 2,048 and 4,096 samples respectively, all about 21.3 ms. After a
stop, allow up to one more window for edited audio to finish. Flush two
windows with silence in an offline render and remove the reported delay
before comparing.

## Limits

In the 48 kHz edit test, an isolated unit impulse produced less than
7 × 10⁻¹⁸ outside its aligned sample in both renders. Abruptly stopping
a full-scale 443 Hz sine left a peak after the aligned cut of −17.23 dBFS
with Phase and −13.95 dBFS with Kalman. Both still had samples above
−60 dBFS about 13 ms later. Listen for this smearing on hard edits.

The timing probe alternates nine warmed trials per detector and input
using 64-frame blocks. It takes the median time separately for blocks
with and without an FFT, then weights the two by their frequency. It
reports the median across trials for that figure and for the 95th
percentile of FFT blocks. It also reports the worst time and total
missed deadlines across all trials. Setup and signal generation are
outside the timer.

We alternated v3 and v4 release builds on a shared Linux AMD EPYC 9V74
machine with Rust 1.101. The table gives the median of three runs per
build on the dense input, in nanoseconds per stereo frame. **Body** and
**Texture** had different gains. The last column uses the v4 build.

| Rate | Phase v3 | Phase v4 | Kalman |
| --- | ---: | ---: | ---: |
| 48 kHz | 70.6 | 96.7 | 87.9 |
| 96 kHz | 72.9 | 99.9 | 92.0 |
| 192 kHz | 76.5 | 106.8 | 95.2 |

Phase took 37–40% longer than v3 in these runs. Both detectors missed
deadlines on this host. At 192 kHz the 64-frame budget is 333 µs. For
blocks with an FFT, the median of the three 95th percentiles was 504 µs
for Phase v4 and 406 µs for Kalman. Repeat the probe on the intended
host before choosing a buffer size.

The v4 bass tracking can put more rumble into **Body**. Check it in
context before boosting. The frequency fit and edge predictors added
about 48 KiB per instance. Neutral playback, **Attack**-only edits,
latency and control mappings stayed the same. Earlier Phase sessions
with different **Body** and **Texture** gains pick up the v4 sound.

The [streaming tests](tests/stream.rs) check allocation-free rendering,
reset and rate changes, matched timing, reconstruction from the three
solos, stereo routing and mid/side equivalence, level tracking, silence
recovery and detector behavior.
