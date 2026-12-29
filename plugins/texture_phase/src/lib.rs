//! Stereo Body, Attack and Texture controls using the Phase detector.
#![forbid(unsafe_code)]

use airwindows_texture::Detector;

#[path = "../../../native/texture.rs"]
mod texture;

const DETECTOR: Detector = Detector::Phase;
airwindows_dsp::plugin!(stereo, texture::State, texture::metadata("TexturePhase"));
