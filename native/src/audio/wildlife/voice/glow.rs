//! A glassy, submerged call. Two short resonances and a slower
//! ringing overtone ride a turbulent jet. Use simple phase increments
//! so the Web mixer does not need a transcendental per sample.
use super::*;

fn pitch(young: bool, seed: &mut u32) -> f32 {
    let center = if young { 1.5 } else { 1.0 };
    center + 0.1 * (noise(seed) + noise(seed))
}

fn duration(sound: Sound, seed: u32) -> f32 {
    // Several lengths and attacks per call, before pitch shifting.
    let choices: &[f32] = match sound {
        Sound::Idle => &[3.06, 3.24, 3.37, 3.47, 3.54],
        Sound::Lost => &[2.63, 2.82, 3.04],
        Sound::Squirt => &[2.67, 2.71, 2.74],
        _ => &[1.69, 1.78, 1.86, 1.93],
    };
    choices[seed as usize % choices.len()]
}

pub(super) fn render(v: Voice, gain: f32) -> Vec<f32> {
    let mut seed = v.seed;
    let pitch = pitch(v.young, &mut seed);
    let secs = duration(v.sound, v.seed);
    let frames = ((RATE * secs / pitch) as usize) & !1;
    let mut samples = Vec::with_capacity(frames + 1);
    let (base, glide, shimmer, jet, brightness) = match v.sound {
        Sound::Idle => (144., 32., 2., 0.66, 0.34),
        Sound::Lost => (190., -100., 1.75, 1.12, 0.56),
        Sound::Squirt => (241., -108., 1.875, 1.25, 0.95),
        _ => (241., -108., 1.875, 1.12, 1.1),
    };
    let step = pitch / RATE;
    let mut low = Band::new(344. * pitch, 194. * pitch);
    let mut high = Band::new(1820. * pitch, 1220. * pitch);
    let (mut carrier, mut harmonic, mut ripple, mut drip) = (0., 0., 0., 0.);
    let mut bubble = 733.;
    let mut flow = 13.4;
    let mut energy = 0.;
    let mut peak = 0_f32;
    for i in 0..=frames {
        let u = i as f32 / frames as f32;
        let t = u * secs;
        let hiss = noise(&mut seed);
        let first = arch(t * 2.8);
        let bottom = (1. - u).powi(6);
        let fade = match v.sound {
            Sound::Hurt => bottom * bottom,
            Sound::Squirt => bottom * (1. + 5. * arch((t - 0.14) * 1.1)),
            Sound::Lost => bottom,
            _ => bottom * (0.36 + 1.45 * arch((t - 0.15) * 1.5)),
        };
        // The twelfth-power hurt tail reaches subnormal amplitudes.
        // End its inaudible decay before it reaches the mixer, retaining
        // the same buffer length and the gain curve on every audible frame.
        if fade < 1e-14 {
            samples.push(0.);
            continue;
        }
        let envelope = (t * 45.).min(1.) * fade;
        let bend = if v.sound == Sound::Idle {
            arch(u * 1.4)
        } else {
            (3. * u).min(1.)
        };
        let note = base + glide * bend + 16. * first;
        carrier = (carrier + note * step).fract();
        harmonic = (harmonic + note * shimmer * step).fract();
        ripple += flow * step;
        if ripple >= 1. {
            ripple -= 1.;
            bubble = 705. + 310. * hiss;
            flow = 8.7 + 4.5 * noise(&mut seed);
        }
        drip = (drip + bubble * (1. + 0.24 * ripple) * step).fract();
        // Parabolic half waves meet at zero. A beat between the two
        // resonances lets the call recede between small rising bubbles.
        let wave = |p: f32| {
            let x = 2. * p - 1.;
            4. * x * (1. - x.abs())
        };
        let pulse = arch(ripple);
        let rush = if v.sound == Sound::Squirt {
            arch((t - 0.06) * 1.25)
        } else {
            0.
        };
        let stream = hiss * jet * (0.38 + 0.36 * first + 0.34 * rush + 0.85 * pulse);
        let ring = wave(carrier) * (0.12 + 0.16 * pulse) + wave(harmonic) * (0.19 + 0.07 * first);
        let bubbles = low.sample(stream + 0.13 * ring) + high.sample(stream) * brightness;
        let spray = stream * brightness * if v.sound == Sound::Squirt { 0.79 } else { 0.24 };
        let droplets = wave(drip) * arch(ripple * 2.8) * (0.16 + 0.21 * first);
        let x = envelope * (ring * (0.85 - 0.41 * brightness) + bubbles + spray + droplets);
        peak = peak.max(x.abs());
        energy += x * x;
        samples.push(x);
    }
    let rms = (energy / samples.len() as f32).sqrt();
    let level =
        ((if v.sound == Sound::Idle { 0.021 } else { 0.038 }) / rms).min(0.22 / peak) * gain;
    for s in &mut samples {
        *s *= level;
    }
    samples
}

#[test]
fn tuning_and_pitch_stay_in_their_own_age_bands() {
    for mut seed in 0..1024 {
        assert!((0.8..=1.2).contains(&pitch(false, &mut seed)));
        assert!((1.3..=1.7).contains(&pitch(true, &mut seed)));
    }
}
