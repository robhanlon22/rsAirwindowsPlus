# rsAirwindowsPlus

Eight original stereo effects and three Airwindows variants. Available individually or in the [Plus-enabled Consolidated build](#consolidated).

<h2 id="choose">Processors</h2>

- [Spit](https://robhanlon22.github.io/rsAirwindows/plugins/spit/): transient-triggered distortion with adjustable decay and residual distortion.
- [Friction](https://robhanlon22.github.io/rsAirwindows/plugins/friction/): nonlinear interaction between inputs or frequency bands.
- [Beating](https://robhanlon22.github.io/rsAirwindows/plugins/beating/): beat-dependent waveshaping.
- [Fray](https://robhanlon22.github.io/rsAirwindows/plugins/fray/): width from upper harmonics; preserves the mono sum.
- [Afterimage](https://robhanlon22.github.io/rsAirwindows/plugins/afterimage/): pitch-adaptive reverberation with holdable tuning.
- [SpectralRuin](https://robhanlon22.github.io/rsAirwindows/plugins/spectralruin/): multiband folding with signal-dependent restoration.
- [TexturePhase](https://robhanlon22.github.io/rsAirwindows/plugins/texturephase/) and [TextureKalman](https://robhanlon22.github.io/rsAirwindows/plugins/texturekalman/): attack, body and texture separation using different detectors.

<h3 id="variants">Compare the three Airwindows variants</h3>

Chris Johnson’s Airwindopedia entries describe the original effects
in [rsAirwindows](https://robhanlon22.github.io/rsAirwindows/start/).
The links below pair his descriptions with the Plus guides.

- [ClipOnly3](https://robhanlon22.github.io/rsAirwindows/plugins/cliponly3/#airwindopedia)
  lowers its ceiling on steep changes.
  [ClipOnly3Mod](https://robhanlon22.github.io/rsAirwindows/plugins/cliponly3mod/)
  starts with **Moving Ceiling** set to **Off**. Switch it to **On**
  to catch sharp attacks below the clipping threshold.
- [Mackity](https://robhanlon22.github.io/rsAirwindows/plugins/mackity/#airwindopedia)
  models a mixer input.
  [Madoggy](https://robhanlon22.github.io/rsAirwindows/plugins/madoggy/)
  adds a second input circuit and a choice of oversampling rates.
  Stop playback before changing **Oversampling**.
- [Slew4](https://robhanlon22.github.io/rsAirwindows/plugins/slew4/#airwindopedia)
  smooths rapid changes.
  [Slew4Mod](https://robhanlon22.github.io/rsAirwindows/plugins/slew4mod/)
  filters just the difference the smoothing makes. Listen for the
  stick strike to soften while the hi-hat stays bright.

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
For SpectralRuin, look for `rsSpectralRuin.clap`, `rsSpectralRuin.vst3`,
or, on macOS, `rsSpectralRuin.component`. Reopen your recording software,
rescan if needed, and search for **rsSpectralRuin**.

<h3 id="lv2">Install all eleven effects on Linux</h3>

Do not install alongside the pre-v694 suite LV2 bundle: it registers the same three variant IDs.

Copy `rsAirwindowsPlus.lv2` from `dist/lv2/` or the extracted ZIP to
`~/.lv2/`. Create the folder if needed. Keep everything in the bundle.
Reopen your recording software and rescan. The effects use your host’s
controls.

<h2 id="interaction">Friction routing</h2>

Route two sources to the left and right channels of a stereo bus. Set **Inputs** to **Left/Right**, **Dry/Wet** to 100%. Muting either source should silence the wet output; check send pan if it does not. **Spectrum** changes the duration and spectral character of the interaction. Use **Bands** and **Split** for interactions between bands of one signal.

<h2 id="hold">Afterimage tuning</h2>

On a stereo return set **Dry/Wet** to 100%, **Resonance** to 90% and **Decay** to 1 s. With **Hold** off, send a sustained chord to establish the tuning. Enable **Hold**, stop the chord and let the tail decay; send other material through the same return.

**Memory** sets the adaptation time with Hold off. Hold preserves tuning, not the reverb tail. Learned tuning is cleared by reset/reload; replay the reference chord.

<h2 id="crush">SpectralRuin controls</h2>

Output is not peak-limited. Drive reaches 64× gain; restoration can return full-level attacks. Use low monitoring gain and post-effect trim.

Reference setting: 48 kHz, **Tune** 187.5 Hz, **Dry/Wet** 100%, **Ruin** and **Restore** 0%. Increase **Drive** to hear the band clipping alone. Increase **Ruin** through 50% to introduce folding and phase changes. Restore at 100% reapplies the input-dependent correction; reducing Dry/Wet instead blends in dry audio. **Link** interpolates between five independent upper-band corrections (0%) and one shared correction above 300 Hz (100%); default 36%.

[Meltdown](https://robhanlon22.github.io/rsAirwindows/plugins/meltdown/)
checks the peaks in the whole audio buffer. SpectralRuin uses the
current sample and its history. At fixed settings the buffer size
makes no difference, but the
[project rate can change the sound](https://robhanlon22.github.io/rsAirwindows/plus/developers/#tuning).

<h2 id="texture">Texture detector comparison</h2>

Compare TexturePhase and TextureKalman with **Body** at −12 dB, **Attack** and **Texture** at 0 dB. A slide or sustained cymbal exposes differences in the detectors and in **Memory**. The attack detector is shared; equal Body and Texture gains eliminate the distinction. All three gains at 0 dB reconstruct dry audio delayed by one window (1,024 samples at 48 kHz). Extreme gains can introduce decay artifacts.

See [controlled comparisons](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/texture/README.md).

<h2 id="consolidated">Use Plus in Consolidated</h2>

Plus is off by default. Get the
[Consolidated source](https://robhanlon22.github.io/rsAirwindows/consolidated/start/#download)
and open a terminal in that folder. To try SpectralRuin on a WAV file,
start the app with Plus enabled.

```sh
cargo run --locked --release -p rs-consolidated-app --features plus -- --effect SpectralRuin
```

Choose **Open WAV** and select a drum loop. Turn down your monitors
before choosing **Loop WAV**. To [try another effect](https://robhanlon22.github.io/rsAirwindows/consolidated/#browser),
choose **All effects** and search for its name. If you can’t find
it, clear **Mono-compatible only** in the three-dot menu.

To include Plus in the app and plug-ins, run this command in the same
Consolidated folder.

```sh
cargo xtask-plus package
```

Follow the [Consolidated installation steps](https://robhanlon22.github.io/rsAirwindows/consolidated/start/#install).
The two builds use the same plug-in IDs. Install one at a time. Keep a
Plus build for projects that use any of these effects.

<h2 id="sessions">State compatibility</h2>

SpectralRuin v5/v6 used a four-control state. Current presets have a different layout; see [porting notes](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/PORTING.md). The old processing can be reproduced by setting Restore to 0% with the original Drive, Tune, Ruin and Dry/Wet values. Recheck bypass automation.

ClipOnly3Mod, Madoggy and Slew4Mod retain individual IDs and controls. The original AUv3 and Rack shared bundles are in [rsAirwindows v693](https://github.com/robhanlon22/rsAirwindows/releases/tag/v693); they are not interchangeable with the other plug-in formats.
