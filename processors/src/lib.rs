//! Run any of the eleven rsAirwindowsPlus effects on stereo audio.
//!
//! Use [find] to look up a name or [entries] to list the effects. Prepare
//! one [Processor] per instance outside the audio callback. Keep it between
//! buffers so the detector can follow the sound.
//!
//! This example runs Spit at 48 kHz. Each value is normalized to `0..=1`.
//! A **Lifetime** of `0.5` gives a 12 ms burst on a new attack.
//!
//! ```
//! use airwindows_plus::{Controls, Error, Mode, find};
//!
//! # fn main() -> Result<(), Error> {
//! let entry = find("Spit").expect("registered effect");
//! let mut spit = entry.prepare(48_000.0, Mode::Clean)?;
//! // Drive, Lifetime, Sensitivity, Residue, Dry/Wet
//! let controls = Controls::Shared(&[0.9, 0.5, 0.5, 0.0, 1.0]);
//! let mut left = [0.4, 0.2, -0.1, 0.0];
//! let mut right = left;
//! spit.process(controls, &mut left, &mut right)?;
//! # Ok(())
//! # }
//! ```
//!
//! Use [Entry::configured_latency_frames] before mixing parallel tracks.
//! Keep setup parameters fixed until the host can adjust the delay. Enable
//! the `manual` feature for Consolidated’s effect descriptions and operating notes.
#![forbid(unsafe_code)]
// The standalone crates run their own plugin! tests. The registry has integration tests.
#![cfg(not(test))]
#![expect(
    clippy::duplicate_mod,
    reason = "standalone plug-ins share the texture adapter, sliding transform and return curve"
)]

pub use airwindows_dsp::{
    Descriptor,
    direct::{Controls, Entry, Error, Mode, Processor},
};

#[path = "../../plugins/clip_only3_mod/src/lib.rs"]
mod clip_only3_mod;
#[path = "../../plugins/madoggy/src/lib.rs"]
mod madoggy;
#[path = "../../plugins/slew4_mod/src/lib.rs"]
mod slew4_mod;

#[path = "../../plugins/texture_phase/src/lib.rs"]
mod texture_phase;

#[path = "../../plugins/texture_kalman/src/lib.rs"]
mod texture_kalman;

#[path = "../../plugins/spectral_ruin/src/lib.rs"]
mod spectral_ruin;

#[path = "../../plugins/afterimage/src/lib.rs"]
mod afterimage;
#[path = "../../plugins/beating/src/lib.rs"]
mod beating;
#[path = "../../plugins/fray/src/lib.rs"]
mod fray;
#[path = "../../plugins/friction/src/lib.rs"]
mod friction;
#[path = "../../plugins/spit/src/lib.rs"]
mod spit;

// These profiles preserve the original suite's graph-rate and seed support.
static ENTRIES: &[Entry] = &[
    clip_only3_mod::DIRECT.with_seed().with_conversion(),
    madoggy::DIRECT,
    slew4_mod::DIRECT.with_conversion(),
    texture_phase::DIRECT.with_conversion(),
    texture_kalman::DIRECT.with_conversion(),
    spectral_ruin::DIRECT.at_graph_rate(),
    spit::DIRECT.at_graph_rate(),
    friction::DIRECT.at_graph_rate(),
    beating::DIRECT.at_graph_rate(),
    fray::DIRECT.at_graph_rate(),
    afterimage::DIRECT.at_graph_rate(),
];

/// Iterate in stable order. Use the descriptor key when saving sessions.
pub fn entries() -> impl ExactSizeIterator<Item = &'static Entry> {
    ENTRIES.iter()
}

/// Look up an exact effect name with or without the host-facing `rs` prefix.
#[must_use]
pub fn find(name: &str) -> Option<&'static Entry> {
    entries().find(|entry| entry.descriptor().matches_name(name))
}

#[cfg(feature = "manual")]
mod manual;
#[cfg(feature = "manual")]
pub use manual::MANUAL;
