# rsAirwindowsPlus

Eleven Rust effects for the [rsAirwindows](https://github.com/robhanlon22/rsAirwindows)
family. You can make a snare ring with the notes of a chord, widen
a mono synth or hear the distortion two tracks produce together.

[Download the latest source](https://github.com/robhanlon22/rsAirwindowsPlus/releases/latest)
and [build the plug-ins](#build), or enable [Plus in Consolidated](#use-in-consolidated).
The [Plus manual](https://robhanlon22.github.io/rsAirwindows/plus/) has
listening guides, setup instructions and notes for older projects.

| Processor | Starting point |
| --- | --- |
| rsClipOnly3Mod | Compare consecutive clipped peaks with Moving Ceiling off and on. |
| rsMadoggy | Compare the Mackity and 1202 input circuits. Stop playback before changing oversampling. |
| rsSlew4Mod | Soften fast changes while keeping the dry signal on the same clock. |
| rsTexturePhase | Divide the spectrum by phase continuity and rising energy. |
| rsTextureKalman | Use a covariance-tracking predictor with the same windows and controls. |
| rsSpectralRuin | Turn up Ruin on a drum loop. Use Restore to bring back the pitch of the kick. |
| rsSpit | Let the first 12 ms of a snare break up, then listen for the clean decay. |
| rsFriction | Send bass to the left and drums to the right. Choose Left/Right and listen to the wet return. |
| rsBeating | Bend two close notes toward unison and listen to the distortion slow down. |
| rsFray | Bring up Width on a mono synth and check the result in mono. |
| rsAfterimage | Switch Hold on during a chord, then play a drum loop through the same reverb. |

## Crush a drum loop

Turn down your monitors first. Loop a break with a snare roll and a
low kick. Leave **Tune** at 187.5 Hz and **Dry/Wet** at 100%. Raise
**Drive** slowly to the top of its range, then turn **Ruin** all the
way up. Match bypass with a trim after the effect.

Leave **Restore** at 100%. Start with **Link** at 0% and listen for
each hit in the roll. Turn it up to hear more of the noise between
hits. The default is 36%. Check your monitoring level before lowering
**Restore**. For the original driven sound, set **Ruin** and **Restore**
to 0%.

If you used SpectralRuin in v5 or v6, [check your saved settings](docs/manual/index.md#sessions)
before upgrading. The plug-in now has six controls.

The [sliding transform](docs/manual/developers.md) uses the current
sample and its history. There’s no lookahead or added delay. The sound
can change with project rate. This is a distortion effect. Leave room
for peaks after it.

The [offline comparison](processors/examples/ruin_shape/README.md) lets
you try automatic gain, a gate and different ways to bring back the
shape and pitch of the kick.

## Compare the texture controls

Loop a plucked instrument or a drum room. Start with the three levels at
0 dB. Lower **Texture** by 3 dB, listen to the tails, then switch detectors
at the same settings. **Body** adjusts predictable sound. **Attack** adjusts
rapid increases in energy. **Memory** controls how long the detector averages
the evidence. The labels describe tendencies. A pitch bend can appear in
Texture and a steady hiss can contribute to Body.

Both versions share a stereo gain per frequency bin. At unity the output is
the exact input delayed by one window, 1,024 samples at 48 kHz. Account for
this delay in parallel signals. Changing Attack alone sounds the same in
both versions because they share the onset detector. Give Body and Texture
different gains to hear the difference.

Start with **TexturePhase**. It tracked moving notes more closely in the
controlled edits. Since v4 it smooths the split across nearby frequencies
to reduce whistles on cymbals and room sound. Extreme solos can still
sound watery. See the [measurements](texture/README.md) and
[compare both with Chris’s original Kalman and Stonefire](listening/README.md).

## Build

Download the numbered source archive from
[Releases](https://github.com/robhanlon22/rsAirwindowsPlus/releases)
or clone this repository. Use rustup and a native toolchain. Cargo fetches
the shared DSP and host crates at the revision in [Cargo.toml](Cargo.toml).
On Linux, install `lilv-utils` to verify LV2 packages.

```sh
cargo xtask package all
cargo xtask verify all
```

Find the staged plug-ins and archives under `dist/`. Select `clap` or `vst3`
on all three platforms, `au` on macOS or `lv2` on Linux in place of `all`
for a single format. For a second build use a fresh `--out DIRECTORY`.
Follow the [installation and migration guide](INSTALL.txt) for existing
projects, especially those using the suite’s AUv3 or Rack bundle.

## Use in Consolidated

[rsAirwindowsConsolidated](https://github.com/robhanlon22/rsAirwindowsConsolidated)
keeps Plus off by default. In that repository, use the `plus` feature or
run `cargo xtask-plus package` to include all eleven processors. The two
builds share host IDs. Install one at a time.

## Develop

Use the `airwindows-plus` crate for direct Rust processing. Its `entries()`
and `find()` use the suite's descriptor and processor types. Opt into its
`manual` feature for the corresponding offline directory.

Chris Johnson created [Airwindows](https://www.airwindows.com/).
[Support his work on Patreon](https://www.patreon.com/airwindows).

[Contributing](CONTRIBUTING.md) · [Validation](VALIDATION.md) ·
[Sync skill](.agents/skills/airwindows-plus-sync/SKILL.md) ·
[Changes](CHANGELOG.md) · [Credits](THIRD_PARTY.md)
