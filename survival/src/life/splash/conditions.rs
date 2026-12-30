//! Creature-side potion mechanics. Damage reductions are applied after
//! armor, with fractional fifths surviving consecutive hits and saves.
use super::*;
use crate::environment::mix;
use equipment::conditions::{chill, resist};

pub(in crate::life) fn undead(kind: Creature) -> bool {
    use Creature::*;
    matches!(
        kind,
        Zombie
            | Husk
            | Frostbite
            | Pigman
            | Drowned
            | ZombieHorse
            | ZombieNautilus
            | CamelHusk
            | Zoglin
            | Skeleton
            | Stray
            | Bogged
            | Parched
            | WitherSkeleton
            | SkeletonHorse
            | Wither
            | Phantom
    )
}

pub(in crate::life) fn accepts(kind: Creature, effect: Effect) -> bool {
    use Creature::*;
    if kind == Wither {
        return matches!(effect, Effect::Healing | Effect::Harming);
    }
    match effect {
        Effect::Freezing => !undead(kind) && !matches!(kind, PolarBear | SnowGolem),
        Effect::Poison => !undead(kind) && !matches!(kind, Nautilus | Spider | CaveSpider),
        Effect::Regeneration => !undead(kind),
        Effect::Weakness => kind != Parched,
        Effect::Weaving => !matches!(kind, Spider | CaveSpider),
        Effect::Oozing => kind != Slime,
        Effect::Infested => kind != Silverfish,
        _ => true,
    }
}

/// Independent per-target draws so unrelated hits cannot change outcomes.
pub(in crate::life) fn hatch(id: u64, ticks: u16, health: u16) -> u8 {
    let draw = mix(id.rotate_left(29) ^ (u64::from(ticks) << 8) ^ u64::from(health));
    if draw.is_multiple_of(10) {
        1 + (draw >> 32) as u8 % 2
    } else {
        0
    }
}

// One observation per freezing creature. An evicted pen keeps its natural
// temperature, but edits (including air) take priority on every step.
#[derive(Clone, Copy, Debug)]
pub(super) struct Heat {
    seed: u64,
    generator: rustcraft_voxel::Generator,
    cell: Cell,
    hot: bool,
}

pub(in crate::life) enum Exposure<'a> {
    Insulated,
    Active,
    Sleeping(&'a mut Option<World>),
}

impl Alchemy {
    fn warm(&mut self, w: &mut World, e: &Entity, exposure: Exposure<'_>) -> bool {
        let hot = |b: Block| matches!(b.launch_id(), 10 | 11 | 51);
        let p = cell(e.at);
        let block = match exposure {
            Exposure::Insulated => return true,
            Exposure::Active => at(w, p),
            Exposure::Sleeping(source) => {
                if let Some(b) = w.loaded_block(p) {
                    b
                } else if let Some(b) = w.edited_block(p) {
                    return hot(b);
                } else if let Some(h) = self.natural_heat.get(&e.id)
                    && h.cell == p
                    && h.seed == w.seed()
                    && h.generator == w.generator()
                {
                    return h.hot;
                } else {
                    // A restored pen has no observations. Share the exact generator
                    // across missing cells this tick, without admitting its columns.
                    at(
                        source
                            .get_or_insert_with(|| World::with_generator(w.seed(), w.generator())),
                        p,
                    )
                }
            }
        };
        let hot = hot(block);
        if w.edited_block(p).is_none() {
            self.natural_heat.insert(
                e.id,
                Heat {
                    seed: w.seed(),
                    generator: w.generator(),
                    cell: p,
                    hot,
                },
            );
        }
        hot
    }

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

    pub(in crate::life) fn damage(&mut self, e: &Entity, amount: u8) -> u16 {
        self.hit_without_material(e, amount).0
    }

    pub(super) fn hit_without_material(&mut self, e: &Entity, amount: u8) -> (u16, bool) {
        if amount != 0
            && e.health != 0
            && matches!(e.body, Body::Creature(Creature::Wolf))
            && let Some(armor) = self.wolf_armor.get_mut(&e.id)
        {
            // Even the blow that breaks the armor is fully intercepted.
            if u16::from(amount) + armor.damage() >= 64 {
                self.wolf_armor.remove(&e.id);
            } else {
                armor.meta += u64::from(amount);
            }
            return (0, false);
        }
        self.unarmored_hit(e, amount)
    }

    /// Magic and freezing bypass wolf armor but still respect resistance.
    pub(in crate::life) fn unarmored_damage(&mut self, e: &Entity, amount: u8) -> u16 {
        self.unarmored_hit(e, amount).0
    }

    fn unarmored_hit(&mut self, e: &Entity, amount: u8) -> (u16, bool) {
        // A stand only takes its own fixed fire damage. Blasts, weapon
        // projectiles and a player's taps break it at the point of impact.
        if e.charging()
            || e.linked_creaking()
            || matches!(e.body, Body::Creature(Creature::ArmorStand))
        {
            return (0, false);
        }
        let amount = if amount > 0 && e.health > 0 && e.rolled_up() {
            self.shells.entry(e.id).or_default().absorb(amount)
        } else {
            amount
        };
        if amount == 0 || e.health == 0 || (self.affected.is_empty() && self.conditions.is_empty())
        {
            return (amount.into(), amount > 0 && e.health > 0);
        }
        if self.armor_wounds.contains_key(&e.id)
            || self
                .conditions
                .get(&e.id)
                .is_some_and(|c| c.hearts.is_some_and(|h| h.fraction > 0))
        {
            // After armor breaks, a partly spent shield can still let a
            // fractional wound through without changing displayed health.
            return self.settle(e, u64::from(amount) * armor::HP);
        }
        self.infested_contact(e);
        let damage = match self.active(e.id, Effect::Resistance) {
            None => amount,
            Some(shield) => resist(
                amount,
                shield.amplifier,
                &mut self.conditions.entry(e.id).or_default().resistance,
            ),
        };
        let damage = self.spend_hearts(e.id, damage);
        (damage, damage > 0)
    }

    pub(super) fn spend_hearts(&mut self, id: u64, mut damage: u8) -> u16 {
        if let Some(c) = self.conditions.get_mut(&id)
            && let Some(h) = &mut c.hearts
        {
            let spent = h.points.min(damage);
            damage -= spent;
            h.points -= spent;
            if h.points == 0 {
                c.hearts = None;
                // A hit can be saved after the effect tick. Absorption can
                // outlast regeneration and be the very last condition.
                if !self.affected.contains_key(&id) {
                    self.conditions.remove(&id);
                }
            }
        }
        damage.into()
    }

    // The pulse follows the creature's turns, independently of how long it
    // has been standing in snow. Age is that clock for most adults. Keep
    // a separate phase only when age can run ahead, change or stop.
    pub(in crate::life) fn cold_pulse(&mut self, e: &Entity, kind: Creature, active: bool) -> bool {
        let natural = e.age < u32::MAX && !matches!(e.body, Body::Young(_));
        if active && natural && !self.powder_phase.contains_key(&e.id) {
            return e.age.is_multiple_of(40);
        }
        // A dormant glow squid's age increment is undone by its own step.
        if (!active && kind == Creature::GlowSquid) || !accepts(kind, Effect::Freezing) {
            return false;
        }
        let phase = self
            .powder_phase
            .entry(e.id)
            .or_insert((e.age.saturating_sub(1) % 40) as u8);
        if active {
            *phase = (*phase + 1) % 40;
        }
        let due = active && *phase == 0;
        if natural && *phase == (e.age % 40) as u8 {
            self.powder_phase.remove(&e.id);
        }
        due
    }

    pub(in crate::life) fn powder_contact(
        &mut self,
        e: &mut Entity,
        kind: Creature,
        exposed: bool,
        pulse: bool,
    ) {
        if !exposed && !self.powder.contains_key(&e.id) || !accepts(kind, Effect::Freezing) {
            return;
        }
        // Older saves include up to 39 ticks towards the next hit.
        let cold = self.powder.entry(e.id).or_default();
        *cold = if exposed {
            (*cold + 1).min(140)
        } else {
            (*cold).min(140).saturating_sub(2)
        };
        if *cold == 0 {
            self.powder.remove(&e.id);
        } else if *cold == 140 && pulse {
            let damage = if matches!(
                kind,
                Creature::Blaze | Creature::MagmaCube | Creature::Strider
            ) {
                5
            } else {
                1
            };
            e.health = e.health.saturating_sub(self.unarmored_damage(e, damage));
        }
    }

    pub(in crate::life) fn freeze(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        exposure: Exposure<'_>,
    ) {
        if self.active(e.id, Effect::Freezing).is_none() {
            return;
        }
        let (Body::Creature(kind) | Body::Young(kind)) = e.body else {
            return;
        };
        self.powder.remove(&e.id);
        let warm = self.warm(w, e, exposure);
        let counter = &mut self.conditions.entry(e.id).or_default().cold;
        if warm {
            *counter = 0;
            return;
        }
        let amount = chill(
            counter,
            matches!(kind, Creature::Blaze | Creature::MagmaCube),
        );
        e.health = e.health.saturating_sub(self.unarmored_damage(e, amount));
    }

    pub(in crate::life) fn terrain_speed(&self, block: Block, e: &Entity, kind: Creature) -> f32 {
        let mut speed = self.speed(e.id);
        if let Some(c) = self.conditions.get(&e.id) {
            speed *= 1. - f32::from(c.cold.min(140)) / 280.;
        }
        if let Some(&cold) = self.powder.get(&e.id) {
            speed *= 1. - f32::from(cold.min(140)) / 280.;
        }
        if block.sweet_berry_age().is_some() && !matches!(kind, Creature::Bee | Creature::Fox) {
            speed *= 0.34;
        }
        if block == Block::PowderSnow && kind != Creature::Silverfish {
            speed *= 0.25;
        }
        if !matches!(kind, Creature::Spider | Creature::CaveSpider) && block == Block::Cobweb {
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
