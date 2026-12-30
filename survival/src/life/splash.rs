use super::*;
use crate::alchemy::SPECTRAL;
use crate::alchemy::{Dose, Effect, active_effects, add_effect, age_effects, dose};
use std::collections::BTreeMap;
mod armor;
mod cloud;
mod coating;
pub(super) mod conditions;
pub(super) mod flight;
pub(super) mod ice;
mod luck;
mod meals;
mod reactions;
mod release;
pub(super) mod save;
#[cfg(test)]
mod validation;
pub(super) mod view;
use cloud::Cloud;
use release::Spray;

// A splash or wind burst puts out flames without leaving a water source.
pub(super) fn extinguished(block: Block) -> Option<Block> {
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
    pub counted_kind: Option<Creature>,
}
impl PotionKill {
    fn new(owner: u64, kind: Creature, victim: &Entity) -> Self {
        let counted =
            matches!(victim.body, Body::Creature(_)) || victim.zombie_villager().is_some();
        Self {
            owner,
            victim: victim.clone(),
            counted_kind: counted.then_some(kind),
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
    // Flight age and any Witch owner at impact, consumed by release_bottles.
    // Impact::owner is reserved for player IDs.
    #[serde(skip)]
    pub(super) bottle_hits: BTreeMap<u64, (u32, Option<u64>)>,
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
    pub(super) powder_phase: BTreeMap<u64, u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    conditions: BTreeMap<u64, Condition>,
    // Unsettled hundredths of a hit point survive even after effects expire.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    witch_damage: BTreeMap<u64, u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) armor_wounds: BTreeMap<u64, u64>,
    // Only Witches care whether their latest injury came from fire.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    last_fire: BTreeMap<u64, u64>,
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
    #[serde(skip)]
    pub(super) player_hits: BTreeMap<u64, u64>,
    // A later witch hit replaces the direct attacker, but the previous
    // player can still have kill credit. Both may hit during one tick.
    #[serde(skip)]
    witch_hits: std::collections::BTreeSet<u64>,
}
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Condition {
    // Heat and creature contact can happen after the potion pass. A new
    // rescue must receive its first pulse before any of its timers age.
    #[serde(skip)]
    pending_pulse: bool,
    live_weakness: bool,
    resistance: u8,
    cold: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hearts: Option<Hearts>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Hearts {
    #[serde(default)]
    fraction: u64,
    points: u8,
    ticks: u16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    apple: bool,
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
    // The old writer allowed unmarked juvenile cubes up to species
    // health. They retain that health but can only heal back to two.
    if matches!(e.body, Body::Young(Creature::Slime | Creature::MagmaCube))
        && e.form == Form::Natural
    {
        return 2;
    }
    e.base_health(kind, owners, mounts)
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
                c.hearts.is_none()
                    && c.resistance < 5
                    && c.cold < 220
                    && (!c.live_weakness || has(Effect::Weakness))
                    && (c.resistance == 0 || has(Effect::Resistance))
                    && (c.cold == 0 || has(Effect::Freezing))
            })
    }
}

impl Life {
    pub(super) fn apply_bottles(&mut self) -> Vec<PotionKill> {
        let mut kills = self.alchemy.tick_protected(
            &self.impacts,
            &mut self.entities,
            &mut rescue::hands!(self),
            |e, kind| {
                let cap = vitality_cap(e, kind, &self.environment.owner, &self.horses);
                (
                    self.horde.cap(e, cap),
                    combat::storm_protected(&self.creature_recovery, e, self.time),
                )
            },
        );
        // A lingering cloud may outlast its thrower's session. Keep PvP
        // and immunity rules intact when there is no living attacker.
        self.alchemy
            .player_hits
            .retain(|_, owner| self.combat_roster.online(*owner));
        kills.retain(|kill| self.combat_roster.online(kill.owner));
        for (&id, &owner) in &self.alchemy.player_hits {
            self.flowers.rose_mobs.remove(&id);
            self.recent_hits.credit(id, self.time, owner, true, false);
        }
        for &id in &self.alchemy.witch_hits {
            self.recent_hits.mob_hit(id);
        }
        kills
    }
}

impl Alchemy {
    pub(super) fn check_records(&self, ids: crate::life::identity::Issued) -> std::io::Result<()> {
        ids.map(&self.shells)?;
        for shell in self.shells.values() {
            shell.check_records(ids)?;
        }
        for id in self.clouds.iter().flat_map(Cloud::residents).chain(
            self.reactions
                .iter()
                .filter_map(reactions::Reaction::resident),
        ) {
            ids.actor(id)?;
        }
        ids.map(&self.wolf_armor)?;
        ids.map(&self.bottles)?;
        ids.map(&self.payloads)?;
        ids.map(&self.affected)?;
        ids.map(&self.powder)?;
        ids.map(&self.powder_phase)?;
        ids.map(&self.conditions)?;
        ids.map(&self.witch_damage)?;
        ids.map(&self.armor_wounds)?;
        ids.map(&self.last_fire)?;
        Ok(())
    }

    pub(super) fn clear_powder(&mut self, id: u64) {
        self.powder.remove(&id);
        self.powder_phase.remove(&id);
    }

    pub(super) fn suspend_creature(&mut self, id: u64) -> Suspended {
        self.natural_heat.remove(&id);
        self.clear_powder(id);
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

    pub(super) fn revive(&mut self, e: &Entity) {
        self.armor_wounds.remove(&e.id);
        // Powder exposure is environmental and survives effect removal.
        self.affected.remove(&e.id);
        self.conditions.remove(&e.id);
        self.natural_heat.remove(&e.id);
        let undead = matches!(e.body, Body::Creature(k) | Body::Young(k) if conditions::undead(k));
        for dose in rescue::doses() {
            if !undead || dose.effect != Effect::Regeneration {
                self.absorb(e.id, dose, true);
            }
        }
        let condition = self.conditions.entry(e.id).or_default();
        condition.pending_pulse = !undead;
        condition.hearts = Some(Hearts {
            fraction: 0,
            apple: false,
            points: 8,
            ticks: 100,
        });
    }

    // A new Witch may claim an ID before periodic save cleanup runs.
    pub(super) fn clear_witch(&mut self, id: u64) {
        self.witch_damage.remove(&id);
        self.last_fire.remove(&id);
    }

    pub(super) fn recent_fire(&self, id: u64, now: u64) -> bool {
        self.last_fire
            .get(&id)
            .is_some_and(|&tick| Self::fire_in_window(tick, now))
    }

    fn fire_in_window(tick: u64, now: u64) -> bool {
        now.checked_sub(tick).is_some_and(|age| age <= 40)
    }

    pub(super) fn begin_step(&mut self, now: u64) {
        // A restored injury must predate this turn. Real hits later
        // this turn may still influence the Witch's immediate response.
        self.last_fire
            .retain(|_, tick| *tick < now && Self::fire_in_window(*tick, now));
    }

    pub(super) fn record_injury(&mut self, e: &Entity, fire: Option<u64>) {
        if matches!(e.body, Body::Creature(Creature::Witch)) {
            if let Some(now) = fire.filter(|_| e.health > 0) {
                self.last_fire.insert(e.id, now);
            } else {
                self.last_fire.remove(&e.id);
            }
        }
    }

    pub(super) fn milk(&mut self, id: u64) {
        self.affected.remove(&id);
        self.conditions.remove(&id);
    }

    pub(super) fn clear_creature(&mut self, id: u64) {
        self.clear_witch(id);
        self.armor_wounds.remove(&id);
        self.milk(id);
        self.natural_heat.remove(&id);
        self.clear_powder(id);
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
        self.clear_powder(id);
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
    pub(super) fn actor(
        &self,
        actor: &mut Explorer,
        feet: Point,
        pvp: bool,
        roster: &achievements::CombatRoster,
    ) {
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
                    Effect::Harming => {
                        if actor.apply_hit(instant, 0, false)
                            && let Some(owner) = roster.resolve(*owner)
                        {
                            actor.attacked_by(Combatant::Player(owner));
                        }
                        actor.vitals.fatal(crate::vitals::FatalHit::Harming);
                    }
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
            &mut rescue::Hands {
                recovery: &mut wildlife::recovery::Recovery::default(),
                families: &mut wildlife::Families::default(),
                parcels: &mut BTreeMap::new(),
                flowers: &mut flowers::Flowers::default(),
            },
            |e, kind| (vitality_cap(e, kind, owners, mounts), false),
        )
        .into_iter()
        .filter_map(|hit| Some((hit.owner, hit.counted_kind?, hit.victim)))
        .collect()
    }

    pub(super) fn potion_wounded(&self, e: &Entity, cap: u16) -> bool {
        e.health < cap
            || e.health == cap
                && (self.armor_wounds.contains_key(&e.id)
                    || self.witch_damage.contains_key(&e.id)
                    || self.conditions.get(&e.id).is_some_and(|c| c.resistance > 0))
    }

    pub(super) fn potion_heal(&mut self, e: &mut Entity, amount: u8, cap: u16) {
        // Filling the visible health bar exactly leaves any fraction unpaid.
        // Only a Witch can owe more than a point across the two counters.
        let excess = u16::from(amount).saturating_sub(cap.saturating_sub(e.health));
        if excess > 0 {
            self.armor_wounds.remove(&e.id);
            let fifths = self
                .conditions
                .get_mut(&e.id)
                .map_or(0, |c| std::mem::take(&mut c.resistance));
            let magic = self.witch_damage.remove(&e.id).unwrap_or(0);
            let debt = 20 * u16::from(fifths) + u16::from(magic);
            if debt > 100 * excess {
                self.witch_damage.insert(e.id, (debt - 100 * excess) as u8);
            }
        }
        if e.health < cap {
            e.health = e.health.saturating_add(amount.into()).min(cap);
        }
    }

    fn magic_damage(
        &mut self,
        e: &mut Entity,
        amount: u8,
        owner: Option<u64>,
        hands: &mut rescue::Hands<'_>,
        protected: bool,
    ) -> bool {
        // Exposure still spends the cloud's retry interval. Only injury
        // and its credit are blocked, never healing or status effects.
        if !protected && let Some(damage) = self.magical_hit(e, amount) {
            if let Some(owner) = owner {
                self.player_hit(e.id, owner);
            }
            hands.injure(e, damage, self);
            return true;
        }
        false
    }

    fn player_hit(&mut self, id: u64, owner: u64) {
        self.player_hits.insert(id, owner);
        self.witch_hits.remove(&id);
    }

    // Some(0) is a fractional wound on a Witch. A fully resisted hit
    // grants no credit and cannot release previously saved damage.
    pub(super) fn magical_hit(&mut self, e: &Entity, amount: u8) -> Option<u16> {
        if e.health == 0 || amount == 0 {
            return None;
        }
        if !matches!(e.body, Body::Creature(Creature::Witch)) {
            let damage = self.unarmored_damage(e, amount);
            return (damage > 0).then_some(damage);
        }

        // Witches take 15% of the damage left after Resistance. Combine
        // the multipliers before rounding, including small poison pulses.
        let fifths = self
            .active(e.id, Effect::Resistance)
            .map_or(5, |d| 4u8.saturating_sub(d.amplifier));
        let hit = u16::from(amount) * u16::from(fifths) * 3;
        if hit == 0 {
            return None;
        }
        // A fractional hit can replace the previous source even when
        // the whole health counter stays unchanged.
        self.record_injury(e, None);
        self.infested_contact(e);
        let total = hit + u16::from(self.witch_damage.remove(&e.id).unwrap_or(0));
        let damage = self.spend_hearts(e.id, (total / 100) as u8);
        let remainder = (total % 100) as u8;
        if remainder > 0 && damage < e.health {
            self.witch_damage.insert(e.id, remainder);
        }
        Some(damage)
    }

    /// Remember damaging player hits even when another source finishes
    /// the victim later. Healing and fully resisted doses grant no credit.
    fn potion_damage(
        &mut self,
        e: &mut Entity,
        damage: u16,
        owner: Option<u64>,
        hands: &mut rescue::Hands<'_>,
    ) {
        if damage > 0
            && let Some(owner) = owner
        {
            self.player_hit(e.id, owner);
        }
        hands.injure(e, damage, self);
    }

    /// Return only new, owner-attributed kills. Wildlife cleanup owns the item drops.
    fn tick_protected(
        &mut self,
        impacts: &[Impact],
        entities: &mut [Entity],
        hands: &mut rescue::Hands<'_>,
        defenses: impl Fn(&Entity, Creature) -> (u16, bool),
    ) -> Vec<PotionKill> {
        let mut kills = Vec::new();
        self.player_hits.clear();
        self.witch_hits.clear();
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
                    && hands.families.primer.contains_key(&e.id))
            {
                continue;
            }
            let (Body::Creature(kind) | Body::Young(kind)) = e.body else {
                continue;
            };
            let before = e.health;
            let (cap, protected) = defenses(e, kind);
            let undead = conditions::undead(kind);
            if live {
                let killer = self.live_creature(e, kind, cap, undead, hands, protected);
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
                            if owner.is_some_and(|player| hands.families.liked_by(e.id, player)) {
                                continue;
                            }
                            self.magic_damage(e, instant, owner, hands, protected);
                            if e.health == 0 {
                                if let Some(owner) = owner {
                                    kills.push(PotionKill::new(owner, kind, e));
                                }
                                continue 'creatures;
                            }
                        } else {
                            self.potion_heal(e, instant, cap);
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
                self.magic_damage(e, 1, None, hands, protected);
            }
            if kind == Creature::Silverfish && e.health > 0 && e.health < before {
                self.hurt_silverfish.insert(e.id);
            }
            if self
                .active(e.id, Effect::Regeneration)
                .is_some_and(|d| d.pulse(50))
            {
                self.potion_heal(e, 1, cap);
            }
            if let Some(condition) = self.conditions.get_mut(&e.id) {
                condition.pending_pulse = false;
            }
        }
        kills
    }
    // Movement and heat resistance still apply on the final tick.
    pub(super) fn finish_step(&mut self, entities: &[Entity], now: u64) {
        self.affected.retain(|id, effects| {
            if !self.conditions.get(id).is_some_and(|c| c.pending_pulse) {
                age_effects(effects);
            }
            !effects.is_empty() && (!now.is_multiple_of(20) || entities.iter().any(|e| e.id == *id))
        });
        if now.is_multiple_of(20) {
            self.armor_wounds
                .retain(|id, _| entities.iter().any(|e| e.health > 0 && e.id == *id));
            self.powder
                .retain(|id, _| entities.iter().any(|e| e.id == *id));
            if !self.witch_damage.is_empty() || !self.last_fire.is_empty() {
                let alive: std::collections::BTreeSet<_> = entities
                    .iter()
                    .filter(|e| e.health > 0 && matches!(e.body, Body::Creature(Creature::Witch)))
                    .map(|e| e.id)
                    .collect();
                self.witch_damage.retain(|id, _| alive.contains(id));
                self.last_fire.retain(|id, _| alive.contains(id));
            }
        }
        self.natural_heat.retain(|id, _| {
            self.affected
                .get(id)
                .is_some_and(|ds| ds.iter().any(|d| d.effect == Effect::Freezing))
        });
        self.conditions.retain(|id, condition| {
            let effects = self.affected.get(id).map(Vec::as_slice).unwrap_or_default();
            if effects.is_empty()
                && !(condition.hearts.is_some_and(|h| h.apple)
                    && entities.iter().any(|e| e.id == *id))
            {
                return false;
            }
            let active = |effect| effects.iter().any(|d| d.effect == effect);
            condition.live_weakness &= active(Effect::Weakness);
            if !active(Effect::Resistance) {
                condition.resistance = 0;
            }
            if !active(Effect::Freezing) {
                condition.cold = 0;
            }
            if !condition.pending_pulse
                && let Some(hearts) = &mut condition.hearts
            {
                hearts.ticks -= 1;
                if hearts.ticks == 0 {
                    condition.hearts = None;
                }
            }
            condition.live_weakness
                || condition.resistance > 0
                || condition.cold > 0
                || condition.hearts.is_some()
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
            splash.actor(&mut actor, [distance, 0., 0.], false, &Default::default());
            assert_eq!(actor.vitals.health, 20);
            splash.actor(&mut actor, [distance, 0., 0.], true, &Default::default());
            assert_eq!(actor.vitals.health, health);
        }
        let mut actor = Explorer::default();
        actor.gear.absorb(
            Dose {
                effect: Effect::Resistance,
                ticks: 100,
                amplifier: 1,
                splash: false,
            },
            true,
        );
        let mut chest = Stack::one(311);
        let mut spells = chest.spells();
        spells.add(0, 4);
        chest.enchant(spells);
        actor.gear.armor[1] = Some(chest);
        splash.actor(&mut actor, [0.; 3], true, &Default::default());
        assert!((actor.vitals.exact_health() - 13.952).abs() < 1e-4);
        assert_eq!(actor.gear.armor[1], Some(chest));
    }
}
