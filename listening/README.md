# Listen to the texture detectors

Load the WAV files for one excerpt on separate stereo tracks starting at
the same sample. Solo one at a time with no track processing, automatic
normalization or time stretching. Start with a quiet monitor level. Try
switching on the decay of a chord, the first pick stroke after a pause and
a cymbal behind a kick. The most useful blind comparison is TexturePhase
against TextureKalman for the **same edit**.

## What you hear

Each excerpt produces a dry reference and five renderings of each of two
edits. Both Rust processors use the same windows, Attack detector, latency,
gain controls and Memory (86.6 ms). They split the remaining energy between
Body and Texture differently. The other three renderings use Chris Johnson’s
unmodified C++.

| File suffix | Body edit | Edge edit |
| --- | --- | --- |
| KalmanSubtle | Range 0.70, Inv/Wet 0.56 | Range 0.70, Inv/Wet 0.44 |
| Kalman | Range 0.70, Inv/Wet 0.75 | Range 0.70, Inv/Wet 0.25 |
| Stonefire | Stone +3.01 dB, Air −3.01 dB | Stone −3.01 dB, Air +3.01 dB |
| TexturePhase | Body +3.01 dB, Texture −3.01 dB | Body −3.01 dB, Texture +3.01 dB |
| TextureKalman | Same as TexturePhase | Same as TexturePhase |

The first Kalman control is labelled **Kalman**. Chris recommends starting
[near the dry midpoint](https://github.com/robhanlon22/rsAirwindows/blob/d4ae1b4c5171d479419a2055ab4f54b5983ccbc4/Airwindopedia.txt#L3520-L3532).
The exact settings above are our choices. Stonefire uses Range 0.70 and
unity Fire. Both Rust processors use unity Attack. The comparison matches
listening level and broad intent. These crossovers and the spectral masks
can have quite different responses, especially on bass. See the
[controlled tests](../texture/README.md) for an experiment with a known
target edit.

## Reproduce

Use a little-endian Linux machine with Python 3.11+, NumPy, FFmpeg,
a C++20 compiler and the workspace Rust toolchain. Place clean clones of
[rsAirwindows](https://github.com/robhanlon22/rsAirwindows) and
[Airwindows](https://github.com/airwindows/airwindows) next to this checkout.
The reference uses the suite’s SDK shim and the original Linux VST sources.
The commands below put the original sources in a separate worktree. Run
from the Plus root and choose a new output directory.

```sh
mkdir -p target/listening
git -C ../airwindows worktree add --detach ../airwindows-listening 2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89
git -C ../rsAirwindows show 6da85f225110ce2d00a058fedb3419006828b638:validation/reference.hpp > target/listening/reference.hpp
c++ -std=c++20 -O2 -Wno-multichar -Itarget/listening -I../airwindows-listening/plugins/LinuxVST/src listening/reference.cpp -o target/listening/Kalman
c++ -std=c++20 -O2 -Wno-multichar -DSTONEFIRE -Itarget/listening -I../airwindows-listening/plugins/LinuxVST/src listening/reference.cpp -o target/listening/Stonefire
cargo build --locked --release -p airwindows-plus --example render
python3 listening/compare.py --out target/listening/wav drums.wav guitar.wav keys.wav
```

Use distinct input stems. The script decodes each input to stereo at 48 kHz,
applies common 4 ms and 80 ms boundary fades, then adds 100 ms of preroll
and 200 ms of silence at the end. One fixed input trim aims at −20 LUFS
with at least 5 dB true-peak headroom before all nonlinear processing.
Both hosts use 256-frame blocks in double precision. The Rust renderer
removes its declared 1,024-frame latency and flushes the end.

The script reads FFmpeg loudnorm’s **input** statistics and discards the
filter output. It applies one constant stereo gain per file and rounds to
24-bit PCM. The target is −22 LUFS or lower if an excerpt needs more
headroom. Every variant of one excerpt shares that target. The remeasured
PCM must be within 0.02 LU and at or below −2 dBTP. No limiter or
time-varying gain is used for matching. `measurements.json` records exact
normalized controls, trim, file gains, levels, peaks and the level of
the difference between the matched Rust renders relative to dry. A
difference level measures the size of the change. Preference is a listening decision.
