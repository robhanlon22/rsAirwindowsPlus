# Contributing to rsAirwindowsPlus

Independent processors and intentional variations belong here. For fixes
to an upstream port or shared host, start in
[rsAirwindows](https://github.com/robhanlon22/rsAirwindows).
The [sync skill](.agents/skills/airwindows-plus-sync/SKILL.md) covers suite
updates and handoff to Consolidated.

## Work on a processor

Use the workspace toolchain and a topic branch. Install the optional Git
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

The Rust workflow’s manual dispatch also uploads temporary native archives.
For ordinary changes, request review, wait for required checks and squash
the PR. Use a merge commit if preserving imported upstream ancestry is part
of the work.
