use super::*;
use crate::alchemy::SPECTRAL;
use crate::alchemy::{Dose, Effect, active_effects, add_effect, age_effects, dose};
use std::collections::BTreeMap;
mod cloud;
mod coating;
pub(super) mod conditions;
pub(super) mod flight;
pub(super) mod ice;
mod luck;
mod reactions;
mod release;
pub(super) mod save;
#[cfg(test)]
mod validation;
pub(super) mod view;
use cloud::Cloud;
use release::Spray;

// A splash or wind burst puts out flames without leaving a water source.
fn extinguished(block: Block) -> Option<Block> {
    if block.is_fire() {
        return Some(Block::Air);
    }
    if block.campfire_lit() {
        return Some(block.with_campfire_lit(false));
    }
    if let Some((id, true)) = block.cake_candle() {
        return Block::candle_cake(id, false);
    }
    let (count, true) = block.candle()? else {
        return None;
    };
    block.with_candles(count, false, false)
}

fn payload(s: Stack) -> bool {
    crate::alchemy::projectile_body(s).is_some()
}

/// A potion has a final hitter even when the victim pays no kill rewards.
/// This event lives only during host resolution of one simulation tick.
pub(super) struct PotionKill {
    pub owner: u64,
    pub victim: Entity,
    pub reward: Option<Creature>,
}
impl PotionKill {
    fn new(owner: u64, kind: Creature, victim: &Entity) -> Self {
        let credited =
            matches!(victim.body, Body::Creature(_)) || victim.zombie_villager().is_some();
        Self {
            owner,
            victim: victim.clone(),
            reward: credited.then_some(kind),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Alchemy {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) shells: BTreeMap<u64, wildlife::armadillo::Shell>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) wolf_armor: BTreeMap<u64, Stack>,
    // Numeric payloads in saves predate the full-strength splash rules.
    pub(super) bottles: BTreeMap<u64, u16>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) payloads: BTreeMap<u64, Stack>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    clouds: Vec<Cloud>,
    #[serde(skip)]
    sprays: Vec<Spray>,
    #[serde(skip)]
    ice_hits: Vec<ice::Hit>,
    #[serde(skip)]
    flashes: Vec<(u64, Point, Stack)>,
    affected: BTreeMap<u64, Vec<Dose>>,
    #[serde(skip)]
    natural_heat: BTreeMap<u64, conditions::Heat>,
    // Physical exposure is not a potion. Never synthesize an effect in
    // older saves or send an active dose to describe a terrain contact.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    powder: BTreeMap<u64, u16>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    conditions: BTreeMap<u64, Condition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reactions: Vec<reactions::Reaction>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(in crate::life) closed_water: BTreeMap<u64, u64>,
    // Only idle lines need this deadline. Older casts keep their existing
    // water history until the next missed bite starts a new wait.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(in crate::life) approaches: BTreeMap<u64, u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(in crate::life) rods: BTreeMap<u64, crate::furnishings::RodCast>,
    #[serde(skip)]
    burst: Vec<(Point, Dose, Option<u64>)>,
    // Poison and Harming bypass the ordinary melee/projectile alarm.
    #[serde(skip)]
    pub(super) hurt_silverfish: std::collections::BTreeSet<u64>,
}
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Condition {
    live_weakness: bool,
    resistance: u8,
    cold: u16,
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
pub(super) fn vitality_cap(
    e: &Entity,
    kind: Creature,
    owners: &BTreeMap<u64, u64>,
    mounts: &BTreeMap<u64, horses::Horse>,
) -> u16 {
    if e.fleece & 3 != 0
        && let Some(size) = e.cube_size()
    {
        return u16::from(size).pow(2);
    }
    match e.body {
        Body::Young(Creature::Slime | Creature::MagmaCube) => 2,
        _ if kind == Creature::Wolf && owners.contains_key(&e.id) => farming::TAMED_WOLF_HEALTH,
        _ if kind == Creature::Horse => mounts.get(&e.id).map_or(e.health, |h| h.traits.health),
        _ => kind.max_hp(),
    }
}
/// Effects travel with a creature between layers or into a hive.
/// Keep weaker pending doses as well.
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub(super) struct Suspended {
    effects: Vec<Dose>,
    condition: Option<Condition>,
}

impl Suspended {
    pub(super) fn valid(&self) -> bool {
        let mut canonical = Vec::new();
        for &dose in &self.effects {
            if dose.ticks == 0 || !conditions::accepts(Creature::Bee, dose.effect) {
                return false;
            }
            add_effect(&mut canonical, dose);
        }
        let has = |which| self.effects.iter().any(|d| d.effect == which);
        canonical == self.effects
            && self.condition.is_none_or(|c| {
                c.resistance < 5
                    && c.cold < 220
                    && (!c.live_weakness || has(Effect::Weakness))
                    && (c.resistance == 0 || has(Effect::Resistance))
                    && (c.cold == 0 || has(Effect::Freezing))
            })
    }
}

impl Alchemy {
    pub(super) fn suspend_creature(&mut self, id: u64) -> Suspended {
        self.natural_heat.remove(&id);
        self.powder.remove(&id);
        Suspended {
            effects: self.affected.remove(&id).unwrap_or_default(),
            condition: self.conditions.remove(&id),
        }
    }

    pub(super) fn house_bee(&mut self, id: u64) -> Suspended {
        let Suspended {
            mut effects,
            mut condition,
        } = self.suspend_creature(id);
        // The current step already used this dose. finish_step ages only
        // the bees still outside at the end of that same step.
        age_effects(&mut effects);
        let has = |which| effects.iter().any(|d| d.effect == which);
        if let Some(c) = condition.as_mut() {
            c.live_weakness &= has(Effect::Weakness);
            if !has(Effect::Resistance) {
                c.resistance = 0;
            }
            if !has(Effect::Freezing) {
                c.cold = 0;
            }
        }
        Suspended {
            effects,
            condition: condition.filter(|c| c.live_weakness || c.resistance > 0 || c.cold > 0),
        }
    }

    pub(super) fn resume_creature(&mut self, id: u64, state: Suspended) {
        if !state.effects.is_empty() {
            self.affected.insert(id, state.effects);
            if let Some(c) = state.condition {
                self.conditions.insert(id, c);
            }
        }
    }

    pub(super) fn clear_creature(&mut self, id: u64) {
        self.affected.remove(&id);
        self.conditions.remove(&id);
        self.natural_heat.remove(&id);
        self.powder.remove(&id);
    }

    pub(super) fn absorb(&mut self, id: u64, dose: Dose, modern: bool) {
        let effects = self.affected.entry(id).or_default();
        if (modern || self.conditions.contains_key(&id)) && dose.replaces_weakness(effects) {
            self.conditions.entry(id).or_default().live_weakness = modern;
        }
        add_effect(effects, dose);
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
            if let Some(condition) = self.conditions.get_mut(&id) {
                condition.live_weakness = false;
            }
        }
    }
    pub(super) fn infect(&mut self, id: u64) {
        self.natural_heat.remove(&id);
        self.powder.remove(&id);
        if let Some(effects) = self.affected.get_mut(&id) {
            effects.retain(|d| conditions::accepts(Creature::Zombie, d.effect));
            if let Some(c) = self.conditions.get_mut(&id) {
                c.cold = 0;
            }
        }
    }
    pub(super) fn attack(&self, id: u64, base: u8, curing: bool) -> u8 {
        let mut strength = u8::from(curing);
        let mut weakness = 0;
        if let Some(effects) = self.affected.get(&id) {
            for d in active_effects(effects) {
                match d.effect {
                    Effect::Strength => strength = strength.max(1 + d.amplifier),
                    Effect::Weakness => {
                        weakness = if self.conditions.get(&id).is_some_and(|c| c.live_weakness) {
                            4
                        } else {
                            2
                        }
                    }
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
                    _ => actor.gear.absorb(d, false),
                }
            }
        }
    }
    #[cfg(test)]
    pub(super) fn tick(
        &mut self,
        impacts: &[Impact],
        entities: &mut [Entity],
        owners: &BTreeMap<u64, u64>,
        mounts: &BTreeMap<u64, horses::Horse>,
    ) -> Vec<(u64, Creature, Entity)> {
        self.tick_protected(
            impacts,
            entities,
            owners,
            mounts,
            &wildlife::Families::default(),
        )
        .into_iter()
        .filter_map(|hit| Some((hit.owner, hit.reward?, hit.victim)))
        .collect()
    }
    /// Return only new, owner-attributed kills. Wildlife cleanup owns the item drops.
    pub(super) fn tick_protected(
        &mut self,
        impacts: &[Impact],
        entities: &mut [Entity],
        owners: &BTreeMap<u64, u64>,
        mounts: &BTreeMap<u64, horses::Horse>,
        families: &wildlife::Families,
    ) -> Vec<PotionKill> {
        let mut kills = Vec::new();
        self.burst.clear();
        self.hurt_silverfish.clear();
        for hit in impacts {
            if let Some(meta) = self.bottles.remove(&hit.projectile)
                && let Some(d) = dose(meta)
            {
                self.burst.push((hit.at, d, hit.owner));
            }
        }
        let live = !self.sprays.is_empty() || !self.clouds.is_empty();
        if !live && self.burst.is_empty() && self.affected.is_empty() {
            return kills;
        }
        'creatures: for e in entities {
            if e.health == 0
                || (matches!(e.body, Body::Creature(Creature::SulfurCube))
                    && families.primer.contains_key(&e.id))
            {
                continue;
            }
            let (Body::Creature(kind) | Body::Young(kind)) = e.body else {
                continue;
            };
            let before = e.health;
            let cap = vitality_cap(e, kind, owners, mounts);
            let undead = conditions::undead(kind);
            if live {
                let killer = self.live_creature(e, kind, cap, undead, families);
                if e.health == 0 {
                    if let Some(owner) = killer {
                        kills.push(PotionKill::new(owner, kind, e));
                    }
                    continue;
                }
            }
            for i in 0..self.burst.len() {
                let (pos, dose, owner) = self.burst[i];
                let Some((d, instant)) = incoming(dose, pos, e.at) else {
                    continue;
                };
                match d.effect {
                    Effect::Healing | Effect::Harming => {
                        let harm = (d.effect == Effect::Harming) ^ undead;
                        if harm {
                            if owner.is_some_and(|player| families.liked_by(e.id, player)) {
                                continue;
                            }
                            e.health = e.health.saturating_sub(self.unarmored_damage(e, instant));
                            if e.health == 0 {
                                if let Some(owner) = owner {
                                    kills.push(PotionKill::new(owner, kind, e));
                                }
                                continue 'creatures;
                            }
                        } else if e.health < cap {
                            e.health = e.health.saturating_add(instant.into()).min(cap);
                        }
                    }
                    _ if !conditions::accepts(kind, d.effect) => {}
                    _ => self.absorb(e.id, d, false),
                }
            }
            if self
                .active(e.id, Effect::Poison)
                .is_some_and(|d| d.pulse(25))
                && e.health > 1
            {
                e.health -= self.unarmored_damage(e, 1);
            }
            if kind == Creature::Silverfish && e.health > 0 && e.health < before {
                self.hurt_silverfish.insert(e.id);
            }
            if self
                .active(e.id, Effect::Regeneration)
                .is_some_and(|d| d.pulse(50))
                && e.health < cap
            {
                e.health += 1;
            }
        }
        kills
    }
    // Movement and heat resistance still apply on the final tick.
    pub(super) fn finish_step(&mut self, entities: &[Entity], now: u64) {
        self.affected.retain(|id, effects| {
            age_effects(effects);
            !effects.is_empty() && (!now.is_multiple_of(20) || entities.iter().any(|e| e.id == *id))
        });
        if now.is_multiple_of(20) {
            self.powder
                .retain(|id, _| entities.iter().any(|e| e.id == *id));
        }
        self.natural_heat.retain(|id, _| {
            self.affected
                .get(id)
                .is_some_and(|ds| ds.iter().any(|d| d.effect == Effect::Freezing))
        });
        self.conditions.retain(|id, condition| {
            let Some(effects) = self.affected.get(id) else {
                return false;
            };
            let active = |effect| effects.iter().any(|d| d.effect == effect);
            condition.live_weakness &= active(Effect::Weakness);
            if !active(Effect::Resistance) {
                condition.resistance = 0;
            }
            if !active(Effect::Freezing) {
                condition.cold = 0;
            }
            condition.live_weakness || condition.resistance > 0 || condition.cold > 0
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
