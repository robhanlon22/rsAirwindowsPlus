# Listen to SpectralRuin at the same level

Can you hear the pitch of the kick through the distortion without losing
the spray around the snare? **Turn down your monitors first.** The raw
takes can be loud. SpectralRuin is a Plus distortion inspired by Chris
Johnson’s Meltdown. SpectralRuin can still produce peaks above 0 dBFS.
Put a true-peak meter directly after the plug-in, before the fader. Lower
the fader before raising **Drive**. Match levels after each change.

Try a chopped break with a gap in the snare roll. Set **Dry/Wet** to 100%
and **Tune** to 187.5 Hz. Raise **Drive** slowly from its 0 dB default.
At 0% **Ruin**, loud spectral bins already clip. Listen for a metallic
ring behind the snare. At 50% the processor folds the magnitudes. Beyond
that it also rotates the phase. Try 100% and listen for individual hits.

Compare **Restore** at 0% and 100% with **Link** at its default 36%.
Then turn **Link** down to 0% to hear the five upper bands move
independently. At 100% they move together. **Link** only affects the
restored sound. The example compares three plug-in settings with three
offline experiments.

| Take | What to listen for |
| --- | --- |
| `current` | The v5 and v6 sound with **Restore** at 0%. How much sound fills the gap? |
| `match` | A slow level correction. After matching the whole file, check where the beat drops in or out. |
| `shape` | Does the snare shut the bass off as the whole sound opens and closes with the beat? |
| `bands` | Can you hear the roll separately from the bass? Listen for a vocoder sound on the cymbal. |
| `signed` | **Restore** at 100%, **Link** at 0%. Listen for the kick regaining its pitch. |
| `linked` | The same bass treatment with **Link** at 36%. Does more of the snare wash come through? |

## Render a comparison

From the repository root, use a short stereo `input.wav` with a second
or two before the part you want to hear. Use FFmpeg, the workspace Rust
toolchain and a fresh output directory.

The example reads and writes interleaved stereo `f64le` at 48 kHz. It
returns as many frames as it receives. The quarter second of silence
at the end leaves room for the decay.

```sh
cargo build --locked --release -p airwindows-plus --example ruin_shape
mkdir target/ruin
ffmpeg -v error -i input.wav -af apad=pad_dur=0.25 -ar 48000 -ac 2 -f f64le target/ruin/dry.raw
for mode in current match shape bands signed
do
    target/release/examples/ruin_shape "$mode" 1 < target/ruin/dry.raw > "target/ruin/$mode.raw"
done
target/release/examples/ruin_shape signed 1 1 0.5 0.36 < target/ruin/dry.raw > target/ruin/linked.raw
```

After the mode, give **Ruin**, then optionally **Drive**, **Tune** and
**Link**, all between 0 and 1. The example defaults to maximum **Drive**
(about +36 dB) and **Tune** 0.5 (187.5 Hz). Only `signed` accepts
**Link**, which defaults to 0 in the example. The last command runs it
again at 0.36. To compare spectral clipping, change the first number after
the mode to 0 in both commands.

Use Python 3.11+, NumPy and FFmpeg from the same directory to make the
listening copies. The [meter](../../../listening/compare.py) reads
FFmpeg’s input statistics. This step chooses one target for all takes,
applies a fixed stereo trim to each and checks the rounded 24-bit samples.
The table shows raw loudness, trim, final loudness and true peak.

```sh
PYTHONPATH=listening python3 - <<'PY'
from pathlib import Path
import numpy as np
from compare import meter, write_wave

root = Path("target/ruin")
takes = {k: np.fromfile(root / f"{k}.raw", "<f8").reshape(-1, 2)
         for k in ("dry", "current", "match", "shape", "bands", "signed", "linked")}
levels = {k: meter(v) for k, v in takes.items()}
target = min(-22, *(level - peak - 3 for level, peak in levels.values()))
for name, (level, _) in levels.items():
    gain = target - level
    for _ in range(3):
        pcm = write_wave(root / f"{name}.wav", takes[name] * 10 ** (gain / 20))
        measured, peak = meter(pcm)
        if abs(measured - target) <= 0.02:
            break
        gain += target - measured
    else:
        raise ValueError(f"{name} missed the loudness target")
    if peak > -2:
        raise ValueError(f"{name} needs more headroom")
    print(f"{name:8} {level:6.2f} LUFS  {gain:+6.2f} dB  {measured:6.2f} LUFS  {peak:6.2f} dBTP")
PY
```

Line up the WAV files at the same sample. Turn off automatic normalization,
time stretching and other processing. Solo one at a time. Switch halfway
through a sustained note as well as on the beat.

## How it works

Each processed take starts with a fresh [SpectralRuin](../../../plugins/spectral_ruin/src/lib.rs)
at 100% **Dry/Wet** and 0% **Restore**. For `current`, that’s the whole
path. For the others, the [example](main.rs) compares that wet signal
with the dry input and applies the selected treatment once. Left and
right share each gain. No treatment adds lookahead or a block of
delay. The filters have phase shift and a short decay. Limits on
individual bands still allow peaks when they sum.

- [Match](match_gain.rs) measures K-weighted stereo power over 400 ms.
  It smooths the RMS ratio over 60 ms and limits gain to 1/64 through 4.
  It can miss sudden jumps. Gated, integrated LUFS is a separate offline
  measurement.
- [Shape](shape.rs) follows the 1.4 ms RMS ratio. It also compares the
  1.4 ms dry-to-wet power ratio with the 40 ms ratio to push down
  gaps where distortion lingers. It caps the extra attack at about
  2.6 dB and the total gain at 8.
- **Bands** uses the plug-in’s [filters](../../../plugins/spectral_ruin/src/restore.rs).
  Differences between parallel two-pole lowpasses split dry and wet at
  110, 300, 850, 2,500, 6,500 and 12,000 Hz. At unity gain the seven wet
  bands sum back to the wet signal. Each band tracks energy over 0.35 to
  1.55 ms. Gain falls immediately and rises with a 0.12 ms time constant,
  up to 5.
- **Signed** fits one gain to the dry stereo pair in each of the two bass
  bands at every sample. Both polarities can flip together. The magnitude
  is capped at twice the envelope gain or 5, whichever is lower. The fit
  can track a centered dry bass closely, but suppress a wet bass that
  sits entirely in the side channel. Rapid sign changes can add fizz.
  **Link** blends the five separate corrections above 300 Hz
  toward one shared correction with a 3 ms energy detector and a 0.6 ms
  gain rise.

Run `cargo test --locked -p airwindows-plus --example ruin_shape` for
the detector and stream checks.
