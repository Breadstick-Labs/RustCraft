//! One live transition per impulse. A push by itself is silent. The
//! impact plays at the new contact, even after a missed snapshot.
use super::{Creature, Creature::*, Entity, Sound, Voice, cast::sample_clip};
use rustcraft_survival::life::{CubePulse, MobSignal};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum Contact {
    Jump,
    Land,
    Bounce,
    Swallow,
    Expel,
}

pub(super) fn level(e: &Entity, young: bool) -> f32 {
    0.4 * f32::from(e.cube_size().unwrap_or(if young { 1 } else { 2 }))
}

pub(super) fn event(
    e: &Entity,
    kind: Creature,
    before: u8,
    old: MobSignal,
    elapsed: u64,
) -> Option<Sound> {
    if e.health == 0 || elapsed == 0 {
        return None;
    }
    let full = kind.swallowed(e.fleece).is_some();
    if kind == SulfurCube {
        if full
            && matches!(e.mob_signal(), MobSignal::Fuse(_))
            && !matches!(old, MobSignal::Fuse(_))
        {
            return Some(Sound::Hiss);
        }
        if full != kind.swallowed(before).is_some() {
            return Some(Sound::Contact(if full {
                Contact::Swallow
            } else {
                Contact::Expel
            }));
        }
    }
    let edge = e.cube_pulse().filter(|p| u64::from(p.age()) < elapsed)?;
    Some(Sound::Contact(match edge {
        CubePulse::Jump(_) => Contact::Jump,
        CubePulse::Land(_) if full => Contact::Bounce,
        CubePulse::Land(_) => Contact::Land,
    }))
}

/// Original OpenAI Sound effects for RustCraft, edited and faded as
/// signed little-endian 12 kHz mono. Reuse variations of the material
/// contacts for damage, with distinct attacks for the final split.
pub(super) fn samples(v: Voice, gain: f32) -> Option<Vec<f32>> {
    use Contact::*;
    let spring = &include_bytes!("cube/spring.pcm")[..];
    let wet = &include_bytes!("cube/slap.pcm")[..];
    let grit = &include_bytes!("cube/grit.pcm")[..];
    let crust = &include_bytes!("cube/crust.pcm")[..];
    let rock = &include_bytes!("cube/rock.pcm")[..];
    let swallow = &include_bytes!("cube/gulp.pcm")[..];
    let eject = &include_bytes!("cube/eject.pcm")[..];
    let hiss = &include_bytes!("cube/fuse.pcm")[..];
    let pitch = if v.young { 1.4 } else { 0.8 };
    let spread = ((v.seed & 255) as f32 - ((v.seed >> 8) & 255) as f32) / 255.;
    let variation = 1. + 0.2 * spread;
    let (data, rate, level) = match (v.kind, v.sound) {
        (SulfurCube, Sound::Hiss) => (hiss, 1., 0.76),
        (SulfurCube, Sound::Contact(Swallow)) => (swallow, 0.95 * variation, 0.86),
        (SulfurCube, Sound::Contact(Expel)) => (eject, variation, 0.75),
        (SulfurCube, Sound::Contact(Bounce)) => (rock, variation, 0.84),
        (Slime, Sound::Contact(Jump)) => (spring, pitch * variation, 0.73),
        (Slime, Sound::Contact(Land)) => (wet, 1.25 * variation, 0.66),
        (MagmaCube, Sound::Contact(Jump)) => (grit, pitch * variation, 0.84),
        (MagmaCube, Sound::Contact(Land)) => (crust, 1.25 * variation, 0.86),
        (SulfurCube, Sound::Contact(Jump)) => (eject, pitch * variation, 0.67),
        (SulfurCube, Sound::Contact(Land)) => (grit, 1.25 * variation, 0.82),
        (Slime, Sound::Hurt) => (wet, pitch * variation, 0.43),
        (Slime, Sound::Lost) => (swallow, pitch * variation, 0.68),
        (MagmaCube, Sound::Hurt) => (rock, pitch * variation, 0.65),
        (MagmaCube, Sound::Lost) => (crust, (pitch + 0.05) * variation, 0.68),
        (SulfurCube, Sound::Hurt) => (eject, pitch * variation, 0.43),
        (SulfurCube, Sound::Lost) => (grit, (pitch + 0.05) * variation, 0.66),
        _ => return None,
    };
    let mut clip = sample_clip(data, rate, gain * level);
    clip[0] = 0.;
    clip.truncate(clip.len() & !1);
    clip.push(0.);
    Some(clip)
}
