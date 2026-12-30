# Changelog

Use the numbered `rsAirwindowsPlus-N.tar.gz` source archive from
[Releases](https://github.com/robhanlon22/rsAirwindowsPlus/releases).
Each repository numbers its builds independently.

## [v6] — 2026-12-30

- Added an [offline example](processors/examples/ruin_shape/README.md)
  to compare gain matching and envelope restoration after SpectralRuin.
  The plug-in and saved sessions sound the same as in v5.

## [v5] — 2026-12-30

- Added rsSpectralRuin. It clips individual frequency bands without
  looking ahead or delaying the sound. In a 48 kHz project, turn down
  your monitors and raise Drive all the way with the other controls at
  their defaults. Try Ruin at 50% to fold the peaks back toward zero.
- Added the [Plus manual](docs/manual/index.md), with listening guides,
  installation steps and the [signal path](docs/manual/developers.md)
  behind SpectralRuin. The offline and web directories now draw their
  effect descriptions and control values from the same source.

## [v4] — 2026-12-30

- Reduced the moving whistles and watery tails in rsTexturePhase, especially
  with Body turned up and Texture turned down. Steady bass notes now stay in
  Body even when their spectrum overlaps DC. [Measurements and limits](texture/README.md)
  include the extra processing cost.
- Existing sessions can sound different when Body and Texture have different
  gains. Controls, saved IDs, latency, neutral playback, Attack-only edits
  and rsTextureKalman are unchanged.

## [v2] — 2026-12-29

- Moved rsClipOnly3Mod, rsMadoggy and rsSlew4Mod from rsAirwindows v693
  with their original DSP, controls and host identities. Read the
  [migration notes](INSTALL.txt) before replacing an older installation.
- Added rsTexturePhase and rsTextureKalman. The two experimental processors
  share stereo Body, Attack and Texture controls. See the
  [comparison](texture/README.md) and [listening tests](listening/README.md).
- Added a direct Rust registry, offline manual entries and individual CLAP,
  VST3, macOS AUv2 and Linux LV2 builds. Consolidated can include the five
  processors through its optional `plus` feature.

[v6]: https://github.com/robhanlon22/rsAirwindowsPlus/releases/tag/v6
[v5]: https://github.com/robhanlon22/rsAirwindowsPlus/releases/tag/v5
[v4]: https://github.com/robhanlon22/rsAirwindowsPlus/releases/tag/v4
[v2]: https://github.com/robhanlon22/rsAirwindowsPlus/releases/tag/v2
