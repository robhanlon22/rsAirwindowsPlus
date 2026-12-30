# TexturePhase and TextureKalman

**Start with Phase.** It followed moving pitches and repeated notes more
closely in the controlled edits below. The v4 detector also reduces the
little moving whistles that can appear when Body is much louder than
Texture. Try a cymbal tail first. Very large cuts and solos can still
sound watery, especially on overlapping notes and bow changes.

## Making the comparison

Run these commands from the workspace root.

```sh
cargo test --locked -p airwindows-texture
cargo run --release --locked -p airwindows-texture --example compare
cargo run --release --locked -p airwindows-texture --example compare -- --timing-only
```

The [experiment](examples/compare.rs) mixes [known stereo signals](examples/compare/signals.rs).
It assigns the pitched component to Body, short noise bursts to Attack and
continuous independent noise to Texture. These are test labels. For example,
an actual cymbal can have both a sustained pitch and a noisy attack.

Both processors hear the same mixture. The reference applies **+3.01 dB to
Body, 0 dB to Attack and −3.01 dB to Texture** before mixing. Each processor
tries to make that edit after mixing. The example also checks a Body solo.
The pitched component and continuous noise each have RMS 0.08 across both
channels. Where present, bursts have RMS 0.03.

The score is `10 log10(dry squared error / processed squared error)`, relative
to the ideal edit. Positive scores mean the edit got closer to the reference.
All renders use 48 kHz, the declared delay and the same gains, with no fitted
time shifts or level adjustments. We pool both channels and three independent
noise seeds over the middle second of each two-second test. Memory starts at
the center setting, 86.6 ms.

## Results in dB

The four mixtures in the first table were held out for the
[original v3 comparison](https://github.com/robhanlon22/rsAirwindowsPlus/blob/d146c8953cb0703ca0b1ae15ebf16b5d2ffab5e7/texture/README.md).
They use separate seeds and low-passed noise. We used them again while
developing v4, so they now measure regressions. Both tables keep the v3
edit score for comparison. The two solo columns use the current detectors.
Kalman is unchanged.

| Original holdout | Edit Phase v3 | Edit Phase v4 | Edit Kalman | Body solo Phase | Body solo Kalman |
| --- | ---: | ---: | ---: | ---: | ---: |
| Repeated 726 Hz decays | 4.42 | 4.86 | 2.58 | 6.07 | 4.24 |
| Crossing sweeps | 2.40 | 2.35 | −0.70 | 5.22 | 2.13 |
| 2,137 and 4,274 Hz partials | 11.64 | 12.32 | 11.70 | 15.41 | 14.71 |
| Vibrato with changing depth | 7.48 | 8.29 | 5.28 | 11.24 | 8.17 |

Phase improved most on the rising sweep. The wider smoothing also has a
cost. The dense edit lost 0.51 dB relative to v3, and the crossing sweeps
lost 0.05 dB. The scores measure error relative to a known edit. Musical
preference still needs a level-matched listening comparison.

| Development mixture | Edit Phase v3 | Edit Phase v4 | Edit Kalman | Body solo Phase | Body solo Kalman |
| --- | ---: | ---: | ---: | ---: | ---: |
| 443 Hz and white noise | 17.30 | 17.86 | 17.16 | 21.29 | 20.47 |
| 443 Hz and low-passed noise | 8.82 | 9.30 | 8.81 | 12.27 | 11.74 |
| Beating pair | 13.46 | 14.43 | 7.83 | 17.07 | 10.49 |
| Vibrato | 16.76 | 17.74 | 14.10 | 21.17 | 17.19 |
| Rising sweep | 7.06 | 9.96 | 0.90 | 12.95 | 3.78 |
| Steady tone and short bursts | 13.82 | 13.88 | 13.48 | 21.13 | 20.55 |
| Several moving tones, bursts and low-passed noise | 3.69 | 3.18 | 1.04 | 6.63 | 4.50 |

Memory changes the tradeoff. Each cell shows edit scores for Phase / Kalman.
The longer setting helped the stationary tone while the dense mixture
benefited from shorter averaging.

| Development mixture | 20 ms | 86.6 ms | 300 ms |
| --- | ---: | ---: | ---: |
| Steady tone | 15.99 / 14.26 | 17.86 / 17.16 | 17.88 / 17.36 |
| Vibrato | 15.99 / 13.85 | 17.74 / 14.10 | 17.63 / 13.50 |
| Dense | 3.92 / 1.39 | 3.18 / 1.04 | 2.19 / 0.43 |

## Listening for artifacts

The [streaming tests](tests/stream.rs) stress Phase at 48 kHz and 32 ms
Memory with linear Body, Attack and Texture gains of 2, 0.355 and 0.126.
This gives about 24 dB of contrast. Listen for chirps in steady hiss and
for extra notes when closely spaced tones beat against each other.

| Measurement | Phase v3 | Phase v4 |
| --- | ---: | ---: |
| Spectral concentration of independent stereo hiss | 4.33 | 2.13 |
| Spectral concentration of dual-mono hiss | 5.41 | 2.41 |
| Power outside three sustained tones, relative to those tones | 0.458% | 0.214% |

Concentration is mean squared bin power divided by the square of mean
bin power. White noise gives about 2. Spurious narrow peaks raise the
score. The v4 output still attenuates both noise fixtures by more than
12 dB. The three-tone test measures modulation products over an integer
number of periods. Neither test scores the sound of an instrument.

## Inside the detectors

Phase normally rotates the previous stereo observation by the recent
phase advance. Near DC and Nyquist the two rotations of a real tone
overlap. A single rotation there can mistake a sustained bass note for
noise. In the two bins at each end, Phase learns the real coefficient
in `x[n] + x[n−2] = 2 cos(θ) x[n−1]` after a full window of history.
In the interior, a sudden increase in level gets a smaller penalty while
errors of phase and stereo direction still count.

Phase smooths the split over time and fits neighboring bins together
using their power and agreement. The fit spreads further through diffuse
sound or a group of partials. It protects isolated peaks by weakening
the link across a jump in power. This takes two linear passes and no
additional lookahead.

Kalman rotates its estimate, propagates
the scalar error covariance and updates the complex state using the new
observation. It uses previous single-step errors to estimate measurement
variance. When the innovation power exceeds the predicted uncertainty it
raises process variance to follow the change. Overlapping windows correlate
observations. The [model](src/detector.rs) uses a white-noise calibration
for that overlap, so its predictability score is an approximation.

A shared onset detector measures local energy increases and assigns the
Attack share first. Predictability splits the rest between Body and Texture.
Both detectors apply a single real gain to both input channels in each bin.
The prediction never enters the output directly. Changing only Attack gives
identical audio on both paths.

The [streaming engine](src/lib.rs) uses periodic Hann windows with 75% overlap.
It averages controls over each hop and adds the spectral gain change to the
delayed dry signal. Neutral gains reproduce the delayed input exactly. At
48, 96 and 192 kHz the delay is 1,024, 2,048 and 4,096 samples respectively,
all about 21.3 ms. After a stop, allow up to one further window for edited
audio to finish. Flush two windows in an offline render and remove the
reported latency before comparing.

## Limits

An isolated unit impulse produced less than 7 × 10⁻¹⁸ outside its aligned
sample in both edited renders. Abruptly stopping a full-scale 443 Hz sine
was more revealing. The peak after the aligned cut was −17.23 dBFS with
Phase and −13.95 dBFS with Kalman. Both still had samples above −60 dBFS
about 13 ms after the cut. Listen for this smearing on hard edits.

The timing probe alternates nine warmed trials per detector and input,
using 64-frame blocks. It takes the median block time separately for blocks
with and without an FFT, then weights the two by their frequency. It also
reports the 95th percentile of FFT blocks, the overall wall-clock peak
and every missed deadline. Setup and signal generation are outside the timer.

We alternated v3 and v4 release builds on a shared Linux AMD EPYC 9V74
machine with Rust 1.101. The table reports the median of three runs per
build on the dense input, in nanoseconds per stereo frame. Body and Texture
had different gains. The last column uses the v4 build.

| Rate | Phase v3 | Phase v4 | Kalman |
| --- | ---: | ---: | ---: |
| 48 kHz | 70.6 | 96.7 | 87.9 |
| 96 kHz | 72.9 | 99.9 | 92.0 |
| 192 kHz | 76.5 | 106.8 | 95.2 |

Phase took 37–40% longer than v3 in these runs. It skips the frequency fit
when Body and Texture have equal gains. Both detectors missed deadlines
on this host. At 192 kHz the 64-frame budget is 333 µs. For blocks with
an FFT, the median of the three 95th percentiles was 504 µs for Phase v4
and 406 µs for Kalman. Repeat the probe on the intended host before choosing
a buffer size.

The new bass tracking can put more low-frequency rumble into Body.
Check the result in context before boosting it. The extra storage for the
frequency fit and the edge predictors is about 48 KiB per instance.
Neutral playback, Attack-only edits, latency and control mappings are
unchanged. Saved sessions with different Body and Texture gains will
pick up the new sound.

The [streaming tests](tests/stream.rs) check allocation-free rendering,
reset and rate changes, matched timing, reconstruction from the three
solos, stereo routing and mid/side equivalence, level tracking, silence
recovery and detector behavior.
