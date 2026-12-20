//! Creature-side potion mechanics. Damage reductions are applied after
//! armor, with fractional fifths surviving consecutive hits and saves.
use super::*;
use crate::environment::mix;
use equipment::conditions::{chill, resist};

pub(super) fn accepts(kind: Creature, effect: Effect) -> bool {
    use Creature::*;
    match effect {
        Effect::Freezing => !matches!(kind, Zombie | Skeleton | Pigman | SnowGolem),
        Effect::Poison => !matches!(kind, Zombie | Skeleton | Pigman | Spider | CaveSpider),
        Effect::Regeneration => !matches!(kind, Zombie | Skeleton | Pigman),
        Effect::Weaving => !matches!(kind, Spider | CaveSpider),
        Effect::Oozing => kind != Slime,
        Effect::Infested => kind != Silverfish,
        _ => true,
    }
}

/// Independent per-target draws so unrelated hits cannot change outcomes.
pub(in crate::life) fn hatch(id: u64, ticks: u16, health: u8) -> u8 {
    let draw = mix(id.rotate_left(29) ^ (u64::from(ticks) << 8) ^ u64::from(health));
    if draw.is_multiple_of(10) {
        1 + (draw >> 32) as u8 % 2
    } else {
        0
    }
}

impl Alchemy {
    pub(in crate::life) fn active(&self, id: u64, effect: Effect) -> Option<Dose> {
        self.affected.get(&id).and_then(|effects| {
            active_effects(effects)
                .find(|d| d.effect == effect)
                .copied()
        })
    }

    /// Snowballs can cause a reaction despite doing no health damage.
    pub(in crate::life) fn infested_contact(&mut self, e: &Entity) {
        if let Some(itch) = self.active(e.id, Effect::Infested) {
            let count = hatch(e.id, itch.ticks, e.health);
            self.hatch_creature(e, count);
        }
    }

    pub(in crate::life) fn damage(&mut self, e: &Entity, amount: u8) -> u8 {
        if amount == 0 || e.health == 0 || self.affected.is_empty() {
            return amount;
        }
        self.infested_contact(e);
        match self.active(e.id, Effect::Resistance) {
            None => amount,
            Some(shield) => resist(
                amount,
                shield.amplifier,
                &mut self.conditions.entry(e.id).or_default().resistance,
            ),
        }
    }

    pub(in crate::life) fn freeze(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        burning: bool,
        leather: bool,
    ) {
        if self.active(e.id, Effect::Freezing).is_none() {
            return;
        }
        let (Body::Creature(kind) | Body::Young(kind)) = e.body else {
            return;
        };
        let counter = &mut self.conditions.entry(e.id).or_default().cold;
        if burning || leather || matches!(at(w, cell(e.at)).launch_id(), 10 | 11 | 51) {
            *counter = 0;
            return;
        }
        let amount = chill(
            counter,
            matches!(kind, Creature::Blaze | Creature::MagmaCube),
        );
        e.health = e.health.saturating_sub(self.damage(e, amount));
    }

    pub(in crate::life) fn terrain_speed(&self, w: &mut World, e: &Entity, kind: Creature) -> f32 {
        let mut speed = self.speed(e.id);
        if let Some(c) = self.conditions.get(&e.id) {
            speed *= 1. - f32::from(c.cold.min(140)) / 280.;
        }
        if !matches!(kind, Creature::Spider | Creature::CaveSpider)
            && at(w, cell(e.at)) == Block::Cobweb
        {
            speed *= if self.active(e.id, Effect::Weaving).is_some() {
                0.5
            } else {
                0.25
            };
        }
        speed
    }

    pub(in crate::life) fn fall(&self, id: u64, amount: u8) -> u8 {
        if self.active(id, Effect::SlowFalling).is_some() {
            return 0;
        }
        amount.saturating_sub(
            self.active(id, Effect::JumpBoost)
                .map_or(0, |d| d.amplifier.saturating_add(1)),
        )
    }
}
