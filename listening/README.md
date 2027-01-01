# Listen to the texture detectors

Which detector keeps the pitch of a fading chord when you turn down the
noise around it? Start with the monitors low. Line up `Dry.wav`,
`body-TexturePhase.wav` and `body-TextureKalman.wav` on separate stereo
tracks at the same sample. Turn off processing, normalization and time
stretching. Solo one track at a time. Hide the names and switch during the
decay. Listen for a note that disappears early or a whistle that follows it.

Try `edge-TexturePhase.wav` and `edge-TextureKalman.wav` next. Can you
pick out the first stroke after a pause, or a cymbal behind a kick?
Keep the edit the same when comparing detectors.

## What you hear

Each excerpt has 11 WAV files. The two Plus processors share their windows,
latency, onset detector, **Memory** (86.6 ms) and **Attack** (0 dB).
They differ in how they split the rest of the sound between **Body** and
**Texture**. TextureKalman is a separate design from Chris Johnson’s
Kalman. The [controlled tests](../texture/README.md) compare the two
Plus detectors against a known edit.

The other three takes per edit use Chris’s unmodified C++ processors.
`KalmanSubtle` is a milder setting of Kalman. Chris suggests starting
[near the dry midpoint](https://github.com/robhanlon22/rsAirwindows/blob/d4ae1b4c5171d479419a2055ab4f54b5983ccbc4/Airwindopedia.txt#L3520-L3532).
Above 0.5, **Inv/Wet** fades from dry toward the filtered signal. Below
0.5 it subtracts the filtered signal from dry.

| File suffix | Body edit | Edge edit |
| --- | --- | --- |
| KalmanSubtle | **Kalman** 0.70, **Inv/Wet** 0.56 | **Kalman** 0.70, **Inv/Wet** 0.44 |
| Kalman | **Kalman** 0.70, **Inv/Wet** 0.75 | **Kalman** 0.70, **Inv/Wet** 0.25 |
| Stonefire | **Air** 0.22940, **Stone** 0.59460 | **Air** 0.54475, **Stone** 0.22940 |
| TexturePhase | **Body** +3.01 dB, **Texture** −3.01 dB | **Body** −3.01 dB, **Texture** +3.01 dB |
| TextureKalman | Same as TexturePhase | Same as TexturePhase |

These are our settings. The C++ values are normalized from 0 to 1.
Stonefire keeps **Fire** at 0.50 and **Range** at 0.70. Its **Stone** and
**Air** positions give about 3.01 dB of boost or cut at 48 kHz. The
processors aim for a similar change but can sound quite different,
especially on bass.

## Reproduce

Use little-endian Linux, Python 3.11+, NumPy, FFmpeg, a C++20 compiler
and the workspace Rust toolchain. Place clones of
[rsAirwindows](https://github.com/robhanlon22/rsAirwindows) and
[Airwindows](https://github.com/airwindows/airwindows) next to this checkout.
Both clones need the commits named below. The [reference host](reference.cpp)
uses the suite’s SDK shim and the original Linux VST sources in a
separate worktree.

Run from the Plus root with a new worktree path and output directory.
Substitute files with distinct names before the extension, ignoring case.
Each needs at least a second of audio with measurable loudness.

```sh
mkdir -p target/listening
git -C ../airwindows worktree add --detach ../airwindows-listening 2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89
git -C ../rsAirwindows show 6da85f225110ce2d00a058fedb3419006828b638:validation/reference.hpp > target/listening/reference.hpp
c++ -std=c++20 -O2 -Wno-multichar -Itarget/listening -I../airwindows-listening/plugins/LinuxVST/src listening/reference.cpp -o target/listening/Kalman
c++ -std=c++20 -O2 -Wno-multichar -DSTONEFIRE -Itarget/listening -I../airwindows-listening/plugins/LinuxVST/src listening/reference.cpp -o target/listening/Stonefire
cargo build --locked --release -p airwindows-plus --example render
python3 listening/compare.py --out target/listening/wav drums.wav guitar.wav keys.wav
```

The [script](compare.py) decodes the first audio stream to stereo at
48 kHz, fades in over 4 ms and out over 80 ms, then adds 100 ms of silence
before the excerpt and 200 ms after it. The same input trim feeds every
processor. It aims for −20 LUFS while leaving at least 5 dB of true-peak
headroom. Both hosts use 256-frame blocks in double precision. The
[Rust renderer](../processors/examples/render.rs) flushes the end and
removes the 1,024-frame delay.

FFmpeg’s `loudnorm` measures each output before the listening trim. The
script discards the filter output and applies one constant stereo gain
per file. All takes of one excerpt share a target of −22 LUFS or lower
if peaks need more room. The script checks the rounded 24-bit PCM again.
Each take must land within 0.02 LU of the target and at or below −2 dBTP.

`measurements.json` records the normalized controls, input trim, file
gains, levels and peaks. For each edit it also reports the power of the
difference between the two matched Plus takes relative to matched dry
in dB. That tells you how far apart the takes are. Listen to decide
which one suits the part.
