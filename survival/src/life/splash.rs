use super::*;
use crate::alchemy::{Dose, Effect, active_effects, add_effect, age_effects, dose};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Alchemy {
    pub(super) bottles: BTreeMap<u64, u16>,
    affected: BTreeMap<u64, Vec<Dose>>,
    #[serde(skip)]
    burst: Vec<(Point, Dose, Option<u64>)>,
}
fn incoming(mut dose: Dose, center: Point, feet: Point) -> Option<(Dose, u8)> {
    let scale = 1. - dist(center, feet).sqrt() / 4.;
    if scale <= 0. {
        return None;
    }
    dose.ticks = (f32::from(dose.ticks) * scale).round() as u16;
    let instant = (f32::from(6u8 << dose.amplifier) * scale).round() as u8;
    Some((dose, instant))
}
impl Alchemy {
    pub(super) fn clear_creature(&mut self, id: u64) {
        self.affected.remove(&id);
    }

    pub(super) fn sting(&mut self, id: u64, poison: Dose) {
        add_effect(self.affected.entry(id).or_default(), poison);
    }

    pub(super) fn grant_regeneration(&mut self, id: u64, ticks: u16) {
        add_effect(
            self.affected.entry(id).or_default(),
            Dose {
                effect: Effect::Regeneration,
                ticks,
                amplifier: 0,
                splash: false,
            },
        );
    }

    pub(super) fn fireproof(&self, id: u64) -> bool {
        self.affected.get(&id).is_some_and(|effects| {
            active_effects(effects).any(|d| d.effect == Effect::FireResistance)
        })
    }

    pub(super) fn speed(&self, id: u64) -> f32 {
        self.affected.get(&id).map_or(1., |effects| {
            active_effects(effects)
                .fold(1., |speed, d| {
                    speed
                        + match d.effect {
                            Effect::Speed => 0.2 * f32::from(1 + d.amplifier),
                            Effect::Slowness => -0.15 * f32::from(1 + d.amplifier),
                            _ => 0.,
                        }
                })
                .max(0.1)
        })
    }
    pub(super) fn weak(&self, id: u64) -> bool {
        self.affected
            .get(&id)
            .is_some_and(|effects| active_effects(effects).any(|d| d.effect == Effect::Weakness))
    }
    pub(super) fn lift_weakness(&mut self, id: u64) {
        if let Some(effects) = self.affected.get_mut(&id) {
            effects.retain(|d| d.effect != Effect::Weakness);
        }
    }
    pub(super) fn infect(&mut self, id: u64) {
        if let Some(effects) = self.affected.get_mut(&id) {
            effects.retain(|d| !matches!(d.effect, Effect::Poison | Effect::Regeneration));
        }
    }
    pub(super) fn attack(&self, id: u64, base: u8, curing: bool) -> u8 {
        let mut strength = u8::from(curing);
        let mut weakness = 0;
        if let Some(effects) = self.affected.get(&id) {
            for d in active_effects(effects) {
                match d.effect {
                    Effect::Strength => strength = strength.max(1 + d.amplifier),
                    Effect::Weakness => weakness = 2,
                    _ => {}
                }
            }
        }
        base.saturating_add(3 * strength).saturating_sub(weakness)
    }
    pub(super) fn actor(&self, actor: &mut Explorer, feet: Point, pvp: bool) {
        for (pos, dose, owner) in &self.burst {
            if actor.vitals.health == 0 {
                break;
            }
            if !pvp
                && owner.is_some_and(|id| id != actor.owner)
                && matches!(
                    dose.effect,
                    Effect::Weakness | Effect::Slowness | Effect::Harming | Effect::Poison
                )
            {
                continue;
            }
            if let Some((d, instant)) = incoming(*dose, *pos, feet) {
                match d.effect {
                    Effect::Healing => actor.vitals.heal(instant),
                    Effect::Harming => actor.vitals.hit(instant),
                    _ => actor.apply(d),
                }
            }
        }
    }
    /// Return only newly credited kills. Wildlife cleanup owns the item drops.
    pub(super) fn tick(
        &mut self,
        impacts: &[Impact],
        entities: &mut [Entity],
        owners: &BTreeMap<u64, u64>,
        mounts: &BTreeMap<u64, horses::Horse>,
    ) -> Vec<(u64, Creature, Entity)> {
        let mut rewards = Vec::new();
        self.burst.clear();
        for hit in impacts {
            if let Some(meta) = self.bottles.remove(&hit.projectile)
                && let Some(d) = dose(meta)
            {
                self.burst.push((hit.at, d, hit.owner));
            }
        }
        if self.burst.is_empty() && self.affected.is_empty() {
            return rewards;
        }
        'creatures: for e in entities {
            if e.health == 0 {
                continue;
            }
            let (Body::Creature(kind) | Body::Young(kind)) = e.body else {
                continue;
            };
            let cap = match e.body {
                Body::Young(Creature::Slime | Creature::MagmaCube) => 2,
                _ if kind == Creature::Wolf && owners.contains_key(&e.id) => {
                    farming::TAMED_WOLF_HEALTH
                }
                _ if kind == Creature::Horse => {
                    mounts.get(&e.id).map_or(e.health, |h| h.traits.health)
                }
                _ => kind.max_hp(),
            };
            let undead = matches!(
                kind,
                Creature::Zombie | Creature::Skeleton | Creature::Pigman
            );
            for (pos, dose, owner) in &self.burst {
                let Some((d, instant)) = incoming(*dose, *pos, e.at) else {
                    continue;
                };
                match d.effect {
                    Effect::Healing | Effect::Harming => {
                        let harm = (d.effect == Effect::Harming) ^ undead;
                        if harm {
                            e.health = e.health.saturating_sub(instant);
                            if e.health == 0 {
                                if let Some(owner) = owner
                                    && (matches!(e.body, Body::Creature(_))
                                        || e.zombie_villager().is_some())
                                {
                                    rewards.push((*owner, kind, e.clone()));
                                }
                                continue 'creatures;
                            }
                        } else if e.health < cap {
                            e.health = e.health.saturating_add(instant).min(cap);
                        }
                    }
                    Effect::Poison | Effect::Regeneration if undead => {}
                    _ => add_effect(self.affected.entry(e.id).or_default(), d),
                }
            }
            if let Some(effects) = self.affected.get_mut(&e.id) {
                for d in active_effects(effects) {
                    match d.effect {
                        Effect::Poison if d.pulse(25) && e.health > 1 => e.health -= 1,
                        Effect::Regeneration if d.pulse(50) && e.health < cap => e.health += 1,
                        _ => {}
                    }
                }
            }
        }
        rewards
    }
    // Movement and heat resistance still apply on the final tick.
    pub(super) fn finish_step(&mut self, entities: &[Entity], now: u64) {
        self.affected.retain(|id, effects| {
            age_effects(effects);
            !effects.is_empty() && (!now.is_multiple_of(20) || entities.iter().any(|e| e.id == *id))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn instant_damage_scales_before_hurt_recovery_and_respects_friendly_fire() {
        let dose = Dose {
            effect: Effect::Harming,
            ticks: 1,
            amplifier: 1,
            splash: true,
        };
        let splash = Alchemy {
            burst: vec![([0.; 3], dose, Some(1))],
            ..Default::default()
        };
        for (distance, health) in [(0., 8), (2., 14), (3.5, 18), (4., 20)] {
            let mut actor = Explorer::default();
            splash.actor(&mut actor, [distance, 0., 0.], false);
            assert_eq!(actor.vitals.health, 20);
            splash.actor(&mut actor, [distance, 0., 0.], true);
            assert_eq!(actor.vitals.health, health);
        }
    }
}
