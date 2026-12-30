//! Streaming and detector response regressions for both texture models.

use airwindows_texture::{Detector, Texture, latency_frames};
use std::f64::consts::TAU;

const DETECTORS: [Detector; 2] = [Detector::Phase, Detector::Kalman];
const SOLO: [[f64; 3]; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
const RATE: f64 = 48_000.;
const MEMORY: f64 = 85.;
const EDIT: [f64; 3] = [0.2, 1.9, 0.6];

fn stimulus(i: usize) -> [f64; 2] {
    let t = i as f64 / RATE;
    [
        0.5 * (TAU * 596.0 * t).sin() + if i % 433 == 37 { 0.5 } else { 0.0 },
        0.3 * (TAU * (127.0 + 12_000. * t) * t).cos(),
    ]
}

fn close(a: [f64; 2], b: [f64; 2]) {
    assert!(
        (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) < 1e-12,
        "{a:?} != {b:?}"
    );
}

#[test]
fn delay_and_nonunity_gain_match_at_every_size() {
    for model in DETECTORS {
        let mut texture = Texture::new(RATE, model);
        for (rate, expected) in [
            (44_100., 1024),
            (48_000., 1024),
            (88_200., 2048),
            (96_000., 2048),
            (176_400., 4096),
            (192_000., 4096),
        ] {
            assert_eq!(latency_frames(rate), expected);
            let delay = expected as usize;
            for gain in [1., 0.25] {
                texture.set_rate(rate);
                texture.reset();
                for i in 0..delay * 3 {
                    let reference = i.checked_sub(delay).map_or([0.; 2], stimulus);
                    let out = texture.process(stimulus(i), MEMORY, [gain; 3]);
                    if gain == 1.0 {
                        assert_eq!(out, reference);
                    } else {
                        close(out, reference.map(|x| x * gain));
                    }
                }
            }
        }
    }
}

#[test]
fn separate_solos_recombine_under_memory_automation() {
    for model in DETECTORS {
        let mut processors = SOLO.map(|_| Texture::new(RATE, model));
        let delay = latency_frames(RATE) as usize;
        for i in 0..delay * 16 {
            let memory = if i % 599 < 79 { 15. } else { 500. };
            let mut sum = [0.; 2];
            for (processor, solo) in processors.iter_mut().zip(SOLO) {
                let [l, r] = processor.process(stimulus(i), memory, solo);
                sum[0] += l;
                sum[1] += r;
            }
            close(sum, i.checked_sub(delay).map_or([0.; 2], stimulus));
        }
    }
}

#[test]
fn hard_pan_and_polarity_are_preserved_in_both_channels() {
    for model in DETECTORS {
        for balance in [0., 0.3, -1.] {
            let mut processor = Texture::new(RATE, model);
            for i in 0..8_192 {
                let x = stimulus(i)[0];
                let [l, r] = processor.process([x, balance * x], MEMORY, EDIT);
                close([l, r], [l, balance * l]);
            }
        }
    }
}

#[test]
fn reset_and_block_rate_checks_preserve_the_timeline_without_allocations() {
    for model in DETECTORS {
        let mut processor = Texture::new(RATE, model);
        let mut replay = Texture::new(RATE, model);
        let info = allocation_counter::measure(|| {
            for rate in [RATE, 192_000., 96_000., 44_100.] {
                processor.set_rate(rate);
                replay.set_rate(rate);
                for i in 0..811 {
                    processor.process(stimulus(i), 15., SOLO[1]);
                }
                processor.reset();
                for i in 0..8192 {
                    if i % 53 == 0 {
                        processor.set_rate(rate);
                    }
                    let gains = if i < 1700 { [1.; 3] } else { EDIT };
                    assert_eq!(
                        processor.process(stimulus(i), MEMORY, gains),
                        replay.process(stimulus(i), MEMORY, gains)
                    );
                }
            }
        });
        assert_eq!(info.count_total, 0);
        assert_eq!(info.count_current, 0);
    }
}

#[test]
fn invalid_and_extreme_values_do_not_poison_the_stream() {
    for model in DETECTORS {
        let mut processor = Texture::new(RATE, model);
        for i in 0..8192 {
            let (input, gains) = match i {
                0..1024 => ([f64::NAN, f64::INFINITY], [2.; 3]),
                1024..2048 => ([f64::from(f32::MAX), -0.25], EDIT),
                2048..3072 => (stimulus(i), [f64::MAX, f64::NAN, -f64::INFINITY]),
                _ => ([0.; 2], SOLO[2]),
            };
            let y = processor.process(input, f64::NAN, gains);
            assert!(y.into_iter().all(f64::is_finite));
            if i >= 6144 {
                assert_eq!(y, [0.; 2]);
            }
        }
    }
}

#[test]
fn isolated_click_has_no_delayed_repeat_in_either_detector() {
    let delay = latency_frames(RATE) as usize;
    for model in DETECTORS {
        for offset in [0, 85, 255] {
            let mut processor = Texture::new(RATE, model);
            let mut hit = 0.;
            for i in 0..4 * delay {
                let input = if i == delay + offset { 1. } else { 0. };
                let y = processor.process([input, 0.], MEMORY, SOLO[1]);
                if i == 2 * delay + offset {
                    hit = y[0];
                } else {
                    close(y, [0.; 2]);
                }
            }
            assert!(hit > 0.5 && hit <= 1.0, "{model:?} {offset} {hit}");
        }
    }
}

fn noise() -> impl FnMut() -> f64 {
    let mut state = 1_u32;
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f64::from(state) / f64::from(u32::MAX) - 0.5
    }
}

// Measure the input-aligned projection of each solo over the steady tail.
fn fractions(model: Detector, data: &[[f64; 2]]) -> [f64; 3] {
    let mut processors = SOLO.map(|_| Texture::new(RATE, model));
    let delay = latency_frames(RATE) as usize;
    let mut energy = 0.;
    let mut scores = [0.; 3];
    for (i, &frame) in data.iter().enumerate() {
        let reference = if i > data.len() / 2 {
            data[i - delay][0]
        } else {
            0.
        };
        energy += reference * reference;
        for ((proc, solo), score) in processors.iter_mut().zip(SOLO).zip(&mut scores) {
            *score += reference * proc.process(frame, MEMORY, solo)[0];
        }
    }
    scores.map(|score| score / energy)
}

#[test]
fn pitched_energy_and_filtered_noise_reach_different_controls() {
    let tone: Vec<_> = (0..48_000)
        .map(|i| [(TAU * 440.0 * f64::from(i) / RATE).sin(); 2])
        .collect();
    let mut random = noise();
    let mut low = [0.; 2];
    let filtered: Vec<_> = (0..48_000)
        .map(|_| {
            for x in &mut low {
                *x += 0.3 * (random() - *x);
            }
            low
        })
        .collect();
    for model in DETECTORS {
        let tonal = fractions(model, &tone);
        let diffuse = fractions(model, &filtered);
        println!("{model:?} sustained {tonal:.4?} filtered noise {diffuse:.4?}");
        assert!(tonal[0] > 0.95, "{model:?} {tonal:?}");
        assert!(diffuse[2] > 0.7, "{model:?} {diffuse:?}");
    }
}

#[test]
fn the_two_priors_produce_distinct_output() {
    let [mut phase, mut kalman] = DETECTORS.map(|d| Texture::new(RATE, d));
    let mut peak: f64 = 0.;
    for i in 0..24000 {
        let body = |proc: &mut Texture| proc.process(stimulus(i), MEMORY, SOLO[0])[0];
        peak = peak.max((body(&mut phase) - body(&mut kalman)).abs());
    }
    assert!(peak > 0.01, "{peak}");
}

#[test]
fn fading_material_tracks_level_and_then_flushes() {
    let stop = 24_000;
    let delay = latency_frames(RATE) as usize;
    let scale = 1. / 65_536.;
    for model in DETECTORS {
        let mut normal = Texture::new(RATE, model);
        let mut quiet = Texture::new(RATE, model);
        for i in 0..stop + 3 * delay {
            // Cross the detector floor after a long decay, then stop entirely.
            let amplitude = if i < stop {
                10.0_f64.powf(-30. * i as f64 / stop as f64)
            } else {
                0.
            };
            let x = stimulus(i).map(|sample| sample * amplitude);
            let a = normal.process(x, MEMORY, EDIT);
            let b = quiet.process(x.map(|s| s * scale), MEMORY, EDIT);
            close(a, b.map(|s| s / scale));
            if i >= stop + 2 * delay {
                assert_eq!(a, [0.; 2]);
                assert_eq!(b, [0.; 2]);
            }
        }
    }
}

#[test]
fn attack_only_edits_match_across_detectors() {
    let [mut phase, mut kalman] = DETECTORS.map(|d| Texture::new(RATE, d));
    for i in 0..8192 {
        let gains = if i < 3000 { SOLO[1] } else { [1.0, 1.8, 1.] };
        let edit = |p: &mut Texture| p.process(stimulus(i), MEMORY, gains);
        assert_eq!(edit(&mut phase), edit(&mut kalman));
    }
}

#[test]
fn octave_rate_changes_keep_the_response_in_physical_time() {
    fn material(t: f64) -> [f64; 2] {
        let onset = 1. - (-t * 100.).exp();
        [
            onset * (TAU * (350. + 430. * t) * t).sin(),
            onset * (TAU * 413. * t).cos(),
        ]
    }
    for rate in [44_100., 48_000.] {
        for model in DETECTORS {
            let mut low = Texture::new(rate, model);
            let mut high = Texture::new(rate * 4., model);
            let mut error = 0.;
            let mut energy = 0.;
            for i in 0..8192 {
                let t = f64::from(i) / rate;
                let sample = material(t);
                let a = low.process(sample, MEMORY, EDIT);
                let b = high.process(sample, MEMORY, EDIT);
                for j in 1..4 {
                    high.process(material(t + f64::from(j) / (4. * rate)), MEMORY, EDIT);
                }
                for (x, y) in a.into_iter().zip(b) {
                    error += (x - y).powi(2);
                    energy += x * x;
                }
            }
            assert!(
                error / energy < 1e-8,
                "{model:?} {rate} ratio {}",
                error / energy
            );
        }
    }
}

#[test]
fn the_shared_mask_commutes_with_mid_side_conversion() {
    fn mid_side([left, right]: [f64; 2]) -> [f64; 2] {
        [left + right, left - right].map(|x| x * std::f64::consts::FRAC_1_SQRT_2)
    }
    for model in DETECTORS {
        let mut stereo = Texture::new(RATE, model);
        let mut encoded = Texture::new(RATE, model);
        for i in 0..16384 {
            let x = stimulus(i);
            let a = mid_side(stereo.process(x, MEMORY, EDIT));
            let b = encoded.process(mid_side(x), MEMORY, EDIT);
            close(a, b);
        }
    }
}

// Strong Body boost, Attack down 9 dB and Texture down 18 dB.
const ROUNDED: [f64; 3] = [2., 0.355, 0.126];

#[test]
fn phase_keeps_steady_hiss_diffuse() {
    for mono in [false, true] {
        check_hiss(mono);
    }
}

fn check_hiss(mono: bool) {
    use rustfft::{FftPlanner, num_complex::Complex64};

    // Spurious whistles concentrate energy in a few bins. The normalized
    // second moment of bin power is about two for white noise, regardless
    // of its level. Separately require at least 10 dB of noise rejection.
    const SIZE: usize = 1024;
    let fft = FftPlanner::new().plan_fft_forward(SIZE);
    let mut frame = vec![Complex64::ZERO; SIZE];
    let mut phase = Texture::new(RATE, Detector::Phase);
    let mut random = noise();
    let mut concentration = 0.;
    let mut dry = 0.;
    let mut wet = 0.;
    for block in 0..72 {
        for (i, z) in frame.iter_mut().enumerate() {
            let left = random();
            let input = [left, if mono { left } else { random() }];
            let y = phase.process(input, 32., ROUNDED)[0];
            dry += input[0].powi(2);
            wet += y * y;
            let window = 0.5 - 0.5 * (TAU * i as f64 / (SIZE - 1) as f64).cos();
            *z = Complex64::new(window * y, 0.);
        }
        if block < 24 {
            continue;
        }
        fft.process(&mut frame);
        // Exclude DC and stop just below 19 kHz.
        let band = &frame[1..400];
        let total: f64 = band.iter().map(Complex64::norm_sqr).sum();
        let squares: f64 = band.iter().map(|z| z.norm_sqr().powi(2)).sum();
        concentration += band.len() as f64 * squares / total.powi(2);
    }
    let mean = concentration / 48.;
    assert!(mean < 2.8, "mono={mono}, spectral concentration {mean}");
    assert!(
        wet < 0.1 * dry,
        "mono={mono}, noise energy ratio {}",
        wet / dry
    );
}

#[test]
fn phase_limits_sidebands_on_nearby_sustained_tones() {
    use rustfft::{FftPlanner, num_complex::Complex64};

    // A steady cluster inside a few analysis bins can make the gain follow
    // the beat. Use a longer, integer-period measurement to distinguish
    // modulation products from the original frequencies without leakage.
    const SIZE: usize = 8192;
    const TONES: [usize; 3] = [75, 81, 86];
    let mut phase = Texture::new(RATE, Detector::Phase);
    let mut frame = vec![Complex64::ZERO; SIZE];
    for i in 0..6 * SIZE {
        let t = TAU * (i % SIZE) as f64 / SIZE as f64;
        let x: f64 = TONES
            .iter()
            .enumerate()
            .map(|(j, &k)| 0.1 * (t * k as f64 + 1.7 * j as f64).sin())
            .sum();
        frame[i % SIZE].re = phase.process([x; 2], 32., ROUNDED)[0];
    }
    FftPlanner::new().plan_fft_forward(SIZE).process(&mut frame);
    let total: f64 = frame.iter().map(Complex64::norm_sqr).sum();
    let tones: f64 = TONES.iter().map(|&k| 2. * frame[k].norm_sqr()).sum();
    let leakage = (total - tones) / tones;
    assert!(leakage < 0.0032, "sideband power ratio {leakage}");
}

#[test]
fn phase_keeps_bass_and_its_nyquist_mirror_in_body() {
    // The positive and negative frequency lobes overlap at the edges.
    for hz in [25., 40., RATE / 2. - 40., RATE / 2. - 25.] {
        let tone: Vec<_> = (0..48_000)
            .map(|i| [(TAU * hz * f64::from(i) / RATE).sin(); 2])
            .collect();
        let scores = fractions(Detector::Phase, &tone);
        assert!(scores[0] > 0.95, "{hz} Hz {scores:?}");
    }
}

#[test]
fn phase_keeps_off_grid_impulses_local_under_extreme_edits() {
    let delay = latency_frames(RATE) as usize;
    let mut phase = Texture::new(RATE, Detector::Phase);
    for offset in [0, 37, 85, 255] {
        phase.reset();
        for i in 0..4 * delay {
            let x = if i == delay + offset { 1. } else { 0. };
            let y = phase.process([x, 0.], 32., ROUNDED);
            if i != 2 * delay + offset {
                close(y, [0.; 2]);
            }
        }
    }
}

#[test]
fn phase_keeps_a_repeated_note_in_body_after_the_attack() {
    // A pluck at a zero crossing reinforces a quiet note of the same pitch.
    // Measure how much of the decay survives in Body 75–195 ms later.
    let mut phase = Texture::new(RATE, Detector::Phase);
    let delay = latency_frames(RATE) as usize;
    let note = |i: usize| {
        let t = i as f64 / RATE;
        let gain = if t < 0.25 {
            0.002
        } else {
            0.4 * (-(t - 0.25) / 0.12).exp()
        };
        gain * (TAU * 440. * t).sin()
    };
    let mut energy = 0.;
    let mut projection = 0.;
    let start = (0.325 * RATE) as usize + delay;
    let end = (0.445 * RATE) as usize + delay;
    for i in 0..end {
        let body = phase.process([note(i); 2], 240., SOLO[0])[0];
        if i >= start {
            let dry = note(i - delay);
            energy += dry * dry;
            projection += dry * body;
        }
    }
    let fraction = projection / energy;
    assert!(fraction > 0.92, "Body share {fraction}");
}

#[test]
fn phase_retains_the_same_history_when_leaving_neutral() {
    // The frequency fit is skipped at equal Body and Texture gains. That
    // shortcut must leave the next edit with the same history as an
    // always-active fit, even when the switch falls inside an analysis hop.
    let delay = latency_frames(RATE) as usize;
    let change = 11 * delay + 83;
    // The hop straddling the switch has different averaged controls.
    // Its output window must finish before the two streams can match.
    let compare_from = change.next_multiple_of(delay / 4) + delay;
    let mut neutral = Texture::new(RATE, Detector::Phase);
    let mut edited = Texture::new(RATE, Detector::Phase);
    for i in 0..change + 4 * delay {
        let gains = if i < change { [1.; 3] } else { ROUNDED };
        let a = neutral.process(stimulus(i), 32., gains);
        let b = edited.process(stimulus(i), 32., ROUNDED);
        if i >= compare_from {
            assert_eq!(a, b);
        }
    }
}
