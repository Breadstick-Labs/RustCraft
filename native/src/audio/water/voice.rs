//! Short, original noise bursts and damped bubbles for both audio backends.
use super::Sound;
use crate::audio::{RATE, TAU};

pub(in crate::audio) fn render(sound: Sound, gain: f32, seed: u32) -> Vec<f32> {
    use Sound::*;
    let (seconds, droplets) = match sound {
        Enter => (0.44, 17),
        Leave => (0.31, 11),
        Stream => (0.4, 19),
        Immersion => (0.4, 2),
        Pop => (0.24, 2),
    };
    let mut state = seed.wrapping_mul(0x9e37_79b9);
    let mut random = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 8) as f32 / 16777216.
    };
    let mut out = vec![0.; (RATE * seconds) as usize];
    let (mut high, mut middle, mut low, mut deep) = (0., 0., 0., 0.);
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE;
        let n = random() * 2. - 1.;
        high += (n - high) * 0.67;
        middle += (high - middle) * 0.19;
        low += (middle - low) * 0.048;
        deep += (low - deep) * 0.032;
        let spray = high - middle;
        let wash = middle - low;
        *sample = match sound {
            Enter => 0.24 * spray * (-17. * t).exp() + (0.49 * wash + 0.66 * low) * (-7. * t).exp(),
            Leave => (0.15 * spray + 0.29 * wash) * (-10. * t).exp(),
            Stream => 0.058 * spray + 0.11 * wash + 0.09 * low,
            Immersion => 0.49 * deep + 0.12 * low,
            Pop => 0.13 * spray * (-38. * t).exp() + 0.5 * low * (-19. * t).exp(),
        };
    }
    // The first cavity is large on impact. Smaller, irregular droplets
    // follow it. A lava bubble collapses more slowly and at a lower pitch.
    for i in 0..droplets {
        let (start, hz, amplitude, decay) = match sound {
            Enter if i == 0 => (0., 104. + random() * 45., 0.14, 23.),
            Enter | Leave => (random() * 0.22, 440. + random() * 1850., 0.033, 73.),
            Stream => (random() * 0.38, 510. + random() * 1770., 0.017, 99.),
            Immersion => (random() * 0.33, 177. + random() * 201., 0.009, 38.),
            Pop => (
                i as f32 * 0.046,
                101. + random() * 72.,
                0.17 / (i + 1) as f32,
                34.,
            ),
        };
        let offset = (start * RATE) as usize;
        let length = (6. * RATE / decay) as usize;
        for (j, sample) in out[offset..].iter_mut().take(length).enumerate() {
            let t = j as f32 / RATE;
            let u = decay * t;
            let phase = TAU * hz * t * (1. + 0.19 * u);
            *sample += amplitude * (1. - (-18. * u).exp()) * (-u).exp() * phase.sin();
        }
    }
    let sustained = matches!(sound, Immersion | Stream);
    let length = out.len();
    for (i, sample) in out.iter_mut().enumerate() {
        let left = i.min(length - i - 1) as f32 / RATE;
        // Equal-power crossfade between uncorrelated ambience grains.
        let envelope = if sustained {
            (0.25 * TAU * (left / 0.1).min(1.)).sin()
        } else {
            (left / 0.003).min(1.)
        };
        *sample = sample.clamp(-0.48, 0.48) * gain * envelope;
    }
    out
}
