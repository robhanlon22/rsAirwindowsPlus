# Validation

## Local checks

Run from the workspace root with the pinned toolchain. Linux LV2 verification
uses `lilv-utils`. Install `lv2-dev` and `sordi` for the separate Turtle check.

```sh
cargo xtask check
cargo xtask test
cargo test --locked -p airwindows-plus
cargo doc --locked --workspace --all-features --no-deps
python3 -B -m unittest discover -s .agents/skills/airwindows-plus-sync/scripts
cargo xtask release
```

## Staged plug-ins

Use a fresh output directory. The package task never installs plug-ins.
Verification uses release kernels for optimized bundles. For local debug
builds, give both package and verify the `--debug` flag.
Verification opens the staged binaries and compares every entry with its
kernel. Run on Windows, Linux or macOS for the corresponding native formats.
The additional variant suite exercises automation, latency and filter
responses through VST3.

```sh
cargo xtask package all --out target/staged
cargo xtask verify all --out target/staged
RSAIRWINDOWS_BUNDLES="$PWD/target/staged" cargo test --locked --release -p airwindows-plus --test variants -- --ignored
```

On Linux, check the declarations with
`lv2_validate "$PWD"/target/staged/lv2/rsAirwindowsPlus.lv2/*.ttl`.
The [LV2 host test](lv2/tests/packaged.rs) checks the exported processors
using their public URIs. The CLAP, VST3 and AUv2 hosts use the suite’s
validation library. Testing a format locally requires a matching host OS.

## Migration baseline

The three [variant designs](validation/design-rates.csv) come from
[rsAirwindows v693](https://github.com/robhanlon22/rsAirwindows/tree/d4ae1b4c5171d479419a2055ab4f54b5983ccbc4).
All six implementation and metadata files matched their v693 source at
transfer. The [profile and identity tests](processors/tests/variants.rs)
and [staged VST3 checks](processors/tests/variants/native.rs) preserve
the behavior behind those IDs. The three LV2 URIs and all 24 port
definitions also matched the old manifest.

A side-by-side Rust render compared the old and new registries using
the same 8,192-frame stereo stimulus per case. It included varying block
sizes, automation, impulses, silence, swept tones, noise and overloads.
Each case repeated after reset.

| Variant | Cases | Identical output samples, counting both channels |
| --- | ---: | ---: |
| ClipOnly3Mod | 73 | 2,392,064 |
| Madoggy | 432 | 14,155,776 |
| Slew4Mod | 51 | 1,671,168 |
| Total | 556 | 18,219,008 |

There were no differing samples. The comparison included single- and
double-precision host paths, clean and plug-in modes, seeded clipping
and Madoggy’s eight circuit/oversampling combinations. Native rates were
44,100, 47,952.048, 48,000, 88,200, 96,000, 144,000, 176,400 and 192,000 Hz.
Lower graph rates of 8,000, 22,050 and 32,000 Hz were tested where supported.
These results concern the migration. Future changes still need regression tests.

## Texture experiment

The [controlled comparison](texture/README.md) uses known components,
identical edits and a common Attack detector. The [listening comparison](listening/README.md)
uses the original C++ Kalman and Stonefire processors. The
[registry tests](processors/tests/catalog.rs) also verify neutral delay,
reset, memory and gain mapping, detector selection, unique identities,
and agreement with the manual.
