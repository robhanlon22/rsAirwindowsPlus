//! Stereo-linked clipping and folding of a sliding spectrum.
use super::sliding::{Frame, Spectrum};

impl Spectrum {
    pub(super) fn tick(&mut self, input: Frame, ruin: f64) -> Frame {
        let n = self.grid.points();
        let mut sum = [0.; 2];
        let mut unchanged = true;
        self.advance(input, |bin, [cos, sin], weight| {
            let power = bin.power(0).max(bin.power(1));
            let scale = if power > 1. {
                unchanged = false;
                let radius = power.sqrt();
                if ruin > 0. {
                    let [a, b] = fold(radius, ruin);
                    for (ch, value) in sum.iter_mut().enumerate() {
                        let re = bin.re[ch] * cos + bin.im[ch] * sin;
                        let im = bin.im[ch] * cos - bin.re[ch] * sin;
                        *value += (weight / radius) * (a * re - b * im);
                    }
                    return;
                }
                weight / radius
            } else {
                weight
            };
            // Undo the rotation at the current sample only.
            for (ch, value) in sum.iter_mut().enumerate() {
                *value += scale * (bin.re[ch] * cos + bin.im[ch] * sin);
            }
        });
        if unchanged {
            input
        } else {
            sum.map(|x| (x / n as f64).clamp(-1., 1.))
        }
    }
}

// At half Ruin, excess magnitude folds between one and zero. Past halfway
// it follows a diamond in the complex plane, rotating both channels together.
// Convex interpolation keeps the multiplier inside the unit circle.
fn fold(radius: f64, ruin: f64) -> Frame {
    let phase = (radius - 1.) * 0.25;
    // The wet-input headroom and window bound keep phase in 0..2^28.
    let p = 4. * (phase - f64::from(phase as u32));
    let re = (p - 2.).abs() - 1.;
    let im = ((p - 1.).abs() - 2.).abs() - 1.;
    let amount = 2. * ruin;
    let turn = (amount - 1.).max(0.);
    [
        1. + amount.min(1.) * (re.abs() - 1.) + turn * (re - re.abs()),
        turn * im,
    ]
}
