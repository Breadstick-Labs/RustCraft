//! Short release recordings. Start once at the transition, independent of
//! projectile lifetime, renderer frame rate and observer interpolation.
use super::{Creature::*, Sound, Voice, cast::sample_clip};

pub(super) fn samples(voice: Voice, gain: f32) -> Option<Vec<f32>> {
    use Sound::*;
    let (clip, level): (&[u8], f32) = match (voice.kind, voice.sound) {
        (Drowned, Release) => (include_bytes!("launch/fork.pcm"), 0.29),
        (Frostbite, Release) => (include_bytes!("launch/ice.pcm"), 0.29),
        (Pillager | Piglin, Release) => (include_bytes!("launch/bolt.pcm"), 0.32),
        (Witch, Release) => (include_bytes!("launch/phial.pcm"), 0.26),
        (Shulker, Release) => (include_bytes!("launch/shell.pcm"), 0.34),
        (Blaze | Ghast, Release) => (include_bytes!("launch/ember.pcm"), 0.23),
        (Breeze, Release) => (include_bytes!("launch/gust.pcm"), 0.28),
        (Llama | TraderLlama, Release) => (include_bytes!("launch/spit.pcm"), 0.26),
        (Parched, Idle) => (include_bytes!("launch/parched.pcm"), 0.18),
        (Parched, Hurt) => (include_bytes!("launch/chip.pcm"), 0.29),
        (Parched, Lost) => (include_bytes!("launch/scatter.pcm"), 0.34),
        (Parched, Motion) if voice.seed & 256 == 0 => (include_bytes!("launch/sand.pcm"), 0.24),
        (Parched, Motion) => (include_bytes!("launch/stone.pcm"), 0.24),
        _ => return None,
    };
    let variant = (voice.seed & 255) as f32 / 255.;
    // Reserve a constant mixer slot for thrown weapons. A brighter throw
    // finishes a little earlier with its full decay intact.
    let thrown = matches!(voice.kind, Drowned | Frostbite);
    let pitch = if thrown {
        1. + 0.07 * variant
    } else {
        0.945 + 0.11 * variant
    };
    let mut samples = sample_clip(clip, pitch, 1.);
    let peak = samples.iter().fold(0.001_f32, |p, s| p.max(s.abs()));
    for s in &mut samples {
        *s *= level / peak * gain;
    }
    if thrown {
        // One 12 kHz signed 16-bit sample becomes two 24 kHz mixer frames.
        samples.resize(clip.len(), 0.);
    }
    Some(samples)
}
