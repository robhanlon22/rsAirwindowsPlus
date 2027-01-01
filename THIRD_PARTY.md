# Credits and licenses

Chris Johnson wrote [Airwindows](https://github.com/airwindows/airwindows/tree/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89)
and the [Airwindopedia](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/Airwindopedia.txt).
[Support his work](https://www.patreon.com/airwindows).
[LICENSE](LICENSE) contains the MIT license and copyright notices for
Chris Johnson and Rob Hanlon. [DEPENDENCIES.txt](DEPENDENCIES.txt)
contains the license notices for third-party Rust dependencies.

## Code from rsAirwindows

The implementations, tests and listening notes for ClipOnly3Mod,
Madoggy and Slew4Mod came from
[rsAirwindows v693](https://github.com/robhanlon22/rsAirwindows/tree/d4ae1b4c5171d479419a2055ab4f54b5983ccbc4).
They are [variants of ClipOnly3, Mackity and Slew4](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/PORTING.md#airwindows-variants),
respectively.

Plus uses the suite’s [MIT-licensed code](https://github.com/robhanlon22/rsAirwindows/blob/6da85f225110ce2d00a058fedb3419006828b638/LICENSE)
for shared audio processing, effect metadata, the manual, native plug-in
adapters, test hosts and packaging. The [workspace manifest](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/Cargo.toml)
identifies the exact revision. The release numbering, lint settings
and build workflows also follow the suite.

## Original Plus designs

Chris’s Kalman and Stonefire serve as [listening references](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/listening/README.md)
for TexturePhase and TextureKalman. His [Meltdown](https://github.com/airwindows/airwindows/blob/2b01569fde968f0ff7cd6c8caa0cbb5bea7eff89/plugins/LinuxVST/src/Meltdown/MeltdownProc.cpp)
inspired SpectralRuin. Plus developed its own texture detectors, sliding
Fourier transform and spectral distortion. Spit, Friction, Beating,
Fray and Afterimage also [originated in Plus](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/PORTING.md#original-plus-designs).

TexturePhase, TextureKalman and Afterimage use
[RustFFT](https://github.com/ejmahler/RustFFT). The
[independent Friction test](https://github.com/robhanlon22/rsAirwindowsPlus/blob/main/processors/tests/friction.rs) uses it to
check the sliding transform that Friction shares with SpectralRuin.
