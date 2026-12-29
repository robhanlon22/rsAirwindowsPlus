//! Known stereo components for the comparison. All frequencies are synthetic
//! test signals. Stereo noise draws are independent and reproducible.

use std::f64::consts::TAU;

use super::{Frame, RATE};

#[derive(Clone, Copy, Debug)]
pub(super) enum Scene {
    Steady,
    Colored,
    Beating,
    Vibrato,
    Sweep,
    Bursts,
    Dense,
}

pub(super) const SCENES: [Scene; 7] = [
    Scene::Steady,
    Scene::Colored,
    Scene::Beating,
    Scene::Vibrato,
    Scene::Sweep,
    Scene::Bursts,
    Scene::Dense,
];

pub(super) struct Parts([Frame; 3]);

impl Parts {
    pub(super) fn mix(&self, [b, a, t]: [f64; 3]) -> Frame {
        let [body, attack, texture] = self.0;
        std::array::from_fn(|i| b * body[i] + a * attack[i] + t * texture[i])
    }
}

fn white(seed: u32) -> impl FnMut() -> f64 {
    let mut state = seed;
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f64::from(state) / f64::from(u32::MAX) - 0.5
    }
}

pub(super) fn generate(scene: Scene, seed: u32) -> Vec<Parts> {
    let mut random = white(seed);
    let mut poles = [[0.; 2]; 4];
    let alpha = 1. - (-TAU * 4000. / RATE as f64).exp();
    let mut data = Vec::with_capacity(2 * RATE);
    for n in 0..2 * RATE {
        let t = n as f64 / RATE as f64;
        let sine = (TAU * 443. * t).sin();
        let beat = (TAU * 459. * t).sin();
        let wobble = (TAU * 437. * t + 2. * (TAU * 5. * t).sin()).sin();
        let glide = (TAU * (200. + 500. * t) * t).sin();
        let body = match scene {
            Scene::Steady | Scene::Colored | Scene::Bursts => [sine, 0.7 * sine],
            Scene::Beating => [sine + beat, 0.8 * sine + beat],
            Scene::Vibrato => [wobble, 0.7 * wobble],
            Scene::Sweep => [glide, 0.7 * glide],
            Scene::Dense => [sine + wobble + glide, beat - wobble + 0.7 * glide],
        };
        let mut texture = [random(), random()];
        if matches!(scene, Scene::Colored | Scene::Dense) {
            for pole in &mut poles {
                for (x, state) in texture.iter_mut().zip(pole) {
                    *state += alpha * (*x - *state);
                    *x = *state;
                }
            }
        }
        let attack = if matches!(scene, Scene::Bursts | Scene::Dense) {
            // Deliberately not synchronized to the analysis hop.
            let envelope = (-((n % 8011) as f64) / 128.).exp();
            [envelope * random(), envelope * random()]
        } else {
            [0.; 2]
        };
        data.push(Parts([body, attack, texture]));
    }

    // Equal per-channel mean square for the pitched and diffuse stems
    // averaged over the two channels. Bursts are sparse and use lower RMS.
    for (index, rms) in [0.08, 0.03, 0.08].into_iter().enumerate() {
        let energy = data
            .iter()
            .map(|s| s.0[index].iter().map(|x| x * x).sum::<f64>())
            .sum::<f64>();
        if energy > 0. {
            let gain = rms * (2. * data.len() as f64 / energy).sqrt();
            for frame in &mut data {
                frame.0[index] = frame.0[index].map(|x| gain * x);
            }
        }
    }
    data
}
