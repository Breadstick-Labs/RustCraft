//! Dry, irregular bone impacts and a separate bowstring transient.
//! Generated at the mixer rate, with no samples or shared playback state.
use super::*;

pub(super) fn render(voice: Voice, gain: f32) -> Vec<f32> {
    let mut seed = voice.seed;
    let scale = if voice.young { 1.28 } else { 1. };
    let tune = scale * (1. + 0.105 * noise(&mut seed));
    let mut samples = if voice.sound == Sound::Release {
        match voice.kind {
            Drowned | Frostbite | Blaze | Ghast | Witch | Shulker | Breeze => {
                cast(&mut seed, tune, voice.kind == Drowned)
            }
            _ => release(&mut seed, tune),
        }
    } else {
        rattle(&mut seed, voice.kind, voice.sound, tune)
    };
    let peak = samples.iter().fold(0.001_f32, |p, s| p.max(s.abs()));
    let level = if voice.sound == Sound::Idle {
        0.14
    } else {
        0.29
    };
    for sample in &mut samples {
        *sample *= level / peak * gain;
    }
    samples
}

// A fork rings after the air stroke. Thrown ice has a shorter, brighter
// puff with a crystalline attack. Both start inside the release sample.
fn cast(seed: &mut u32, tune: f32, fork: bool) -> Vec<f32> {
    let duration = if fork { 1.18 } else { 0.475 };
    let delay = if fork { 0.01 } else { 0.023 };
    let mut wind = Band::new(if fork { 1200. } else { 2240. } * tune, 1150.);
    let mut pop = Band::new(if fork { 473. } else { 675. } * tune, 158.);
    let mut phase = 0.;
    (0..=(duration * RATE) as usize)
        .map(|i| {
            let t = (i as f32 / RATE - delay).max(0.);
            let gate = (t * 150.).min(1.) * (1. - t / (duration - delay)).max(0.).powi(2);
            let brush = wind.sample(noise(seed));
            let hit = pop.sample(noise(seed));
            phase += TAU
                * tune
                * if fork {
                    725. + 116. / (1. + t * 34.)
                } else {
                    379. + 668. / (1. + t * 26.)
                }
                / RATE;
            let tones = if fork {
                phase.sin() + 0.39 * (2.107 * phase).sin()
            } else {
                phase.sin() * 0.42
            };
            gate * ((0.54 * brush + hit) * (-22. * t).exp() + 0.21 * tones * (-6.5 * t).exp())
        })
        .collect()
}

fn release(seed: &mut u32, tune: f32) -> Vec<f32> {
    let mut wind = Band::new(1460. * tune, 980.);
    let mut whack = Band::new(495. * tune, 172.);
    let mut string = 0.;
    (0..=11_400)
        .map(|i| {
            let t = i as f32 / RATE;
            let air = wind.sample(noise(seed));
            let wood = whack.sample(noise(seed));
            // A short brush leads the louder snap. The string loses
            // tension fastest just after the fingers open.
            let age = (t - 0.032).max(0.);
            let snap = (age * 120.).min(1.) * (1. - age * 9.).max(0.).powi(5);
            string += TAU * tune * (131. + 326. / (1. + 68. * age)) / RATE;
            let tail = (1. - age * 2.5).max(0.).powi(4) * (age * 80.).min(1.);
            air * arch(t * 10.) * 0.055
                + snap * (0.65 * wood + 0.52 * string.sin())
                + tail * (0.036 * string.sin() + 0.027 * air)
        })
        .collect()
}

fn rattle(seed: &mut u32, kind: Creature, sound: Sound, tune: f32) -> Vec<f32> {
    let (size, drift, body) = match kind {
        Stray => (1.20, 0.50, 1830.),
        Bogged => (0.84, 0.26, 830.),
        _ => (1., 0.08, 1280.),
    };
    // Irregularly spaced contacts cluster into steps, idle shifting,
    // a sharp blow, or a loose cascade as the whole frame falls.
    let (ms, hits, spacing, decay) = match sound {
        Sound::Motion => (360, 4, 0.059, 0.09),
        Sound::Idle => (610, 5, 0.093, 0.145),
        Sound::Lost => (950, 12, 0.061, 0.136),
        _ => (520, 6, 0.052, 0.112),
    };
    let mut out = vec![0.; ms * 24];
    let mut at = 0.;
    for hit in 0..hits {
        let index = (at * RATE) as usize;
        let pitch = tune * (1. + 0.25 * noise(seed));
        let weight = match sound {
            Sound::Motion if hit == 1 => 1.4,
            Sound::Idle => 0.33 + 0.14 * hit as f32,
            _ => 1. - 0.78 * hit as f32 / hits as f32,
        };
        let mut ring = Band::new(body * pitch, 88.);
        let mut click = Band::new(3550. * pitch, 1980.);
        let mut wash = Band::new(560. * pitch, 390.);
        let length = (RATE * decay * size) as usize;
        for (i, sample) in out.iter_mut().skip(index).take(length).enumerate() {
            let t = i as f32 / length as f32;
            let tap = (1. - t).powi(4) * (t * 90.).min(1.);
            let source = noise(seed);
            let air = wash.sample(source) * arch(t) * drift;
            let impact = ring.sample(source) * 2.8 + click.sample(source);
            *sample += weight * (impact * tap + air);
        }
        at += spacing * (1. + 0.32 * noise(seed));
    }
    out.push(0.);
    out
}
