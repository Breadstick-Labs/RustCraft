use super::*;
use crate::alchemy::{Dose, Effect, dose};
use std::collections::BTreeMap;

/// Thrown bottles are world entities and survive saves made before impact.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Bottle {
    at: Point,
    velocity: Point,
    meta: u16,
    id: u64,
    age: u8,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Alchemy {
    bottles: Vec<Bottle>,
    affected: BTreeMap<u64, Vec<Dose>>,
    #[serde(skip)]
    burst: Vec<(Point, Dose)>,
}
fn incoming(mut dose: Dose, center: Point, feet: Point) -> Option<Dose> {
    let scale = 1. - dist(center, feet).sqrt() / 4.;
    if scale <= 0. {
        return None;
    }
    dose.ticks = (f32::from(dose.ticks) * scale).round() as u16;
    Some(dose)
}
impl Alchemy {
    pub(super) fn launch(&mut self, feet: Point, dir: Point, meta: u16, id: u64) {
        let start = [
            feet[0] + dir[0] * 0.35,
            feet[1] + 1.45,
            feet[2] + dir[2] * 0.35,
        ];
        self.bottles.push(Bottle {
            at: start,
            velocity: [dir[0] * 0.5, dir[1] * 0.5 + 0.12, dir[2] * 0.5],
            meta,
            id,
            age: 0,
        });
    }
    pub(super) fn visible(&self) -> impl Iterator<Item = Entity> + '_ {
        self.bottles.iter().map(|b| Entity {
            id: b.id,
            at: b.at,
            body: Body::Drop(Stack {
                id: 373,
                meta: u64::from(b.meta),
                count: 1,
            }),
            health: 1,
            age: u32::from(b.age),
        })
    }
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
    pub(super) fn actor(&self, actor: &mut Explorer, feet: Point) {
        for (pos, dose) in &self.burst {
            if let Some(d) = incoming(*dose, *pos, feet) {
                actor.apply(d);
            }
        }
    }
    pub(super) fn tick(&mut self, w: &mut World, players: &[Point], entities: &mut [Entity]) {
        self.burst.clear();
        self.bottles.retain_mut(|b| {
            b.age = b.age.saturating_add(1);
            b.at = std::array::from_fn(|i| b.at[i] + b.velocity[i]);
            b.velocity = b.velocity.map(|v| v * 0.99);
            b.velocity[1] -= 0.05;
            let touched = at(w, cell(b.at)).is_solid()
                || b.age > 2
                    && players
                        .iter()
                        .copied()
                        .chain(
                            entities
                                .iter()
                                .filter(|e| matches!(e.body, Body::Creature(_)))
                                .map(|e| e.at),
                        )
                        .any(|mut p| {
                            p[1] += 0.8;
                            dist(b.at, p) < 0.9
                        });
            if touched && let Some(d) = dose(b.meta) {
                self.burst.push((b.at, d));
            }
            !touched && b.age < 120 && b.at[1] >= 0.
        });
        for e in entities {
            let Body::Creature(kind) = e.body else {
                continue;
            };
            let undead = matches!(kind, Creature::Zombie | Creature::Pigman);
            for (pos, dose) in &self.burst {
                let Some(d) = incoming(*dose, *pos, e.at) else {
                    continue;
                };
                match d.effect {
                    Effect::Healing | Effect::Harming => {
                        let harm = (d.effect == Effect::Harming) ^ undead;
                        if harm {
                            e.health = e.health.saturating_sub(6 << d.amplifier);
                        } else {
                            e.health = e.health.saturating_add(6 << d.amplifier).min(20);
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
