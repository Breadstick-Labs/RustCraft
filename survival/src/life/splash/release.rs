use super::*;
use crate::alchemy::{BREATH, Delivery, Formula, Kind};
use cloud::{Target, allowed};
use rustcraft_voxel::machines::PressureBody;

/// A direct hit lands inside the body's bounds. For splash attenuation
/// clamp to the nearest surface first, including the vertical interval.
#[derive(Clone, Copy)]
struct BodyBox {
    target: Target,
    feet: Point,
    radius: f32,
    height: f32,
}

impl BodyBox {
    fn fraction(&self, at: Point) -> f32 {
        let [x, y, z] = self.feet;
        let nearest = [
            at[0].clamp(x - self.radius, x + self.radius),
            at[1].clamp(y, y + self.height),
            at[2].clamp(z - self.radius, z + self.radius),
        ];
        if (nearest[1] - at[1]).abs() > 2.125 {
            return 0.;
        }
        (1. - dist(at, nearest).sqrt() / 4.).max(0.)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Spray {
    pub(super) at: Point,
    pub(super) formula: Formula,
    pub(super) owner: Option<u64>,
}

#[derive(Clone, Copy)]
struct Treatment {
    dose: Dose,
    scale: f32,
    owner: Option<u64>,
}

impl Treatment {
    fn instant(self, harm: bool) -> u8 {
        let points = if harm { 6u8 } else { 4 };
        (f32::from(points << self.dose.amplifier) * self.scale).round() as u8
    }
}

impl Alchemy {
    fn incoming(&mut self, body: BodyBox, pvp: bool, mut apply: impl FnMut(Treatment)) -> bool {
        let mut water = false;
        for &Spray { at, formula, owner } in &self.sprays {
            let scale = body.fraction(at);
            if scale <= 0. {
                continue;
            }
            if formula.kind() == Kind::Water {
                water = true;
            }
            for mut dose in formula.doses(Delivery::Splash) {
                if !allowed(dose.effect, owner, body.target, pvp) {
                    continue;
                }
                if dose.ticks > 1 {
                    dose.ticks = (f32::from(dose.ticks) * scale).round() as u16;
                    if dose.ticks <= 20 {
                        continue;
                    }
                }
                apply(Treatment { dose, scale, owner });
            }
        }
        for cloud in &mut self.clouds {
            let owner = cloud.owner();
            let Some(doses) = cloud.expose(body.target, body.feet, body.height, pvp) else {
                continue;
            };
            for dose in doses {
                if allowed(dose.effect, owner, body.target, pvp) {
                    apply(Treatment {
                        dose,
                        scale: 0.5,
                        owner,
                    });
                }
            }
        }
        water
    }

    pub(in crate::life) fn live_actor(&mut self, actor: &mut Explorer, feet: Point, pvp: bool) {
        if actor.vitals.health == 0 || self.sprays.is_empty() && self.clouds.is_empty() {
            return;
        }
        let body = BodyBox {
            target: Target::Avatar(actor.owner),
            feet,
            radius: 0.3,
            height: 1.8,
        };
        let wet = self.incoming(body, pvp, |hit| {
            if actor.vitals.health == 0 {
                return;
            }
            match hit.dose.effect {
                Effect::Healing => actor.vitals.heal(hit.instant(false)),
                Effect::Harming if actor.mode != crate::progress::Mode::Creative => {
                    actor.hurt(hit.instant(true), 0, false);
                }
                Effect::Harming => {}
                _ => actor.apply(hit.dose),
            }
        });
        if wet {
            actor.vitals.fire_ticks = 0;
        }
    }

    pub(super) fn live_creature(
        &mut self,
        e: &mut Entity,
        kind: Creature,
        cap: u16,
        undead: bool,
        families: &wildlife::Families,
    ) -> Option<u64> {
        let PressureBody::Creature { radius, height } = e.pressure_body() else {
            return None;
        };
        let body = BodyBox {
            target: Target::Creature(e.id),
            feet: e.at,
            radius,
            height,
        };
        let mut effects = Vec::new();
        let mut killed_by = None;
        let mut doused_by = None;
        for s in &self.sprays {
            if s.formula.kind() == Kind::Water && body.fraction(s.at) > 0. {
                doused_by = s.owner;
            }
        }
        let mut incoming = Vec::new();
        let wet = self.incoming(body, true, |hit| incoming.push(hit));
        for hit in incoming {
            if e.health == 0 {
                break;
            }
            match hit.dose.effect {
                Effect::Healing | Effect::Harming => {
                    let harm = (hit.dose.effect == Effect::Harming) ^ undead;
                    let delta = hit.instant(harm);
                    if harm {
                        if hit
                            .owner
                            .is_some_and(|player| families.liked_by(e.id, player))
                        {
                            continue;
                        }
                        e.health = e.health.saturating_sub(self.unarmored_damage(e, delta));
                        if e.health == 0 {
                            killed_by = hit.owner;
                        }
                    } else if e.health < cap {
                        e.health = e.health.saturating_add(delta.into()).min(cap);
                    }
                }
                _ if conditions::accepts(kind, hit.dose.effect) => effects.push(hit.dose),
                _ => {}
            }
        }
        if wet
            && e.health > 0
            && matches!(
                kind,
                Creature::Enderman | Creature::SnowGolem | Creature::Blaze
            )
        {
            e.health -= self.damage(e, 1);
            if e.health == 0 {
                killed_by = doused_by;
            }
        }
        for effect in effects {
            self.absorb(e.id, effect, true);
        }
        killed_by
    }
}

impl Life {
    pub(in crate::life) fn release_bottles(&mut self, world: &mut World) {
        let state = &mut self.alchemy;
        state.sprays.clear();
        state
            .flashes
            .retain(|&(t, _, _)| self.time.saturating_sub(t) < view::FADE);
        state.clouds.retain_mut(Cloud::advance);
        let mut soaked = Vec::new();
        for hit in &self.impacts {
            if hit.item != 373 {
                continue;
            }
            let Some(source) = state.payloads.remove(&hit.projectile) else {
                continue;
            };
            if state.flashes.len() < view::FLASHES {
                state.flashes.push((self.time, hit.at, source));
            }
            if source.id == BREATH {
                state.clouds.push(Cloud::new(hit.at, source, None));
                continue;
            }
            let Some((formula, form)) = Formula::read(source) else {
                continue;
            };
            if formula.kind() == Kind::Water {
                soaked.push(cell(hit.at));
            } else if form == Delivery::Lingering {
                state.clouds.push(Cloud::new(hit.at, source, hit.owner));
                continue;
            }
            state.sprays.push(Spray {
                at: hit.at,
                formula,
                owner: hit.owner,
            });
        }
        if !soaked.is_empty() {
            for e in &self.entities {
                if let PressureBody::Creature { radius, height } = e.pressure_body() {
                    let body = BodyBox {
                        target: Target::Creature(e.id),
                        feet: e.at,
                        radius,
                        height,
                    };
                    if state
                        .sprays
                        .iter()
                        .any(|s| s.formula.kind() == Kind::Water && body.fraction(s.at) > 0.)
                    {
                        self.burning.remove(&e.id);
                        if let Some(brain) = self.brains.get_mut(&e.id) {
                            brain.splash_air();
                        }
                    }
                }
            }
        }
        for [x, y, z] in soaked {
            for [dx, dz] in [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]] {
                let p = [x + dx, y, z + dz];
                if let Some(next) = extinguished(at(world, p)) {
                    self.change(world, p, next);
                }
            }
        }
    }
}
