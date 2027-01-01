# rsAirwindowsPlus

Use Plus to distort the attack of a snare, widen a mono synth,
or tune a reverb with a chord. [Build the individual plug-ins](#download)
to put several effects in a row. To switch between them in one window,
[include Plus in Consolidated](#consolidated).

Eight effects began in Plus. Three are [variations on Airwindows](#variants).
Each effect page has a listening guide, the controls and a description
of the signal path. To compare levels as you listen, put
[rsMeter](https://robhanlon22.github.io/rsAirwindows/meter/) after the effect.

<h2 id="choose">Choose an effect</h2>

- [Spit](https://robhanlon22.github.io/rsAirwindows/plugins/spit/)
  roughens the front of a snare hit and leaves the ring behind it clean.
- [Friction](https://robhanlon22.github.io/rsAirwindows/plugins/friction/)
  lets you hear what a bass line and a drum loop do to each other.
  [Set up a stereo return](#interaction) to hear it on its own.
- [Beating](https://robhanlon22.github.io/rsAirwindows/plugins/beating/)
  folds a chord in time with the pulses between close notes.
- [Fray](https://robhanlon22.github.io/rsAirwindows/plugins/fray/)
  adds width to the upper harmonics of a mono synth. Listen in mono
  and you’ll hear the original again.
- [Afterimage](https://robhanlon22.github.io/rsAirwindows/plugins/afterimage/)
  lets you [tune a reverb with a chord](#hold) and play it with drums.
- [SpectralRuin](https://robhanlon22.github.io/rsAirwindows/plugins/spectralruin/)
  can turn a snare roll into static and bring back the pitch of a kick.
  [Try it on a kick and bass](#crush).
- [TexturePhase](https://robhanlon22.github.io/rsAirwindows/plugins/texturephase/)
  and [TextureKalman](https://robhanlon22.github.io/rsAirwindows/plugins/texturekalman/)
  let you bring up the ring of a cymbal or the wash around it.
  [Compare the two](#texture) at the same settings.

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

If you already use a variant or an earlier version of SpectralRuin,
[check your project](#sessions) before replacing a plug-in.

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

If you also use the rsAirwindows LV2 bundle, check its version first.
From v694 onward, you can install the two bundles side by side. Older
versions register the same three variants as Plus.

Copy `rsAirwindowsPlus.lv2` from `dist/lv2/` or the extracted ZIP to
`~/.lv2/`. Create the folder if needed. Keep everything in the bundle.
Reopen your recording software and rescan. The effects use your host’s
controls.

<h2 id="interaction">Hear where the bass and drums overlap</h2>

Start with the return fader down. Set up two sends to one stereo bus.
Send the bass hard left and the drums hard right. Some hosts follow the
track pan on a send, so check the two sides of the bus meter separately.

Insert Friction on the bus. Set **Inputs** to **Left/Right** and
**Dry/Wet** to 100%. Solo the return with both sends still live.
Bring up the fader. Muting either send should silence both sides of
the return. If you still hear something, check the pan on each send.

With both playing, move **Spectrum** from 0% to 100%. Listen for the
change from a short rip at each hit to a metallic sound that can
linger for a few milliseconds. Bring the two original tracks back in.
The wet part sits in the middle. The track pans still set the positions
of the originals.

For a single part, use **Bands** on a stereo insert. Move **Split**
down toward the bass note. Listen for the pick or the filter sweep
breaking up against the body of the note.

<h2 id="hold">Play a chord with the snare</h2>

Start with a sustained synth chord and a dry snare on separate tracks.
If your synth lets you tune the notes individually, try bending just
the middle note a little sharp.

1. Put Afterimage on a stereo return. Turn the return down before
   sending the synth to it. Set **Dry/Wet** to 100%, **Resonance** to
   90%, and **Decay** to 1 s. Leave **Hold** set to **Off**.
2. Play the chord alone and bring up the return. Once the chord rings,
   set **Hold** to **On** and stop the synth.
3. Wait for the sound to die away. Send the snare to the same return.
   Listen for the chord in the ring after each hit.
4. Set **Hold** to **Off**. Change one note in the chord and play it
   again. Set **Hold** to **On**, stop the synth and repeat the snare.
   Listen for the note that moved.

**Hold** keeps the tuning while the sound fades. **Memory** sets how
quickly new pitches replace old ones with **Hold** off. Save the chord
and the **Hold** move in the project. After a reset or a reload,
play through the chord again to restore the tuning.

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
checks the peaks in the whole audio buffer. SpectralRuin uses the
current sample and its history. At fixed settings the buffer size
makes no difference, but the
[project rate can change the sound](https://robhanlon22.github.io/rsAirwindows/plus/developers/#tuning).

<h2 id="texture">Compare two ways of hearing the same note</h2>

Loop a guitar part with a slide between two notes. Try TexturePhase
first. Set **Body** to −12 dB and leave **Attack** and **Texture**
at 0 dB. Listen for the fingers moving on the strings. Switch to
TextureKalman at the same settings and listen to the slide again.
Try a longer **Memory** on both.

The two effects share the same attack detector. If **Body** and
**Texture** are set alike, changing detectors won’t tell you much.
Turn all three levels back to 0 dB to hear the original with the
same delay. At 48 kHz that’s 1,024 samples. If you mix in a parallel
track, check that your host compensates for the delay.

Try a cymbal recorded in a room too. Extreme settings can leave a
watery sound in the decay. See how the two detectors performed in
[controlled edits](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/texture/README.md).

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

For an individual AUv3 plug-in or VCV Rack module from the old suite,
keep the [rsAirwindows v693 package](https://github.com/robhanlon22/rsAirwindows/releases/tag/v693). Those formats used a shared bundle. An individual
plug-in in another format or an instance of Consolidated can’t replace
it automatically. See the [porting notes](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/PORTING.md#airwindows-variants)
for the differences between each variant and its parent.
