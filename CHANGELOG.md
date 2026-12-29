# Changelog

Use the numbered `rsAirwindowsPlus-N.tar.gz` source archive from
[Releases](https://github.com/robhanlon22/rsAirwindowsPlus/releases).
Each repository numbers its builds independently.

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

[v2]: https://github.com/robhanlon22/rsAirwindowsPlus/releases/tag/v2
