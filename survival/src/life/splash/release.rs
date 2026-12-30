use super::*;
use crate::alchemy::{BREATH, Delivery, Formula, Kind};
use cloud::{Target, allowed};
use rustcraft_voxel::machines::PressureBody;

#[derive(Clone, Copy)]
struct BodyBox {
    target: Target,
    feet: Point,
    radius: f32,
    height: f32,
}

impl BodyBox {
    fn splash_fraction(&self, at: Point, margin: f32) -> f32 {
        // The bottle is a quarter block across and high. Select bodies
        // around its impact box before applying the flight margin.
        let [x, y, z] = self.feet;
        let dx = (x - at[0]).abs() - self.radius - 0.125;
        let dz = (z - at[2]).abs() - self.radius - 0.125;
        let dy = (y - at[1] - 0.25).max(at[1] - y - self.height);
        if dx >= 4. || dz >= 4. || dy >= 2. {
            return 0.;
        }
        let gap = [dx, dy, dz].map(|d| (d - margin).max(0.));
        (1. - dist(gap, [0.; 3]).sqrt() / 4.).max(0.)
    }

    fn water_fraction(&self, at: Point) -> f32 {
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
    pub(super) witch: Option<u64>,
    pub(super) margin: f32,
}

#[derive(Clone, Copy)]
struct Treatment {
    dose: Dose,
    scale: f32,
    owner: Option<u64>,
    witch: Option<u64>,
}

impl Treatment {
    fn instant(self, harm: bool) -> u8 {
        let points = if harm { 6u8 } else { 4 };
        (f32::from(points << self.dose.amplifier) * self.scale).round() as u8
    }
}

enum Exposure {
    Water(Option<u64>),
    Potion(Treatment),
}

impl Alchemy {
    fn incoming(&mut self, body: BodyBox, pvp: bool, mut apply: impl FnMut(Exposure)) {
        let mut water = false;
        for &Spray {
            at,
            formula,
            owner,
            witch,
            margin,
        } in &self.sprays
        {
            if formula.kind() == Kind::Water {
                // Water deals one point per turn. Keep the first qualifying
                // bottle in impact order, even when it has no thrower.
                if !water && body.water_fraction(at) > 0. {
                    water = true;
                    apply(Exposure::Water(owner));
                }
                continue;
            }
            let scale = body.splash_fraction(at, margin);
            if scale <= 0. {
                continue;
            }
            for mut dose in formula.doses(Delivery::Splash) {
                // A witch can poison or slow itself, but not inflict
                // instant damage on itself. Player IDs are independent.
                if dose.effect == Effect::Harming
                    && witch.map(Target::Creature) == Some(body.target)
                {
                    continue;
                }
                if !allowed(dose.effect, owner, body.target, pvp) {
                    continue;
                }
                if dose.ticks > 1 {
                    dose.ticks = (f32::from(dose.ticks) * scale).round() as u16;
                    if dose.ticks <= 20 {
                        continue;
                    }
                }
                apply(Exposure::Potion(Treatment {
                    dose,
                    scale,
                    owner,
                    witch,
                }));
            }
        }
        for cloud in &mut self.clouds {
            let owner = cloud.owner();
            let Some(doses) = cloud.expose(body.target, body.feet, body.height, pvp) else {
                continue;
            };
            for dose in doses {
                if allowed(dose.effect, owner, body.target, pvp) {
                    apply(Exposure::Potion(Treatment {
                        dose,
                        scale: 0.5,
                        witch: None,
                        owner,
                    }));
                }
            }
        }
    }

    pub(in crate::life) fn live_actor(
        &mut self,
        actor: &mut Explorer,
        feet: Point,
        pvp: bool,
        roster: &achievements::CombatRoster,
    ) {
        if actor.vitals.health == 0 || self.sprays.is_empty() && self.clouds.is_empty() {
            return;
        }
        let body = BodyBox {
            target: Target::Avatar(actor.owner),
            feet,
            radius: 0.3,
            height: 1.8,
        };
        self.incoming(body, pvp, |exposure| {
            let Exposure::Potion(hit) = exposure else {
                actor.vitals.fire_ticks = 0;
                return;
            };
            if actor.vitals.health == 0 {
                return;
            }
            match hit.dose.effect {
                Effect::Healing => actor.vitals.heal(hit.instant(false)),
                Effect::Harming if actor.mode != crate::progress::Mode::Creative => {
                    if actor.apply_hit(hit.instant(true), 0, false)
                        && let Some(source) = roster
                            .resolve(hit.owner)
                            .map(Combatant::Player)
                            .or_else(|| hit.witch.map(Combatant::Mob))
                    {
                        actor.attacked_by(source);
                    }
                    actor.vitals.fatal(if hit.witch.is_some() {
                        crate::vitals::FatalHit::WitchPotion
                    } else {
                        crate::vitals::FatalHit::Harming
                    });
                }
                Effect::Harming => {}
                _ => actor.apply(hit.dose),
            }
        });
    }

    pub(super) fn live_creature(
        &mut self,
        e: &mut Entity,
        kind: Creature,
        cap: u16,
        hands: &mut rescue::Hands<'_>,
        protected: bool,
        roster: &achievements::CombatRoster,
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
        let mut incoming = Vec::new();
        self.incoming(body, true, |hit| incoming.push(hit));
        for exposure in incoming {
            if e.health == 0 {
                break;
            }
            let hit = match exposure {
                Exposure::Potion(hit) => hit,
                Exposure::Water(owner) => {
                    if matches!(
                        kind,
                        Creature::Enderman | Creature::SnowGolem | Creature::Blaze
                    ) {
                        let owner = roster.resolve(owner);
                        let damage = self.damage(e, 1);
                        self.potion_damage(e, damage, owner, hands);
                        if e.health == 0 {
                            killed_by = owner;
                        }
                    }
                    continue;
                }
            };
            match hit.dose.effect {
                Effect::Healing | Effect::Harming => {
                    let harm = (hit.dose.effect == Effect::Harming) ^ conditions::undead(kind);
                    let delta = hit.instant(harm);
                    if harm {
                        if hit
                            .owner
                            .is_some_and(|player| hands.families.liked_by(e.id, player))
                        {
                            continue;
                        }
                        // A disconnected thrower's dose can hurt without
                        // replacing a live player's hit from this same tick.
                        let owner = roster.resolve(hit.owner);
                        if self.magic_damage(e, delta, owner, hands, protected)
                            && hit.witch.is_some()
                        {
                            self.witch_hits.insert(e.id);
                        }
                        if e.health == 0 {
                            killed_by = owner;
                        }
                    } else {
                        self.potion_heal(e, delta, cap);
                    }
                }
                _ if conditions::accepts(kind, hit.dose.effect) => effects.push(hit.dose),
                _ => {}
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
            let (age, witch) = state
                .bottle_hits
                .remove(&hit.projectile)
                .unwrap_or_default();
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
                witch,
                margin: age.saturating_sub(1).min(6) as f32 * 0.05,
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
                        .any(|s| s.formula.kind() == Kind::Water && body.water_fraction(s.at) > 0.)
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
