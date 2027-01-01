# rsAirwindowsPlus

rsAirwindowsPlus gives you eleven stereo effects for recording and
mixing music. You can make a snare ring with the notes of an earlier
chord, spread a mono synth across the speakers, or distort just the
start of a drum hit. [Build the individual plug-ins](#build) from the
[latest source release](https://github.com/robhanlon22/rsAirwindowsPlus/releases/latest)
to use them together on a track.

Eight effects are original Plus designs. Three are variations on Chris
Johnson’s [Airwindows](https://www.airwindows.com/) effects.
[ClipOnly3Mod, Madoggy, and Slew4Mod](PORTING.md#airwindows-variants)
have their own controls and plug-in IDs. Their parents remain in
[rsAirwindows](https://github.com/robhanlon22/rsAirwindows).
[Support Chris on Patreon](https://www.patreon.com/airwindows).

To switch effects in one window, [include Plus in Consolidated](#use-in-consolidated).
To compare the peaks and attacks of two sounds without changing them,
use [rsMeter](https://robhanlon22.github.io/rsAirwindows/meter/).

[Manual](https://robhanlon22.github.io/rsAirwindows/plus/) ·
[Get started](https://robhanlon22.github.io/rsAirwindows/plus/#download) ·
[Rust API](https://robhanlon22.github.io/rsAirwindows/api/airwindows_plus/) ·
[Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

## Build

Download `rsAirwindowsPlus-N.tar.gz` from the
[latest source release](https://github.com/robhanlon22/rsAirwindowsPlus/releases/latest)
and extract it, or clone this repository. `N` is the Plus build number.
A Git checkout or GitHub’s automatic source archive reports build `0`.

Install [rustup](https://rustup.rs/) and the
[build tools for your platform](https://robhanlon22.github.io/rsAirwindows/start/#build).
The [toolchain file](rust-toolchain.toml) selects Rust 1.101.0.
From the folder containing `Cargo.toml`, run

```sh
cargo xtask package all
```

Open `dist/` for all eleven effects in CLAP and VST3, plus AUv2 on
macOS or LV2 on Linux. For one format, replace `all` with `clap`,
`vst3`, `au`, or `lv2`. For a second build, add `--out` and a fresh
folder name. To check the packages before installing them, run
`cargo xtask verify all` with the same format and output folder.
On Linux, install `lilv-utils` for the LV2 check.

[Check older projects](https://robhanlon22.github.io/rsAirwindows/plus/#sessions)
before you [install the plug-ins](INSTALL.txt). In your recording
software, look for the `rs` prefix, as in `rsAfterimage`.

## Use in Consolidated

[rsAirwindows Consolidated](https://github.com/robhanlon22/rsAirwindowsConsolidated)
leaves Plus off by default. Run `cargo xtask-plus package` **in the
Consolidated source folder** to include the
[eleven Plus effects](https://robhanlon22.github.io/rsAirwindows/?category=plus)
in the app and plug-ins. Both builds use the same plug-in IDs, so install
only one. Choose **All effects** to find Plus in the browser.

## Crush a drum loop

[Try SpectralRuin on a drum break and bass line](https://robhanlon22.github.io/rsAirwindows/plus/#crush)
to hear how **Restore** brings the kick back through the noise.

## Compare the texture controls

[Try the same slide on both detectors](https://robhanlon22.github.io/rsAirwindows/plus/#texture)
or [compare them with Chris’s Kalman and Stonefire](listening/README.md).

## Develop

The [developer guide](https://robhanlon22.github.io/rsAirwindows/plus/developers/#rust)
shows how to run a processor in Rust. See [PORTING.md](PORTING.md)
for the differences from Airwindows and [VALIDATION.md](VALIDATION.md)
for the tests and listening comparisons.

[Sync skill](.agents/skills/airwindows-plus-sync/SKILL.md) ·
[Credits and licenses](THIRD_PARTY.md)
