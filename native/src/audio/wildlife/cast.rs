//! Short, non-looping warnings. The authoritative pose starts a warning,
//! but only a witnessed release can trigger the impact. The mixer never
//! schedules a future hit that would survive interruption or scene reset.
use super::{ActorView, Creature::*, sample_clip};
use rustcraft_survival::life::{Body, MobSignal, Spell, Weapon};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Cast {
    Gather,
    Lock,
    Charge,
    Charm,
    Raise,
    Stock,
    Crank,
    Latch,
    Inhale,
    Warn,
    Skull,
    Snap,
    Boom,
}

pub(super) fn event(e: &ActorView, old: MobSignal, elapsed: u64) -> Option<Cast> {
    use MobSignal::{Draw, Strike};
    if elapsed == 0 || e.health == 0 {
        return None;
    }
    let Body::Creature(kind) = e.body else {
        return None;
    };
    match e.mob_signal() {
        Draw(n) if matches!(kind, Pillager | Piglin) && e.weapon() == Weapon::Crossbow => {
            // Load takes 25 ticks. On the shared 0..20 pose scale the
            // first samples at 20%, 50% and completion are 4, 10 and 20.
            // A client joining a held pose has witnessed no loading.
            let Draw(prev) = old else { return None };
            [(20, Cast::Latch), (10, Cast::Crank), (4, Cast::Stock)]
                .into_iter()
                .find_map(|(at, cue)| (prev < at && n >= at).then_some(cue))
        }
        Draw(n) if !matches!(old, Draw(_)) => match kind {
            Breeze if u64::from(n) * 15 / 20 < elapsed => Some(Cast::Inhale),
            Ghast if u64::from(n) * 9 / 20 < elapsed => Some(Cast::Warn),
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
    // These original effects were
    // made for RustCraft with OpenAI Sound, trimmed, faded and levelled.
    fn clip(self) -> (&'static [u8], f32, f32) {
        match self {
            Self::Gather => (include_bytes!("cast/grit.ulaw"), 1.38, 1.54),
            Self::Lock => (include_bytes!("cast/grit.ulaw"), 0.72, 1.36),
            Self::Charge => (include_bytes!("cast/rumble.ulaw"), 1., 1.24),
            Self::Raise => (include_bytes!("cast/shale.ulaw"), 1., 0.9),
            Self::Charm => (include_bytes!("cast/mirror.ulaw"), 1., 0.91),
            Self::Stock => (include_bytes!("launch/stock.ulaw"), 1., 0.38),
            Self::Crank => (include_bytes!("launch/crank.ulaw"), 1., 0.35),
            Self::Latch => (include_bytes!("launch/latch.ulaw"), 1., 0.44),
            Self::Inhale => (include_bytes!("launch/inhale.ulaw"), 1., 0.28),
            Self::Warn => (include_bytes!("launch/warn.ulaw"), 1.32, 0.42),
            Self::Skull => (include_bytes!("launch/skull.ulaw"), 1., 0.48),
            Self::Snap => (include_bytes!("cast/fang.ulaw"), 1., 0.72),
            Self::Boom => (include_bytes!("cast/boom.ulaw"), 1., 1.45),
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
