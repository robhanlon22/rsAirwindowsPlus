# rsAirwindowsPlus

Eleven stereo processors: eight original designs and three Airwindows variants. Uses the [rsAirwindows](https://github.com/robhanlon22/rsAirwindows) DSP and host infrastructure. Available as individual plug-ins and an optional [Consolidated](#use-in-consolidated) catalog extension.

| Processor | Function |
| --- | --- |
| Spit | Transient-triggered distortion |
| Friction | Cross-signal distortion |
| Beating | Beat-dependent waveshaping |
| Fray | Harmonic stereo widening |
| Afterimage | Input-adaptive resonant reverb |
| SpectralRuin | Multiband folding and restoration |
| TexturePhase | Attack/body/texture decomposition by phase |
| TextureKalman | Attack/body/texture decomposition by Kalman prediction |
| ClipOnly3Mod | ClipOnly3 with switchable moving ceiling |
| Madoggy | Mackity variant with two input circuits and oversampling |
| Slew4Mod | Slew4 with filtered differential path |

See [PORTING.md](PORTING.md#airwindows-variants) for the three upstream-derived designs and [the manual](https://robhanlon22.github.io/rsAirwindows/plus/) for controls and signal paths.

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

Install from `dist/` according to [INSTALL.txt](INSTALL.txt). Names have the `rs` prefix.

## Use in Consolidated

In the [Consolidated repository](https://github.com/robhanlon22/rsAirwindowsConsolidated):

```sh
cargo xtask-plus package
```

Includes all eleven Plus effects. Standard and Plus builds share plug-in IDs and filenames; install one.

## Develop

The [developer guide](https://robhanlon22.github.io/rsAirwindows/plus/developers/#rust)
shows how to run a processor in Rust. See [PORTING.md](PORTING.md)
for the differences from Airwindows and [VALIDATION.md](VALIDATION.md)
for the tests and listening comparisons.

[Airwindows](https://www.airwindows.com/) · [Patreon](https://www.patreon.com/airwindows) · [Sync skill](.agents/skills/airwindows-plus-sync/SKILL.md) ·
[Credits and licenses](THIRD_PARTY.md)
