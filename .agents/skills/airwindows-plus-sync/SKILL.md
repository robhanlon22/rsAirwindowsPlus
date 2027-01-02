---
name: airwindows-plus-sync
description: Audit or sync rsAirwindowsPlus with robhanlon22/rsAirwindows. Use for suite revision bumps, changes to the parents of the fork variants, host and catalog compatibility checks, and coordinating the optional plus feature in rsAirwindowsConsolidated.
---

# Sync rsAirwindowsPlus

Work from the root of a full Plus checkout. The [suite](https://github.com/robhanlon22/rsAirwindows)
is the dependency. Plus owns the independent variants and experiments.
[Consolidated](https://github.com/robhanlon22/rsAirwindowsConsolidated) consumes
both. Update them in that order. For a read-only audit, report the range,
affected behavior, confidence and tests, then stop before editing.

## Inventory the suite

Use Python 3.11 or later. The [helper](scripts/upstream_delta.py) compares the
suite revisions in [Cargo.toml](../../../Cargo.toml) and
[Cargo.lock](../../../Cargo.lock). Save the baseline and candidate SHAs before
editing. The fetch reads the public default branch into the local Git object
database. It leaves refs, `FETCH_HEAD`, the index and checkout alone.

```sh
delta=.agents/skills/airwindows-plus-sync/scripts/upstream_delta.py
base=$(python3 -B "$delta" --pin)
python3 -B "$delta" --fetch
```

For a specific candidate or an offline audit, use local **suite** commit
IDs. Set `tip` to the requested revision. To replay a previous comparison,
also set `base` to that comparison’s old pin.

```sh
python3 -B "$delta" --suite "$tip"
python3 -B "$delta" --suite "$base" "$tip"
git diff "$base" "$tip" -- dsp manual packaging build validation
```

Investigate diverged ranges before updating. For a no-op, report the
verified pin and skip a release. Record the previously published Plus
revision separately if the change will require a downstream update.

## Decide what belongs here

Use the [porting notes](../../../PORTING.md) to trace each parent,
variant and original design. Read the actual Rust kernels, shared helpers
and parameter metadata. Keep source-verified summaries and signal paths
current in the [manual entries](../../../CONTRIBUTING.md#manual-entries);
explain the user-facing control behavior, routing and limits in plain technical
language, leaving equations and pseudocode to source. Retain useful operating
constraints and safety warnings, not invented listening scenarios, before
handing changes to Consolidated.

Review the upstream intent, the old behavior and what users can hear.
Follow [BeautifulRust’s port workflow](https://github.com/morganlinton/BeautifulRust/blob/355776404b0a115df476401f86e3cbe2bc9cd15d/skills/rust-port/SKILL.md)
for behavior changes. Check the suite’s Airwindopedia and unmodified
Airwindows code before calling an unusual choice a bug. Compare the same
input and automation with matching initial conditions. Classify each
difference as shared fix, intentional departure or uncertain. Preserve
uncertain behavior and explain the evidence.

| Suite change | Plus checks |
| --- | --- |
| ClipOnly3 | Preserve ClipOnly3Mod’s consecutive peaks, Moving Ceiling transition, seed and latency. |
| Mackity or shared console filters | Check Madoggy’s two input circuits, saturation, 1× to 8× oversampling modes and delay. |
| Slew4 or the conversion kernels | Check Slew4Mod’s delayed dry signal, difference filter and rate transition. |
| Native adapters, direct APIs and metadata | Recheck the saved IDs, controls, setup parameters, reported release, tail, latency and allocation behavior. |
| Catalog or manual | Compare all appended entries with the Plus registry in order. New suite effects must stay in the suite. |
| Packaging, validation or licensing | Rehearse a numbered build, verify staged hosts, refresh dependency notices when needed. |

[Design rates](../../../validation/design-rates.csv) and
[regressions](../../../processors/tests/variants.rs) retain the variant
decisions. TexturePhase and TextureKalman are original Plus designs. Chris’s
Kalman and Stonefire are listening references. Keep the pinned
[comparison](../../../listening/README.md) reproducible. Changing a reference
requires recording its new revision and rerunning both references on the same
signals. Preserve previous measurements with their original revision.

SpectralRuin is an original Plus processor inspired by Meltdown. Check
the original driven sound at 48 kHz with normalized settings
`[1, 0.5, 0, 1, 0, 0.36]`. For signed bass, use `[1, 0.5, 1, 1, 1, 0.36]`.
Run the restoration tests for Link automation and the v6 reference.
Changing callback size must leave the sliding transform unchanged. Keep
the direct processor at the graph rate to preserve zero added latency.

Spit, Friction, Beating, Fray and Afterimage run at the graph rate.
Check that Spit recovers after an attack, either Friction input alone
nulls in Left/Right mode, and Beating follows the difference between
two close tones. Check Fray’s mono sum and the effect of moving Drive
during a tail. For Afterimage, check chord recall on a later attack,
including Hold through silence. When editing the shared sliding DFT,
run the independent references for Friction and SpectralRuin.

## Update and verify

Start from current Plus `origin/main` on a clean topic branch. Replace the
common suite `rev` on every matching workspace dependency with the reviewed
40-character commit. Keep the git URL consistent across repositories.
Refresh only affected lockfile entries. Inspect the diff for unrelated
upgrades and duplicate copies of suite crates.

```sh
cargo check --workspace --all-features
git diff -- Cargo.toml Cargo.lock
python3 -B "$delta" --suite "$tip"
python3 -B -m unittest discover -s .agents/skills/airwindows-plus-sync/scripts
cargo xtask check
cargo xtask test
cargo xtask release
```

The final inventory should be empty. Run the [native checks](../../../VALIDATION.md)
for the affected formats. For changes to either detector also run the
[controlled comparison](../../../texture/README.md), then compare level-matched
listening files. Report test rates, measured changes, unresolved questions and
any untested platforms. Update the [changelog](../../../CHANGELOG.md) for
user-visible changes using the next first-parent release number.

## Hand off to Consolidated

When publishing is requested, get review and green checks, then squash the
Plus PR. A dependency pin needs no imported history. Preserve an upstream
parent with a regular merge only when the work explicitly imports history.

Fetch the **merged** Plus SHA. In a requested downstream sync, use the
[Consolidated sync skill](https://github.com/robhanlon22/rsAirwindowsConsolidated/tree/main/.agents/skills/airwindows-consolidated-sync)
to pin that revision alongside the identical suite SHA. Check both builds.
The default tree should exclude Plus and RustFFT. The `plus` feature should
add exactly the Plus registry and recall saved variant sessions. A missing
effect must never silently select another effect. Report both pins so the
next update can be reproduced.
