"""Render aligned 48 kHz stereo files for a level-matched listening test."""

import argparse
import json
import math
import subprocess
import wave
from pathlib import Path

import numpy as np

RATE = 48_000
# Stonefire shapes the low and high faders differently above their midpoint.
BOOST = math.sqrt(2)
CUT = 1 / BOOST
REDUCE = (1 - math.sqrt(1 - CUT)) / 2
SETTINGS = {
    "body": {
        "KalmanSubtle": [0.7, 0.56],
        "Kalman": [0.7, 0.75],
        "Stonefire": [REDUCE, 0.5, math.sqrt(BOOST) / 2, 0.7],
        "TexturePhase": [0.5, BOOST / 2, 0.5, CUT / 2],
        "TextureKalman": [0.5, BOOST / 2, 0.5, CUT / 2],
    },
    "edge": {
        "KalmanSubtle": [0.7, 0.44],
        "Kalman": [0.7, 0.25],
        "Stonefire": [BOOST ** (1 / (3 + math.sqrt(RATE / 44_100))) / 2, 0.5, REDUCE, 0.7],
        "TexturePhase": [0.5, CUT / 2, 0.5, BOOST / 2],
        "TextureKalman": [0.5, CUT / 2, 0.5, BOOST / 2],
    },
}


def run(*args, data=None):
    return subprocess.run(args, input=data, stdout=subprocess.PIPE, check=True).stdout


def meter(samples):
    # Only use the input statistics. The filter's output goes to the null muxer.
    result = subprocess.run(
        [
            "ffmpeg",
            "-nostdin",
            "-hide_banner",
            "-nostats",
            "-f",
            "f64le",
            "-ar",
            str(RATE),
            "-ac",
            "2",
            "-i",
            "-",
            "-af",
            "loudnorm=I=-22:TP=-2:LRA=11:print_format=json",
            "-f",
            "null",
            "-",
        ],
        input=samples.astype("<f8", copy=False).tobytes(),
        capture_output=True,
        check=True,
    )
    report = result.stderr.decode()
    stats = json.loads(report[report.rindex("{") : report.rindex("}") + 1])
    loudness, peak = (float(stats[k]) for k in ("input_i", "input_tp"))
    if not math.isfinite(loudness) or not math.isfinite(peak):
        raise ValueError("choose a nonsilent signal long enough to measure loudness")
    return loudness, peak


def source(path):
    # All five paths see identical samples, including the leading and trailing pads.
    data = run(
        "ffmpeg",
        "-v",
        "error",
        "-nostdin",
        "-i",
        path,
        "-map",
        "0:a:0",
        "-ar",
        str(RATE),
        "-ac",
        "2",
        "-f",
        "f64le",
        "-",
    )
    audio = np.frombuffer(data, "<f8").reshape(-1, 2).copy()
    if len(audio) < RATE:
        raise ValueError(f"{path} needs at least one second of audio")
    for edge, n in [(audio, 192), (audio[::-1], 3840)]:
        edge[:n] *= np.sin(np.linspace(0, math.pi / 2, n))[:, None] ** 2
    audio = np.pad(audio, ((4800, 9600), (0, 0)))
    loudness, peak = meter(audio)
    trim = min(-20 - loudness, -5 - peak)
    return audio * 10 ** (trim / 20), trim


def render(dry, binary_dir, rust):
    data = dry.astype("<f8", copy=False).tobytes()
    signals = {"Dry": dry}
    for edit, processors in SETTINGS.items():
        for name, values in processors.items():
            cmd = (
                [rust, name]
                if name.startswith("Texture")
                else [binary_dir / name.removesuffix("Subtle")]
            )
            out = run(*cmd, *map(str, values), data=data)
            signal = np.frombuffer(out, "<f8").reshape(-1, 2)
            if signal.shape != dry.shape or not np.isfinite(signal).all():
                raise ValueError(f"invalid {name} output")
            signals[f"{edit}-{name}"] = signal
    return signals


def write_wave(path, audio):
    # Round once at 24 bits. Fail if a single sample would clip.
    pcm = np.rint(audio * (1 << 23))
    if pcm.min() < -(1 << 23) or pcm.max() >= (1 << 23):
        raise ValueError(f"{path} would clip")
    packed = pcm.astype("<i4").view("u1").reshape(-1, 4)[:, :3]
    with wave.open(str(path), "wb") as wav:
        wav.setparams((2, 3, RATE, 0, "NONE", ""))
        wav.writeframes(packed.tobytes())
    return pcm / (1 << 23)


def compare(path, folder, binaries, rust):
    folder.mkdir()
    dry, trim = source(path)
    tracks = render(dry, binaries, rust)
    stats = {name: meter(signal) for name, signal in tracks.items()}
    # Keep a single target for both edits and all plug-ins on this excerpt.
    target = min(-22.0, *(i - peak - 2.25 for i, peak in stats.values()))
    record = {"frames": len(dry), "input_gain_db": trim, "target_lufs": target, "files": {}}
    matched = {}
    for name, signal in tracks.items():
        level, _ = stats[name]
        gain = target - level
        for _ in range(3):
            audio = write_wave(folder / f"{name}.wav", signal * 10 ** (gain / 20))
            measured, peak = meter(audio)
            if abs(measured - target) <= 0.02:
                break
            gain += target - measured
        else:
            raise ValueError(f"{name} loudness gate failed to converge at {target} LUFS")
        if peak > -2:
            raise ValueError(f"{name} needs more headroom")
        record["files"][name] = {"gain_db": gain, "lufs": measured, "dbtp": peak}
        matched[name] = audio
    for edit in SETTINGS:
        phase = matched[f"{edit}-TexturePhase"]
        kalman = matched[f"{edit}-TextureKalman"]
        ratio = np.mean((phase - kalman) ** 2) / np.mean(matched["Dry"] ** 2)
        record[f"{edit}_detector_difference_db_relative_to_dry"] = (
            10 * math.log10(ratio) if ratio else None
        )
    return record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", nargs="+", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--binaries", type=Path, default=Path("target/listening"))
    parser.add_argument("--rust", type=Path, default=Path("target/release/examples/render"))
    args = parser.parse_args()
    if len({p.stem.casefold() for p in args.inputs}) != len(args.inputs):
        parser.error("inputs must have distinct file names")
    args.out.mkdir(parents=True)
    report = {"sample_rate": RATE, "settings": SETTINGS, "clips": {}}
    for path in args.inputs:
        print(f"Comparing {path.name}", flush=True)
        report["clips"][path.stem] = compare(path, args.out / path.stem, args.binaries, args.rust)
    (args.out / "measurements.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
