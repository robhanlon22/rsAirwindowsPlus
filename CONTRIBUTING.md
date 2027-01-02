# Contributing to rsAirwindowsPlus

Independent processors and intentional variations belong here. For fixes
to an upstream port or shared host, start in
[rsAirwindows](https://github.com/robhanlon22/rsAirwindows).
The [sync skill](.agents/skills/airwindows-plus-sync/SKILL.md) covers suite
updates and handoff to Consolidated.

## Work on a processor

Follow the [build instructions](README.md#build) on a topic branch. Install the optional Git
hooks with `pre-commit install`. Follow
[BeautifulRust](https://github.com/morganlinton/BeautifulRust) for Rust
review and [sonic-skills](https://github.com/kunitoki/sonic-skills) for
DSP, numerical and listening checks.

1. Describe the behavior you want and the reference input that exposes
   it. Keep an old render or a test with a known output. For a variant,
   document which parent decisions are deliberately different.
2. Prepare allocations and FFT plans before playback. Check the hot path
   and reset for allocations, locking, nonfinite states and unbounded
   tails. Verify automation across different block sizes.
3. Keep stable names, parameter order, IDs and latency reporting. Add a
   processor once to the [registry](processors/src/lib.rs), its matching
   [manual](processors/src/manual.rs) and the [catalog test](processors/tests/catalog.rs).
   Append new entries so existing sessions retain their selection.
4. Run [validation](VALIDATION.md). Explain the audible change, the
   measured cost and what remains uncertain.

## Manual entries

Use the [suite’s editorial guide](https://github.com/robhanlon22/rsAirwindows/blob/main/docs/manual/README.md).
For Plus, the website and Consolidated’s offline browser both read
[manual.rs](processors/src/manual.rs). The suite keeps its editorial notes in
[`manual/data/`](https://github.com/robhanlon22/rsAirwindows/tree/main/manual/data/).
Chris Johnson’s original articles come from
[`Airwindopedia.txt`](https://github.com/robhanlon22/rsAirwindows/blob/main/Airwindopedia.txt).

| To change | Edit |
| --- | --- |
| Summary, optional operating notes, and signal path | [Plus manual entries](processors/src/manual.rs) |
| Control labels, units, defaults, and latency | [Processor metadata](plugins/) |
| Differences from the Airwindows parents | [Comparison notes](docs/manual/differences.json) and [PORTING.md](PORTING.md) |
| Installation and technical references | [Plus manual](docs/manual/index.md) and [PORTING.md](PORTING.md) |
| Shared setup, navigation, search, and layout | [rsAirwindowsDocs](https://github.com/robhanlon22/rsAirwindowsDocs/blob/main/CONTRIBUTING.md#where-to-edit) |

1. Summarize the processor in one sentence. Add operating notes only for non-obvious behavior, constraints or a useful reproducible comparison. Leave the note empty when the signal path and controls suffice. Match the labels and units in the [catalog export](processors/examples/export_catalog.rs).
2. Explain the effect and its control behavior for a musician or mixing
   engineer, including meaningful routing, channel behavior, timing and
   limitations. Leave equations, pseudocode and coefficient-level details to
   the linked Rust source. Do not invent listening exercises or unsupported
   claims. Link to [measurements](VALIDATION.md) for claims about accuracy or cost.
3. For a variant, link to Chris Johnson’s original entry under the
   parent’s name. Preserve his words, title, and credit. Describe
   the Plus behavior separately. Leave the article empty when the
   effect has none. Keep the [provenance IDs](PORTING.md#airwindows-variants)
   for the three transferred designs.
4. Keep heading IDs and insertion markers. Use absolute links or
   local anchors in the product guides. Put copyable commands in
   `sh` fences.

From the Plus root, check the catalog and inspect the exported entries.

```sh
cargo test --locked -p airwindows-plus --features manual --test catalog --example export_catalog
cargo run --locked --quiet -p airwindows-plus --features manual --example export_catalog
```

[Preview the site](https://github.com/robhanlon22/rsAirwindowsDocs/blob/main/CONTRIBUTING.md#try-an-unpublished-guide)
with `PLUS_SOURCE` set to the absolute path of this checkout. Check the
effect page, its control table, and the links to the Rust source. In a
[Consolidated build with this Plus revision](https://github.com/robhanlon22/rsAirwindowsConsolidated#include-plus),
choose **All effects**, select the effect and press **F7**. Compare
the operating notes and signal path with the page.

## Update dependencies

When dependencies change, regenerate the native notices with cargo-about
0.9.3. Remove trailing spaces and leave one final newline.

```sh
cargo about generate --locked --workspace --all-features -c xtask/notices/about.toml -o DEPENDENCIES.txt xtask/notices/licenses.hbs
```

## Numbered builds

Use a full Git checkout. `cargo xtask release` rehearses the archive without
publishing. Source commits stay at `0.0.0`. A push to `main` counts first-parent
commits and publishes that number after the required builds and CodeQL
finish. `cargo xtask release --stamp` edits the workspace and belongs in a
disposable checkout. Never commit a stamped tree.

For ordinary changes, request review, wait for required checks and squash
the PR. Use a merge commit if preserving imported upstream ancestry is part
of the work.
