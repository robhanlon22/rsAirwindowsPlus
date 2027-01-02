# rsAirwindowsPlus

Eight original stereo effects and three Airwindows variants. Available individually or in the [Plus-enabled Consolidated build](#consolidated).

<h2 id="choose">Effects</h2>

The [Plus directory](https://robhanlon22.github.io/rsAirwindows/?category=plus) contains the reference pages for all eleven effects, including their controls and operating notes.

<h2 id="download">Get the source</h2>

Download `rsAirwindowsPlus-N.tar.gz` from the
[latest source release](https://github.com/robhanlon22/rsAirwindowsPlus/releases/latest)
and extract it, or clone the
[Plus repository](https://github.com/robhanlon22/rsAirwindowsPlus).
`N` is the Plus build number. A Git checkout or GitHub’s automatic
source archive reports build `0`.

Install [rustup](https://rustup.rs/) and the
[build tools for your computer](https://robhanlon22.github.io/rsAirwindows/start/#build).
On Linux, install `lilv-utils` to check the LV2 bundle. Open a terminal
in the Plus folder that contains `Cargo.toml`.

```sh
cargo xtask package all
```

This builds all eleven effects in CLAP and VST3, plus AUv2 on macOS or
LV2 on Linux. For one format, replace `all` with `clap`, `vst3`, `au`,
or `lv2`. For a second build, add `--out` and a fresh folder name.
To check all the plug-ins in `dist/`, run `cargo xtask verify all`.

<h2 id="install">Install a plug-in</h2>

Quit your recording software. Open the folder for your format in
`dist/` or extract your plug-in ZIP. For [LV2](#lv2), keep the effects
together. For other formats, copy the whole file or bundle for each
effect you want to the
[matching plug-in folder](https://robhanlon22.github.io/rsAirwindows/start/#install).
Reopen your host and rescan for the selected `rs`-prefixed effect.

<h3 id="lv2">Install all eleven effects on Linux</h3>

Do not install alongside the pre-v694 suite LV2 bundle: it registers the same three variant IDs.

Copy `rsAirwindowsPlus.lv2` from `dist/lv2/` or the extracted ZIP to
`~/.lv2/`. Create the folder if needed. Keep everything in the bundle.
Reopen your recording software and rescan. The effects use your host’s
controls.

<h2 id="consolidated">Use Plus in Consolidated</h2>

Plus is off by default. Get the
[Consolidated source](https://robhanlon22.github.io/rsAirwindows/consolidated/start/#download)
and open a terminal in that folder. Run the app with Plus enabled.

```sh
cargo run --locked --release -p rs-consolidated-app --features plus
```

To select a different processor, use [the effect browser](https://robhanlon22.github.io/rsAirwindows/consolidated/#browser).

To include Plus in the app and plug-ins, run this command in the same
Consolidated folder.

```sh
cargo xtask-plus package
```

Follow the [Consolidated installation steps](https://robhanlon22.github.io/rsAirwindows/consolidated/start/#install).
The two builds use the same plug-in IDs. Install one at a time. Keep a
Plus build for projects that use any of these effects.

<h2 id="sessions">State compatibility</h2>

Keep the same plug-in format when opening an older project. Check settings and automation before saving. See [installation and migration notes](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/INSTALL.txt) for previous state layouts, bundle compatibility, and plug-in IDs.
