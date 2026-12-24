//! Short, non-looping warnings. The authoritative pose starts a warning,
//! but only a witnessed release can trigger the impact. The mixer never
//! schedules a future hit that would survive interruption or scene reset.
use super::{Creature::*, Entity};
use rustcraft_survival::life::{Body, MobSignal, Spell};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Cast {
    Gather,
    Lock,
    Charge,
    Charm,
    Raise,
    Skull,
    Snap,
    Boom,
}

pub(super) fn event(e: &Entity, old: MobSignal, elapsed: u64) -> Option<Cast> {
    use MobSignal::{Draw, Strike};
    if elapsed == 0 || e.health == 0 {
        return None;
    }
    let Body::Creature(kind) = e.body else {
        return None;
    };
    match e.mob_signal() {
        Draw(_) if !matches!(old, Draw(_)) => match kind {
            Guardian | ElderGuardian if e.beam_line().is_some() => Some(Cast::Lock),
            Warden if e.beam_line().is_some() => Some(Cast::Charge),
            Evoker | Illusioner if e.spell().is_some() => Some(Cast::Gather),
            _ => None,
        },
        Strike(age) if u64::from(age) < elapsed && !matches!(old, Strike(_)) => match kind {
            Warden if e.beam_line().is_some() => Some(Cast::Boom),
            Evoker | Illusioner => match e.spell()? {
                Spell::Fangs | Spell::Summon => Some(Cast::Raise),
                Spell::Mirror | Spell::Blind | Spell::Dye => Some(Cast::Charm),
            },
            Wither => Some(Cast::Skull),
            _ => None,
        },
        _ => None,
    }
}

impl Cast {
    // Mono signed little-endian 12 kHz. These six original effects were
    // made for RustCraft with OpenAI Sound, trimmed, faded and levelled.
    fn clip(self) -> (&'static [u8], f32, f32) {
        match self {
            Self::Gather => (include_bytes!("cast/grit.pcm"), 1.38, 1.54),
            Self::Lock => (include_bytes!("cast/grit.pcm"), 0.72, 1.36),
            Self::Charge => (include_bytes!("cast/rumble.pcm"), 1., 1.24),
            Self::Raise => (include_bytes!("cast/shale.pcm"), 1., 0.9),
            Self::Charm => (include_bytes!("cast/mirror.pcm"), 1., 0.91),
            Self::Skull => (include_bytes!("cast/shale.pcm"), 0.69, 1.),
            Self::Snap => (include_bytes!("cast/fang.pcm"), 1., 0.72),
            Self::Boom => (include_bytes!("cast/boom.pcm"), 1., 1.45),
        }
    }

    pub(super) fn samples(self, seed: u32, gain: f32) -> Vec<f32> {
        let (data, rate, level) = self.clip();
        // Keep the end of the low warning ahead of the 35-tick release.
        let pitch = match self {
            Self::Charge => 1.,
            Self::Snap => 0.85 + 0.20 * ((seed & 255) as f32 / 255.),
            _ => 0.955 + 0.09 * ((seed & 255) as f32 / 255.),
        };
        sample_clip(data, rate * pitch, gain * level)
    }
}

/// Linear playback of a signed 12 kHz mono recording into the 24 kHz mixer.
pub(super) fn sample_clip(data: &[u8], rate: f32, gain: f32) -> Vec<f32> {
    let frames = data.as_chunks::<2>().0;
    let step = rate * 0.5;
    let scale = gain / 32768.;
    let count = ((frames.len() - 1) as f32 / step).floor() as usize;
    (0..count)
        .map(|i| {
            let pos = i as f32 * step;
            let j = pos as usize;
            let a = f32::from(i16::from_le_bytes(frames[j]));
            let b = f32::from(i16::from_le_bytes(frames[j + 1]));
            (a + (b - a) * (pos - j as f32)) * scale
        })
        .collect()
}
