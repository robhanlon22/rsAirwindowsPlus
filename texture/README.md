# TexturePhase and TextureKalman

**Start with Phase.** In the controlled edit below it followed changes in
pitch and level more accurately. Kalman recovered steady high partials
slightly better, at a higher processing cost. Keep both available for
listening. A lower error on a synthetic mixture cannot establish a musical
preference.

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

The four held-out cases use fresh noise seeds and low-passed noise. They were
scored after the detector design was fixed. The example prints the differences
for each seed. The small Kalman lead on the two high partials ranged from 0.04
to 0.07 dB across the three seeds.

| Held-out mixture | Edit Phase | Edit Kalman | Body solo Phase | Body solo Kalman |
| --- | ---: | ---: | ---: | ---: |
| Repeated 726 Hz decays | 4.42 | 2.58 | 5.70 | 4.24 |
| Crossing sweeps | 2.40 | −0.70 | 5.24 | 2.13 |
| 2,137 and 4,274 Hz partials | 11.64 | 11.70 | 14.69 | 14.71 |
| Vibrato with changing depth | 7.48 | 5.28 | 10.41 | 8.17 |

The development cases exposed a problem with the first Kalman model.
During pitch changes, its prediction fell behind and it treated the mismatch
as noise. Estimating a separate drift variance improved tracking. The shorter
Phase predictor still handled the moving tones better.

| Development mixture | Edit Phase | Edit Kalman | Body solo Phase | Body solo Kalman |
| --- | ---: | ---: | ---: | ---: |
| 443 Hz and white noise | 17.30 | 17.16 | 20.73 | 20.47 |
| 443 Hz and low-passed noise | 8.82 | 8.81 | 11.75 | 11.74 |
| Beating pair | 13.46 | 7.83 | 16.12 | 10.49 |
| Vibrato | 16.76 | 14.10 | 20.13 | 17.19 |
| Rising sweep | 7.06 | 0.90 | 9.97 | 3.78 |
| Steady tone and short bursts | 13.82 | 13.48 | 20.66 | 20.55 |
| Several moving tones, bursts and low-passed noise | 3.69 | 1.04 | 7.16 | 4.50 |

Memory changes the tradeoff. Each cell shows edit scores for Phase / Kalman.
The longer setting helped the stationary tone while the dense mixture
benefited from shorter averaging.

| Development mixture | 20 ms | 86.6 ms | 300 ms |
| --- | ---: | ---: | ---: |
| Steady tone | 14.83 / 14.26 | 17.30 / 17.16 | 17.40 / 17.36 |
| Vibrato | 14.53 / 13.85 | 16.76 / 14.10 | 16.51 / 13.50 |
| Dense | 4.11 / 1.39 | 3.69 / 1.04 | 2.67 / 0.43 |

## Inside the detectors

Both paths estimate phase advance from the preceding stereo cross spectra.
Phase rotates the last observation. Kalman rotates its estimate, propagates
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
was more revealing. The peak after the aligned cut was −15.16 dBFS with
Phase and −13.95 dBFS with Kalman. Both still had samples above −60 dBFS
about 13 ms after the cut. Listen for this smearing on hard edits.

The timing probe alternates nine warmed trials per detector and input,
using 64-frame blocks. It takes the median block time separately for blocks
with and without an FFT, then weights the two by their frequency. It also
reports the 95th percentile of FFT blocks, the overall wall-clock peak
and every missed deadline. Setup and signal generation are outside the timer.

One release build on a shared Linux AMD EPYC 9V74 machine with Rust 1.101
gave these typical costs in nanoseconds per stereo frame for the dense case.

| Rate | Phase | Kalman |
| --- | ---: | ---: |
| 48 kHz | 98.6 | 127.1 |
| 96 kHz | 98.2 | 130.5 |
| 192 kHz | 103.1 | 135.7 |

Kalman took roughly 30% longer in this run. Both paths missed some
deadlines under concurrent build load. At 192 kHz each 64-frame block
has just 333 µs. An FFT runs in one of every sixteen blocks at that rate,
so typical cost alone is insufficient to predict dropouts. Repeat the
timing probe on the intended host before choosing a buffer size.

The [streaming tests](tests/stream.rs) check allocation-free rendering,
reset and rate changes, matched timing, reconstruction from the three
solos, stereo routing and mid/side equivalence, level tracking, silence
recovery and detector behavior.
