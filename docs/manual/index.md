# rsAirwindowsPlus

Plus gives you six more effects to use on their own or in
[Consolidated](#consolidated). Three are variations on Airwindows
plug-ins. The other three let you pull a sound apart by frequency and
change what you hear in each band.

<h2 id="choose">Choose an effect</h2>

- [SpectralRuin](https://robhanlon22.github.io/rsAirwindows/plugins/spectralruin/)
  can turn a snare roll into static and bring back the pitch of a kick.
  [Try it on a kick and bass](#crush).
- [TexturePhase](https://robhanlon22.github.io/rsAirwindows/plugins/texturephase/)
  and [TextureKalman](https://robhanlon22.github.io/rsAirwindows/plugins/texturekalman/)
  let you bring up the ring of a cymbal or the wash around it.
  [Compare the two](#texture) at the same settings.
- [ClipOnly3Mod](https://robhanlon22.github.io/rsAirwindows/plugins/cliponly3mod/)
  rounds off clipped peaks. Switch on **Moving Ceiling** to catch
  sharp attacks below the clipping threshold.
- [Madoggy](https://robhanlon22.github.io/rsAirwindows/plugins/madoggy/)
  lets you compare two mixer input circuits on a bass line.
  Stop playback before changing **Oversampling**.
- [Slew4Mod](https://robhanlon22.github.io/rsAirwindows/plugins/slew4mod/)
  softens the stick strike on a hi-hat while leaving the top end of
  the dry sound alone.

If you used SpectralRuin before v7 or one of the last three in an
earlier version of rsAirwindows, [check your project](#sessions)
before upgrading.

<h2 id="download">Get the source</h2>

Download `rsAirwindowsPlus-N.tar.gz` from the
[latest source release](https://github.com/robhanlon22/rsAirwindowsPlus/releases/latest)
and extract it. `N` is the Plus build number. A Git checkout or GitHub’s
automatic source archive reports build `0`.

Install [rustup](https://rustup.rs/) and the
[build tools for your computer](https://robhanlon22.github.io/rsAirwindows/start/#build).
On Linux, install `lilv-utils` to check the LV2 bundle. Open a terminal
in the Plus folder that contains `Cargo.toml`.

```sh
cargo xtask package all
```

This builds all six effects in CLAP and VST3, plus AUv2 on macOS or
LV2 on Linux. For one format, replace `all` with `clap`, `vst3`, `au`,
or `lv2`. For a second build, add `--out` and a fresh folder name.

<h2 id="install">Install a plug-in</h2>

Quit your recording software. Open the folder for your format in
`dist/`. Copy the whole file or bundle for the effect you want to the
[matching plug-in folder](https://robhanlon22.github.io/rsAirwindows/start/#install).
For SpectralRuin, look for `rsSpectralRuin.clap`, `rsSpectralRuin.vst3`,
or, on macOS, `rsSpectralRuin.component`. Reopen your recording software,
rescan if needed, and insert the effect on a track.

<h3 id="lv2">Install all six effects on Linux</h3>

Copy the whole `dist/lv2/rsAirwindowsPlus.lv2` folder to `~/.lv2/`.
Create the folder if needed. The effects use your host’s controls.
You can keep the suite’s LV2 bundle alongside this one from rsAirwindows
v694 onward. Older bundles list three of the same effects.

<h2 id="crush">Lose a bass note and bring it back</h2>

Turn down your monitors first. A quiet attack can come back at full
level. SpectralRuin doesn’t limit the output peaks. Put a trim after
it so you can match the bypass level as you change the settings.

1. In a 48 kHz project, loop a drum break over a sustained bass note.
   Turn **Restore** down to 0%. Leave **Tune** at 187.5 Hz, **Ruin**
   at 0%, and **Dry/Wet** at 100%.
2. Raise **Drive** slowly. At the top of its range, the plug-in
   multiplies the input by 64. Listen to the front of the kick
   and the buzz that follows it.
3. Sweep **Tune** a little at a time. Listen for a spot where the bass
   drops away. Try a different note without moving **Tune**.
4. Return **Tune** to 187.5 Hz. Bring **Ruin** up to 50% to fold the
   peaks back on themselves. Keep going to hear the phase change.
5. Leave **Dry/Wet** all the way up. Raise **Restore** to its default
   of 100%. Listen for the pitch of the kick and the space between
   snare hits. Lower **Dry/Wet** to hear how mixing in the original
   recording sounds different.
6. Return **Dry/Wet** to 100%. Set **Link** to 0% so the five upper
   bands follow the beat separately. Turn it up until the hi-hat
   starts to run into the snare. At 100%, everything above 300 Hz
   follows one envelope. Try 36%, the default, for a little of that
   wash without losing the roll.

[Meltdown](https://robhanlon22.github.io/rsAirwindows/plugins/meltdown/)
takes its peaks from the audio buffer. SpectralRuin uses the sound up
to and including the current sample. Changing the buffer size leaves
the effect alone.

<h2 id="texture">Compare two ways of hearing the same note</h2>

Loop a guitar part with a slide between two notes. Try TexturePhase
first. Set **Body** to −12 dB and leave **Attack** and **Texture**
at 0 dB. Listen for the fingers moving on the strings. Switch to
TextureKalman at the same settings and listen to the slide again.
Try a longer **Memory** on both.

The two effects share the same attack detector. If **Body** and
**Texture** are set alike, changing detectors won’t tell you much.
Turn all three levels back to 0 dB to hear the original with the
same delay. At 48 kHz that’s 1,024 samples.

<h2 id="consolidated">Use Plus in Consolidated</h2>

Plus is off by default. Get the
[Consolidated source](https://robhanlon22.github.io/rsAirwindows/consolidated/start/#download)
and open a terminal in that folder. To try SpectralRuin on a WAV file,
start the app with Plus enabled.

```sh
cargo run --locked --release -p rs-consolidated-app --features plus -- --effect SpectralRuin
```

To include Plus in the app and plug-ins, run this command in the same
Consolidated folder.

```sh
cargo xtask-plus package
```

Follow the [Consolidated installation steps](https://robhanlon22.github.io/rsAirwindows/consolidated/start/#install).
The two builds use the same plug-in IDs. Install one at a time. Keep a
Plus build for projects that use any of these effects.

<h2 id="sessions">Open an older project</h2>

Back up the project and the old plug-ins. For **SpectralRuin** in
Plus v5 or v6, write down **Drive**, **Tune**, **Ruin** and **Dry/Wet**
before updating. The plug-in keeps its name and ID, but a host can
reject the old four-control preset or apply bypass automation to
**Restore**. To recreate the old sound, enter the four settings, set
**Restore** to 0% and check the bypass lane before saving a new copy.

ClipOnly3Mod, Madoggy, and Slew4Mod keep their original IDs and
controls. Use the same format, keep just one copy of each plug-in,
and check the settings after a rescan. For a Consolidated session,
use Consolidated with Plus enabled.

For an individual AUv3 or VCV Rack module from the old suite, keep
the v693 package. Those formats used a shared bundle. An individual
plug-in in another format or an instance of Consolidated can’t replace
it automatically.
