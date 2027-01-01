//! LV2 discovery and control ports for the headless Plus bundle.
//! The three migrated effects keep their original session URIs and ports.
//! Port conversions follow rsAirwindows/lv2 so saved automation remains valid.
#![deny(unsafe_op_in_unsafe_fn, clippy::undocumented_unsafe_blocks)]

use airwindows_dsp::{Descriptor, Metadata};
use std::ffi::CStr;

#[cfg(target_os = "linux")]
mod plugin;

/// Index following the two audio inputs and two audio outputs.
pub const FIRST: usize = 4;

/// One stable URI shared by static discovery and the Turtle exporter.
#[derive(Debug)]
pub struct Registration {
    /// Session identity, independent of the bundle's filename.
    pub uri: &'static CStr,
    #[cfg(target_os = "linux")]
    native: lv2_sys::LV2_Descriptor,
}

// SAFETY: All pointers in a registration are immutable static strings or
// functions. Host state is owned separately by each instantiated handle.
#[cfg(target_os = "linux")]
unsafe impl Sync for Registration {}

impl Registration {
    const fn new(uri: &'static CStr) -> Self {
        Self {
            uri,
            #[cfg(target_os = "linux")]
            native: plugin::native(uri),
        }
    }

    /// Find the Rust processor for this URI without loading the native module.
    pub fn descriptor(&self) -> Option<&'static Descriptor> {
        let (_, name) = self.uri.to_str().ok()?.split_once('#')?;
        Some(airwindows_plus::find(name)?.descriptor())
    }
}

/// The original three URIs are preserved even though the bundle has moved.
pub static EFFECTS: &[Registration] = &[
    Registration::new(c"https://github.com/robhanlon22/rsAirwindows#ClipOnly3Mod"),
    Registration::new(c"https://github.com/robhanlon22/rsAirwindows#Madoggy"),
    Registration::new(c"https://github.com/robhanlon22/rsAirwindows#Slew4Mod"),
    Registration::new(c"https://github.com/robhanlon22/rsAirwindowsPlus#TexturePhase"),
    Registration::new(c"https://github.com/robhanlon22/rsAirwindowsPlus#TextureKalman"),
    Registration::new(c"https://github.com/robhanlon22/rsAirwindowsPlus#SpectralRuin"),
    Registration::new(c"https://github.com/robhanlon22/rsAirwindowsPlus#Spit"),
    Registration::new(c"https://github.com/robhanlon22/rsAirwindowsPlus#Friction"),
    Registration::new(c"https://github.com/robhanlon22/rsAirwindowsPlus#Beating"),
    Registration::new(c"https://github.com/robhanlon22/rsAirwindowsPlus#Fray"),
    Registration::new(c"https://github.com/robhanlon22/rsAirwindowsPlus#Afterimage"),
];

/// Plain values for linear controls and menus. Nonlinear controls retain
/// their full normalized range, including endpoints with infinite readouts.
///
/// # Panics
/// Panics if `i` is outside this processor's parameter list.
#[must_use]
pub fn plain(desc: &Metadata, i: usize, value: f32) -> f32 {
    let p = &desc.params[i];
    let x = value.clamp(0., 1.);
    if let Some((lo, hi, _)) = p.lv2_range() {
        (f64::from(x) * (hi - lo) + lo) as f32
    } else if desc.menu(i).is_some() {
        p.plain(f64::from(x)) as f32
    } else {
        x
    }
}

/// Interpret a host float. Preserve exact factory defaults after a round trip
/// through a single-precision plain range or a discrete selector.
#[must_use]
pub fn normalized(desc: &Metadata, i: usize, value: f32) -> Option<f32> {
    let p = desc.params.get(i)?;
    if !value.is_finite() {
        return None;
    }
    if let Some(menu) = desc.menu(i) {
        let choice = (value.round() as usize).min(menu.labels.len() - 1);
        if choice == menu.index(p.default) {
            return Some(p.default);
        }
        return desc.menu_value(i, choice).map(|v| v as f32);
    }
    if let Some((lo, hi, _)) = p.lv2_range() {
        return Some(if value == plain(desc, i, p.default) {
            p.default
        } else if value <= lo as f32 {
            0.
        } else if value >= hi as f32 {
            1.
        } else {
            ((f64::from(value) - lo) / (hi - lo)) as f32
        });
    }
    Some(value.clamp(0., 1.))
}
