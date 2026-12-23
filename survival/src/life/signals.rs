//! Pose information belongs to the visible copy only. On the wire the age
//! word is used by projectiles, but has no client-side clock semantics for
//! creatures. Tag those views so old snapshots read as neutral. Never alter
//! growth, saved ages, coats, or the schema of a scene.
use super::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MobSignal {
    #[default]
    Rest,
    Fuse(u8),
    Strike(u8),
    Draw(u8),
    Follow,
    Flee,
    Defeat(u8),
    Affection,
}
pub const DEATH_TICKS: u8 = 20;
const TAG: u32 = 0xc700_0000;

// The high bit of the view-only pose byte is independent of the pose.
// Keep the tag, yaw and countdown intact even for a burning archer.
const ON_FIRE: u32 = 1 << 15;

impl Entity {
    pub fn on_fire(&self) -> bool {
        self.age >> 24 == TAG >> 24
            && self.age & ON_FIRE != 0
            && self.health > 0
            && matches!(
                self.body,
                Body::Creature(_) | Body::Young(_) | Body::ChargedCreeper | Body::SaddledPig
            )
    }

    pub fn mob_signal(&self) -> MobSignal {
        if self.age >> 24 != TAG >> 24
            || !matches!(
                self.body,
                Body::Creature(_) | Body::Young(_) | Body::ChargedCreeper | Body::SaddledPig
            )
        {
            return MobSignal::Rest;
        }
        let n = self.age as u8;
        match (self.age >> 8) as u8 & 0x7f {
            1 if n <= 30 => MobSignal::Fuse(n),
            2 if n < 8 => MobSignal::Strike(n),
            3 if n <= 16 => MobSignal::Draw(n),
            4 => MobSignal::Follow,
            5 => MobSignal::Flee,
            6 if n < DEATH_TICKS => MobSignal::Defeat(n),
            7 => MobSignal::Affection,
            _ => MobSignal::Rest,
        }
    }

    pub fn aim_yaw(&self) -> Option<f32> {
        matches!(
            self.mob_signal(),
            MobSignal::Strike(_) | MobSignal::Draw(_) | MobSignal::Follow
        )
        .then(|| f32::from((self.age >> 16) as u8) * std::f32::consts::TAU / 256.)
    }
}

impl Life {
    pub(super) fn signal_view(&self, e: &mut Entity, defeated_until: Option<u64>) {
        if !matches!(
            e.body,
            Body::Creature(_) | Body::Young(_) | Body::ChargedCreeper | Body::SaddledPig
        ) {
            return;
        }
        if matches!(
            e.body,
            Body::Creature(Creature::Squid) | Body::Young(Creature::Squid)
        ) {
            e.fleece = self
                .brains
                .get(&e.id)
                .map_or(0, |brain| brain.squid_ink(self.time));
        }
        let burning = e.health > 0 && self.burning.get(&e.id).is_some_and(|&end| end > self.time);
        let (signal, target) = if e.health == 0 {
            let Some(until) = defeated_until else {
                return;
            };
            (
                MobSignal::Defeat(
                    u64::from(DEATH_TICKS).saturating_sub(until.saturating_sub(self.time)) as u8,
                ),
                e.at,
            )
        } else if let Some(&ticks) = self.creeper_fuses.get(&e.id).filter(|&&n| n > 0) {
            (MobSignal::Fuse(ticks), e.at)
        } else if self.affection.contains_key(&e.id) {
            (MobSignal::Affection, e.at)
        } else if let Some(action) = self.brains.get(&e.id).and_then(|b| b.signal(self.time)) {
            action
        } else if burning {
            (MobSignal::Rest, e.at)
        } else {
            return;
        };
        let code: u16 = match signal {
            MobSignal::Fuse(n) => 0x100 + u16::from(n),
            MobSignal::Strike(n) => 0x200 + u16::from(n),
            MobSignal::Draw(n) => 0x300 + u16::from(n),
            MobSignal::Follow => 0x400,
            MobSignal::Flee => 0x500,
            MobSignal::Defeat(n) => 0x600 + u16::from(n),
            MobSignal::Affection => 0x700,
            MobSignal::Rest => 0,
        };
        let yaw = (target[0] - e.at[0]).atan2(e.at[2] - target[2]);
        let angle = (yaw * 256. / std::f32::consts::TAU).round() as i32 as u8;
        e.age =
            TAG | (if burning { ON_FIRE } else { 0 }) | u32::from(angle) << 16 | u32::from(code);
    }
}
