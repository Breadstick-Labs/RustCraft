use super::*;
use crate::alchemy::{Dose, Effect, dose};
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
    pub(super) fn speed(&self, id: u64) -> f32 {
        self.affected.get(&id).map_or(1., |effects| {
            effects
                .iter()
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
    pub(super) fn attack(&self, id: u64, base: u8) -> u8 {
        self.affected.get(&id).map_or(base, |effects| {
            effects.iter().fold(base, |v, d| match d.effect {
                Effect::Strength => v.saturating_add(3 * (1 + d.amplifier)),
                Effect::Weakness => v.saturating_sub(2),
                _ => v,
            })
        })
    }
    pub(super) fn actor(&self, actor: &mut Explorer, feet: Point, pvp: bool) {
        for (pos, dose, owner) in &self.burst {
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
                    Effect::Healing => {
                        actor.vitals.health = actor.vitals.health.saturating_add(instant).min(20)
                    }
                    Effect::Harming => actor.vitals.hit(instant),
                    _ => actor.apply(d),
                }
            }
        }
    }
    pub(super) fn tick(&mut self, impacts: &[Impact], entities: &mut [Entity]) {
        self.burst.clear();
        for hit in impacts {
            if let Some(meta) = self.bottles.remove(&hit.projectile)
                && let Some(d) = dose(meta)
            {
                self.burst.push((hit.at, d, hit.owner));
            }
        }
        for e in entities {
            let Body::Creature(kind) = e.body else {
                continue;
            };
            let undead = matches!(
                kind,
                Creature::Zombie | Creature::Skeleton | Creature::Pigman
            );
            for (pos, dose, _) in &self.burst {
                let Some((d, instant)) = incoming(*dose, *pos, e.at) else {
                    continue;
                };
                match d.effect {
                    Effect::Healing | Effect::Harming => {
                        let harm = (d.effect == Effect::Harming) ^ undead;
                        if harm {
                            e.health = e.health.saturating_sub(instant);
                        } else {
                            e.health = e.health.saturating_add(instant).min(20);
                        }
                    }
                    Effect::Poison | Effect::Regeneration if undead => {}
                    _ => {
                        let effects = self.affected.entry(e.id).or_default();
                        if let Some(old) = effects.iter_mut().find(|v| v.effect == d.effect) {
                            if (d.amplifier, d.ticks) > (old.amplifier, old.ticks) {
                                *old = d;
                            }
                        } else {
                            effects.push(d);
                        }
                    }
                }
            }
            if let Some(effects) = self.affected.get_mut(&e.id) {
                for d in effects.iter_mut() {
                    match d.effect {
                        Effect::Poison
                            if d.ticks.is_multiple_of(25 >> d.amplifier) && e.health > 1 =>
                        {
                            e.health -= 1
                        }
                        Effect::Regeneration if d.ticks.is_multiple_of(50 >> d.amplifier) => {
                            e.health = e.health.saturating_add(1).min(20)
                        }
                        _ => {}
                    }
                    d.ticks = d.ticks.saturating_sub(1);
                }
                effects.retain(|d| d.ticks > 0);
            }
        }
    }
    pub(super) fn purge(&mut self, entities: &[Entity]) {
        self.affected
            .retain(|id, effects| !effects.is_empty() && entities.iter().any(|e| e.id == *id));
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
