# Listen to SpectralRuin at the same level

Turn down your monitors before playing any raw render. Drive can add a
lot of level. In v7 you can hear the `signed` version in the plug-in.
Set Restore to 100% and start with Link at 36%. Turn Restore down to
0% to hear the original `current` version. The three other treatments
are available here for offline comparisons.

Try a chopped break with a gap in the snare roll. Turn Drive all the
way up and leave Tune at 187.5 Hz. At 0% Ruin, listen to the metallic
ring behind the snare. At 100%, listen for the individual hits under
the static. Keep the same settings while switching versions.

| Mode | What to listen for |
| --- | --- |
| `current` | The v5 sound at 100% wet. |
| `match` | The same ring and wash at a level closer to bypass. The difference can be very small after matching the monitoring level. |
| `shape` | The whole noise opens and closes with the beat. Listen for bass notes cutting off with the snare. |
| `bands` | The snare roll separates from the bass. A cymbal can start to sound like a vocoder. |
| `signed` | Listen for the pitch of the kick returning. Raise Link to let more of the original spray through above it. |

## Render a comparison

Use FFmpeg and the workspace Rust toolchain. From the repository root,
choose a short stereo file with a second or two before the part you want
to hear. The example takes interleaved stereo f64le at 48 kHz on standard
input and writes the same number of frames. Pad the end to hear the decay.

```sh
cargo build --locked --release -p airwindows-plus --example ruin_shape
mkdir -p target/ruin
ffmpeg -v error -i input.wav -af apad=pad_dur=0.2 -ar 48000 -ac 2 -f f64le target/ruin/dry.raw
for mode in current match shape bands signed
do
    target/release/examples/ruin_shape "$mode" 1 < target/ruin/dry.raw > "target/ruin/$mode.raw"
done
target/release/examples/ruin_shape signed 1 1 0.5 0.36 < target/ruin/dry.raw > target/ruin/linked.raw
```

After the mode, give **Ruin**, then optionally **Drive**, **Tune** and
**Link**, all between 0 and 1. Drive defaults to 1 (about +36 dB) and
Tune to 0.5. Only `signed` accepts Link. Zero keeps the five upper
envelopes separate. One gives the whole range above 300 Hz a single
gain. Start at 0.36 for a little extra crunch.

For a listening comparison, run the following from the same directory
with Python and NumPy. The [meter](../../../listening/compare.py) uses
FFmpeg’s input measurements. Leave room for peaks and apply a single
fixed trim to each take. The table prints the **untrimmed** loudness
and the listening gain separately.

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
    print(f"{name:8}  {level:6.2f} LUFS   {gain:+6.2f} dB")
    write_wave(root / f"{name}.wav", takes[name] * 10 ** (gain / 20))
PY
```

Line up the WAV files in a session and solo one track at a time.
Switch halfway through a sustained note as well as on the beat.

## How it works

Each detector compares the dry signal with the output of the same
[SpectralRuin](../../../plugins/spectral_ruin/src/lib.rs) instance
with Restore at 0%. The `bands` and `signed` treatments share the
[filters](../../../plugins/spectral_ruin/src/restore.rs) with the plug-in.
The treatments share gain between left and right. None adds lookahead
or a block of delay. The filters have phase shift and a short decay.
A gain bound on one band does not limit the recombined peaks.

- **Match** measures K-weighted stereo power with a 400 ms time constant.
  It smooths the RMS ratio over 60 ms and limits gain to 1/64 through 4.
  It responds to changes in level and can miss sudden jumps. Integrated
  LUFS with programme gating is a separate offline measurement.
- **Shape** follows the 1.4 ms RMS ratio, then compares it with the
  40 ms body of the sound. It pushes down gaps that the distortion
  fills in. The extra attack is limited to about 2.6 dB and total
  gain to 8.
- **Bands** differences parallel two-pole lowpasses at 110, 300, 850,
  2,500, 6,500 and 12,000 Hz. At equal gains they sum back to the wet
  signal. Each band tracks its own energy over 0.35 to 1.55 ms. Gain
  can fall immediately and rises with a 0.12 ms time constant, up to 5.
- **Signed** fits one gain per stereo pair in each of the two bass bands
  on every sample. Both polarities can flip together. The envelope
  limits the magnitude of the fit near zero crossings. A centred bass
  can get very close to the dry waveform. If the dry bass is mono and
  the wet bass is entirely in the side channel, the fit can suppress it.
  Rapid sign changes can add fizz. Link blends only the upper correction
  toward a shared 3 ms energy detector with a 0.6 ms gain rise.

Run `cargo test --locked -p airwindows-plus --example ruin_shape` for
the detector and stream checks.
