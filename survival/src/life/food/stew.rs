//! A serving stores its actual effect and duration, independent of which
//! flower, trade or loot table produced it. Durations are in game ticks.
use super::{Dose, Effect, Stack};

#[cfg(test)]
mod tests;

// One-based save IDs. Zero is the plain Creative stack. Append only so
// existing meals in bags, containers and loaded chunks retain their effect.
const STEWS: &[(Effect, u16)] = &[
    // Original well loot (1–4) and torchflower recipe (5).
    (Effect::JumpBoost, 160),
    (Effect::NightVision, 160),
    (Effect::Poison, 300),
    (Effect::Weakness, 140),
    (Effect::NightVision, 100),
    // Other flower recipes.
    (Effect::Blindness, 220),
    (Effect::FireResistance, 60),
    (Effect::JumpBoost, 100),
    (Effect::Nausea, 140),
    (Effect::Poison, 220),
    (Effect::Regeneration, 140),
    (Effect::Saturation, 7),
    (Effect::Wither, 140),
    // Additional durations from loot and trades.
    (Effect::JumpBoost, 140),
    (Effect::JumpBoost, 180),
    (Effect::JumpBoost, 200),
    (Effect::NightVision, 140),
    (Effect::NightVision, 180),
    (Effect::NightVision, 200),
    (Effect::Weakness, 120),
    (Effect::Weakness, 160),
    (Effect::Blindness, 100),
    (Effect::Blindness, 120),
    (Effect::Blindness, 140),
    (Effect::Poison, 200),
    (Effect::Poison, 240),
    (Effect::Poison, 260),
    (Effect::Poison, 280),
    (Effect::Poison, 320),
    (Effect::Poison, 340),
    (Effect::Poison, 360),
    (Effect::Poison, 380),
    (Effect::Poison, 400),
    (Effect::Saturation, 8),
    (Effect::Saturation, 9),
    (Effect::Saturation, 10),
];

impl Stack {
    pub(crate) fn stews() -> impl Iterator<Item = Self> {
        (1..=STEWS.len()).map(|index| Self {
            meta: index as u64,
            ..Self::one(682)
        })
    }

    /// Build one serving from an exact loot or trade roll.
    pub fn stew_with(effect: Effect, ticks: u16) -> Option<Self> {
        let index = STEWS.iter().position(|&entry| entry == (effect, ticks))?;
        Some(Self {
            meta: index as u64 + 1,
            ..Self::one(682)
        })
    }

    /// Well sand and ship supplies share six equally weighted effects.
    /// Each duration is uniform within its effect. Saturation uses ticks.
    pub(in crate::life) fn loot_stew(roll: u64) -> Self {
        let (effect, first, choices, unit) = match roll % 6 {
            0 => (Effect::NightVision, 7, 4, 20),
            1 => (Effect::JumpBoost, 7, 4, 20),
            2 => (Effect::Weakness, 6, 3, 20),
            3 => (Effect::Blindness, 5, 3, 20),
            4 => (Effect::Poison, 10, 11, 20),
            _ => (Effect::Saturation, 7, 4, 1),
        };
        let ticks = (first + (roll / 6 % choices) as u16) * unit;
        Self::stew_with(effect, ticks).expect("generated stew duration")
    }

    /// The same flower produces the same serving at a brown mooshroom
    /// and in the crafting grid. This lookup does not consume the flower.
    pub fn stew_from_flower(flower: Self) -> Option<Self> {
        if !flower.valid() {
            return None;
        }
        let (effect, ticks) = match (flower.id, flower.meta) {
            (250, 1) | (4306, 0) => (Effect::Blindness, 220),
            (250, 0) => (Effect::FireResistance, 60),
            (250, 3) => (Effect::JumpBoost, 100),
            (4305, 0) => (Effect::Nausea, 140),
            (250, 9) | (4370, 0) => (Effect::NightVision, 100),
            (250, 5) => (Effect::Poison, 220),
            (250, 7) => (Effect::Regeneration, 140),
            (37, 0) | (250, 2 | 4) => (Effect::Saturation, 7),
            (250, 6 | 8 | 10 | 11) => (Effect::Weakness, 140),
            (250, 12) => (Effect::Wither, 140),
            _ => return None,
        };
        Self::stew_with(effect, ticks)
    }

    pub(crate) fn stew_effect(self) -> Option<Dose> {
        if self.id != 682 || self.count != 1 {
            return None;
        }
        let index = usize::try_from(self.meta.checked_sub(1)?).ok()?;
        let &(effect, ticks) = STEWS.get(index)?;
        Some(Dose {
            effect,
            ticks,
            amplifier: 0,
            splash: false,
        })
    }
}
