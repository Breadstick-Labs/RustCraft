//! An infected resident keeps the same entity, birthplace and career. The
//! host owns the cure and items.
use super::*;
use std::collections::BTreeMap;
use villagers::{Origin, Outfit, Profession};
mod gear;
mod reputation;
#[cfg(test)]
mod tests;
mod view;
pub use super::trader::TraderOffer;
pub use view::{Patient, TraderStock, VillageView};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct Recovery {
    patients: BTreeMap<u64, Infection>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) emerging: BTreeMap<u64, u8>,
    // Pickup permission and enchanted or acquired stacks are independent.
    // The kit alone cannot represent enchantments, provenance or wear.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    scavengers: BTreeMap<u64, gear::Worn>,
    // Marked chickens keep their reward and stop laying after dismount.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(in crate::life) jockey_chickens: BTreeSet<u64>,
    grateful: BTreeMap<u64, BTreeSet<u64>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    opinions: BTreeMap<u64, BTreeMap<u64, reputation::Opinion>>,
    dizzy: BTreeMap<u64, u64>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(in crate::life) cages: BTreeSet<Cell>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Infection {
    cure: Option<Cure>,
    gear: gear::Worn,
    // Young patients have an origin-only appearance. Remember the one
    // profession that survives an untraded cure until the child grows up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    young_nitwit: bool,
    // Kill credit lasts only until this step's removal pass.
    #[serde(skip)]
    credited: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Cure {
    owner: u64,
    left: u16,
}

fn starting_profession(roll: u64) -> Profession {
    let draw = mix(roll ^ 0x17da_2094);
    Profession::ALL[(draw % Profession::ALL.len() as u64) as usize]
}

impl Recovery {
    pub(in crate::life) fn check_records(
        &self,
        ids: crate::life::identity::Issued,
    ) -> std::io::Result<()> {
        ids.map(&self.patients)?;
        ids.map(&self.emerging)?;
        ids.map(&self.scavengers)?;
        ids.map(&self.grateful)?;
        ids.map(&self.opinions)?;
        ids.map(&self.dizzy)?;
        ids.set(&self.jockey_chickens)?;
        Ok(())
    }

    pub(super) fn admit(&mut self, id: u64) {
        self.patients.entry(id).or_default();
    }

    /// A zombie villager's own egg gives its child a fresh profession
    /// without the gear and age rolls of an ordinary surface spawn.
    pub(super) fn admit_egg_child(&mut self, id: u64, roll: u64) {
        self.patients.insert(
            id,
            Infection {
                young_nitwit: starting_profession(roll) == Profession::Nitwit,
                ..Default::default()
            },
        );
    }

    pub(in crate::life) fn is_empty(&self) -> bool {
        self.patients.is_empty()
            && self.emerging.is_empty()
            && self.scavengers.is_empty()
            && self.jockey_chickens.is_empty()
            && self.grateful.is_empty()
            && self.opinions.is_empty()
            && self.dizzy.is_empty()
            && self.cages.is_empty()
    }

    fn prune(
        &mut self,
        entities: &[Entity],
        now: u64,
        living: Option<&BTreeSet<u64>>,
    ) -> Vec<Stack> {
        let mut lost = Vec::new();
        self.scavengers.retain(|&id, gear| {
            let keep = match living {
                Some(alive) => alive.contains(&id),
                None => entities
                    .iter()
                    .any(|e| e.id == id && matches!(e.body, Body::Creature(_) | Body::Young(_))),
            };
            if !keep {
                lost.extend(gear.acquired());
            }
            keep
        });
        self.emerging.retain(|id, remaining| {
            (1..=136).contains(remaining)
                && entities
                    .iter()
                    .any(|e| e.id == *id && matches!(e.body, Body::Creature(Creature::Warden)))
        });
        self.patients.retain(|&id, patient| {
            let keep = entities
                .iter()
                .any(|e| e.id == id && e.zombie_villager().is_some());
            if !keep {
                lost.extend(patient.gear.acquired());
            }
            keep
        });
        self.prune_opinions(entities, now, living);
        self.grateful.retain(|&id, _| {
            entities
                .iter()
                .any(|e| e.id == id && (e.villager().is_some() || e.zombie_villager().is_some()))
        });
        self.dizzy.retain(|&id, until| {
            *until > now
                && entities
                    .iter()
                    .any(|e| e.id == id && e.villager().is_some())
        });
        lost
    }

    pub(in crate::life) fn assign_solo_owner(&mut self, owner: u64) {
        for p in self.patients.values_mut() {
            if let Some(cure) = &mut p.cure
                && cure.owner == 0
            {
                cure.owner = owner;
            }
        }
        for customers in self.opinions.values_mut() {
            if let Some(record) = customers.remove(&0) {
                customers.entry(owner).or_insert(record);
            }
        }
        for owners in self.grateful.values_mut() {
            if owners.remove(&0) {
                owners.insert(owner);
            }
        }
    }

    pub(super) fn cured(&self, id: u64) -> bool {
        self.grateful
            .get(&id)
            .is_some_and(|owners| !owners.is_empty())
    }

    pub(super) fn grateful(&self, id: u64, owner: u64) -> bool {
        self.grateful.get(&id).is_some_and(|s| s.contains(&owner))
    }
}

impl crate::life::Actor {
    pub fn zombie_villager(&self) -> Option<Outfit> {
        let young = match self.body {
            Body::Creature(Creature::Zombie) => false,
            Body::Young(Creature::Zombie) => true,
            _ => return None,
        };
        let Form::Infected(look) = self.form else {
            return None;
        };
        (!young || look.profession == Profession::Unemployed).then_some(look)
    }
}

pub(super) fn infected(at: Point, roll: u64) -> Mob {
    Mob {
        infected: true,
        ..Mob::unowned(
            Creature::Zombie,
            at,
            mix(roll ^ 0x79cc_cc27).is_multiple_of(20),
        )
    }
}

#[derive(Default)]
pub(super) struct WeaponImpact {
    pub(super) looting: u8,
    pub(super) knockback: u8,
    pub(super) piglin_gored: bool,
}

fn dangerous(difficulty: Difficulty, roll: u64) -> bool {
    match difficulty {
        Difficulty::Easy | Difficulty::Peaceful => false,
        Difficulty::Normal => mix(roll ^ 0x5622_2523) & 1 == 0,
        Difficulty::Hard => true,
    }
}

impl Life {
    /// Peaceful and administrative removal can bypass death and its drops.
    /// Retire the backing stores of any carried boxes, hives and books.
    pub(in crate::life) fn prune_recovery(&mut self, living: Option<&BTreeSet<u64>>) {
        for item in self.recovery.prune(&self.entities, self.time, living) {
            self.discard_home(item);
        }
    }

    pub(super) fn infected_arrival(&mut self, w: &World, mob: Mob, roll: u64) {
        let mut look = Outfit::newcomer(Origin::at(w, mob.at));
        let profession = starting_profession(roll);
        let body = if mob.young {
            Body::Young(Creature::Zombie)
        } else {
            look.profession = profession;
            Body::Creature(Creature::Zombie)
        };
        self.entity(mob.at, body, 20);
        let e = self.entities.last_mut().unwrap();
        e.form = Form::Infected(look);
        self.recovery.patients.insert(
            e.id,
            Infection {
                gear: gear::Worn::spawn(self.rules.difficulty, roll),
                young_nitwit: mob.young && profession == Profession::Nitwit,
                ..Default::default()
            },
        );
    }

    fn warn_endermites(&mut self, w: &World, id: u64, at: Point, attacker: u64) {
        // The call covers a one-block volume starting at the victim's
        // feet, extended by follow range horizontally and ten vertically.
        let species = Creature::Endermite.species();
        let reach = f32::from(species.follow_range);
        let [width, height, _] = species.adult;
        for e in &self.entities {
            if e.health == 0
                || !matches!(e.body, Body::Creature(Creature::Endermite))
                || w.loaded_block(cell(e.at)).is_none()
            {
                continue;
            }
            let [x, y, z] = std::array::from_fn(|i| e.at[i] - at[i]);
            let close = |gap: f32| gap > -reach - width * 0.5 && gap < 1. + reach + width * 0.5;
            if close(x)
                && close(z)
                && y > -10. - height
                && y < 11.
                && let Some(brain) = self.brains.get_mut(&e.id)
                && (e.id == id || brain.quarry_report().is_none() && brain.defend.is_none())
            {
                brain.defend = Some((attacker, self.time.saturating_add(200)));
            }
        }
    }

    pub(super) fn creature_strike(&mut self, w: &World, id: u64, source: Mob) {
        self.resolve_strike(w, id, source, &mut WeaponImpact::default());
    }

    /// Direct blows raise a stationary guardian's spines before the blow
    /// itself is resolved. Do not send another melee action back through
    /// this path. Returned damage cannot recursively trigger other spines.
    pub(super) fn answer_spines(&mut self, index: usize, attacker: u64) {
        let target = &self.entities[index];
        if !matches!(
            target.body,
            Body::Creature(Creature::Guardian | Creature::ElderGuardian)
        ) || attacker == target.id
            || self.brains.get(&target.id).is_some_and(|b| !b.spines())
        {
            return;
        }
        let Some(source) = self
            .entities
            .iter_mut()
            .find(|e| e.id == attacker && e.health > 0)
        else {
            return;
        };
        let hit = self
            .alchemy
            .creature_hit(&mut self.creature_recovery, source, self.time, 2);
        if hit > 0 {
            let (damage, _) = self.alchemy.physical_hit(source, hit, &mut self.recovery);
            rescue::hands!(self).injure(source, damage, &mut self.alchemy);
        }
    }

    pub(super) fn resolve_strike(
        &mut self,
        w: &World,
        id: u64,
        source: Mob,
        impact: &mut WeaponImpact,
    ) {
        let mut mouth = None;
        let mut base = if source.cube_size().is_some() {
            source.cube_damage()
        } else if source.killer_rabbit() {
            rabbits::DAMAGE
        } else if source.kind == Creature::Fox {
            let bite = source.kind.species().hit;
            if let Some(item) = self.families.fox_weapon(source.id) {
                mouth = Some(item.active_spells());
                combat::armed_hit(bite, item)
            } else {
                bite
            }
        } else if source.kind == Creature::Goat {
            if source.young { 1 } else { 2 }
        } else if source.kind == Creature::IronGolem {
            Mob::guard_power(source.id, self.time, Difficulty::Normal)
        } else if source.tusked() {
            Mob::tusk_damage(source.young, source.id, self.time)
        } else if source.hunter()
            || matches!(
                source.kind,
                Creature::Guardian
                    | Creature::ElderGuardian
                    | Creature::Warden
                    | Creature::Nautilus
                    | Creature::ZombieNautilus
                    | Creature::Dolphin
                    | Creature::PolarBear
                    | Creature::Panda
                    | Creature::Frog
                    | Creature::Wolf
                    | Creature::Cat
                    | Creature::Ocelot
            )
        {
            source.kind.species().hit
        } else {
            2
        };
        let mut dose = None;
        if (source.hunter() || source.archer())
            && let Some(brain) = self.brains.get(&source.id)
            && let Some(attacker) = self.entities.iter().find(|e| e.id == source.id)
        {
            base = brain.hit_strength(attacker, &self.recovery);
            dose = brain.melee_dose(attacker, &self.recovery, self.rules.difficulty);
        }
        let world_time = self.world_time();
        let Some(index) = self
            .entities
            .iter()
            .position(|e| e.id == id && e.health > 0)
        else {
            return;
        };
        if source.kind == Creature::Goat
            && matches!(
                self.entities[index].body,
                Body::Creature(Creature::ArmorStand)
            )
        {
            // The ram can move a stand, never hurt it or count as a tap.
            if self.rules.mob_griefing {
                let impulse = goats::ram_impulse(source, self.entities[index].at);
                self.displays.entry(id).or_default().ram(impulse);
            }
            return;
        }
        if !matches!(source.kind, Creature::Guardian | Creature::ElderGuardian) {
            self.answer_spines(index, source.id);
        }
        let e = &mut self.entities[index];
        if combat::storm_protected(&self.creature_recovery, e, self.time) {
            return;
        }
        let undead = matches!(
            source.kind,
            Creature::Zombie | Creature::Frostbite | Creature::Husk | Creature::Drowned
        );
        let bite = undead && e.villager().is_some();
        // A second attacker may already have converted this target.
        if undead && e.zombie_villager().is_some() {
            return;
        }
        // A kinetic thrust uses the creature's base power. Strength and
        // Weakness only modify ordinary melee.
        let damage = self
            .brains
            .get(&source.id)
            .and_then(|b| b.creature_spear(id, self.time))
            .map_or_else(
                || self.recovery.attack(&self.alchemy, source.id, base),
                |hit| self.recovery.spear_damage(source.id, hit.damage),
            );
        if self.families.launch_cube(
            e,
            std::array::from_fn(|i| e.at[i] - source.at[i]),
            f32::from(damage),
            0.5,
        ) {
            return;
        }
        let (damage, landed) = self.alchemy.physical_hit(e, damage, &mut self.recovery);
        if Brain::axolotl_impact(&mut self.brains, w, e, self.time, damage) {
            self.alchemy.grant_regeneration(e.id, 200);
        }
        rescue::hands!(self).injure(e, damage, &mut self.alchemy);
        if landed {
            if source.kind.nautilus() {
                impact.knockback = 1;
            }
            if let Some(spells) = mouth {
                // Rescue can consume the defender's totem and grant fire
                // resistance on this very hit. Never shorten an existing burn.
                let fire = spells.level(20);
                if fire > 0
                    && (e.health == 0 || !self.alchemy.fireproof(id))
                    && let Body::Creature(kind) | Body::Young(kind) = e.body
                    && !kind.fireproof()
                {
                    let end = self.burning.entry(id).or_default();
                    *end = (*end).max(self.time + u64::from(fire) * 80);
                }
                if e.health == 0 {
                    impact.looting = spells.level(21);
                } else {
                    impact.knockback = spells.level(19);
                }
            }
            self.flowers.rose_mobs.remove(&id);
            self.horde
                .bitten(e, self.brains.get(&e.id), source, self.rules);
        }
        if landed {
            self.recent_hits.mob_hit(id);
        }
        if landed
            && source.kind == Creature::Wolf
            && let Some(owner) = source.owner
        {
            self.recent_hits
                .credit(id, self.time, owner, false, e.health == 0);
            if e.health == 0 {
                self.achievements.defeated(owner, w, e);
                self.recovery.reward(&mut self.encounter, e, self.time);
                let drops = crate::life::loot::rewards(
                    e,
                    self.time,
                    0,
                    &self.burning,
                    self.brains.get(&id),
                    &self.recovery,
                    &self.jockeys,
                );
                for (at, stack) in drops.into_iter().flatten() {
                    self.drop_stack(at, stack);
                }
                return;
            }
        }
        if e.health == 0 && matches!(e.body, Body::Creature(Creature::Creeper)) {
            let point = e.at;
            self.creeper_record(w, id, point, source.kind);
            return;
        }
        // Fleeing interrupts a draw. Remember the bite so the archer can
        // return fire once it is clear of the wolf.
        if landed
            && e.health > 0
            && source.kind == Creature::Wolf
            && e.weapon() == Weapon::Bow
            && let Some(me) = Mob::snapshot(e, &self.environment, false, self.time)
            && me.archer()
        {
            let brain = self
                .brains
                .entry(id)
                .or_insert_with(|| Brain::new(me, self.time));
            brain.defend = Some((source.id, self.time + 200));
        }
        if landed && e.health > 0 && source.kind == Creature::Goat {
            if let Some(brain) = self.brains.get_mut(&id) {
                brain.receive_ram(e, source);
            }
            // Herd or pack defense is not activated by an incidental ram.
            if let Body::Creature(kind) | Body::Young(kind) = e.body
                && !matches!(
                    kind,
                    Creature::Hoglin
                        | Creature::Zoglin
                        | Creature::Piglin
                        | Creature::PiglinBrute
                        | Creature::Warden
                        | Creature::Wither
                        | Creature::Vindicator
                )
            {
                return;
            }
        }
        if landed
            && e.health > 0
            && matches!(
                e.body,
                Body::Creature(Creature::PolarBear | Creature::Panda)
                    | Body::Young(Creature::PolarBear | Creature::Panda)
            )
            && let Some(me) = Mob::snapshot(e, &self.environment, false, self.time)
        {
            let attacker = brain::Focus::Creature(source.id);
            if me.kind == Creature::Panda {
                self.warn_pandas(me, attacker, source.at);
            } else {
                self.warn_bears(me, attacker, source.at);
            }
            return;
        }
        if landed
            && e.health > 0
            && source.kind == Creature::IronGolem
            && let Some(brain) = self.brains.get_mut(&id)
        {
            brain.receive_swing(e);
        }
        if landed
            && e.health > 0
            && matches!(e.body, Body::Creature(Creature::IronGolem))
            && let Some(me) = Mob::snapshot(e, &self.environment, false, self.time)
        {
            self.provoke_guardian(me, brain::Focus::Creature(source.id));
            return;
        }
        if landed
            && e.health > 0
            && matches!(
                e.body,
                Body::Creature(Creature::Wolf) | Body::Young(Creature::Wolf)
            )
            && let Some(me) = Mob::snapshot(e, &self.environment, false, self.time)
        {
            self.warn_pack(me, brain::Focus::Creature(source.id), source.at);
            return;
        }
        if e.health > 0 && e.armadillo() {
            self.startle_shell(Some(w), id, brain::Focus::Creature(source.id));
            return;
        }
        if source.kind == Creature::Axolotl
            && landed
            && e.health == 0
            && let Body::Creature(kind) | Body::Young(kind) = e.body
            && pond::passive_prey(kind, matches!(e.body, Body::Young(_)))
        {
            self.families
                .hunt_pause
                .insert(source.id, self.time.saturating_add(2400));
        }
        if landed
            && e.health > 0
            && source.tusked()
            && let Some(brain) = self.brains.get_mut(&id)
        {
            brain.receive_tusk(e, source, self.time);
        }
        if landed
            && e.health > 0
            && let Body::Creature(kind) | Body::Young(kind) = e.body
        {
            if kind == Creature::Piglin
                && source.kind != Creature::Piglin
                && let Some(brain) = self.brains.get_mut(&id)
            {
                brain.interrupt_barter(matches!(e.body, Body::Young(_)), false);
            }
            if let Some(dose) = dose {
                self.alchemy.apply_coating(id, kind, dose);
            }
            if source.kind == Creature::WitherSkeleton
                && !matches!(kind, Creature::Wither | Creature::WitherSkeleton)
            {
                self.flowers.struck_mobs.dose(id, self.time);
            }
        }
        if landed
            && e.health > 0
            && matches!(
                e.body,
                Body::Creature(Creature::WanderingTrader | Creature::TraderLlama | Creature::Llama)
                    | Body::Young(Creature::TraderLlama | Creature::Llama)
            )
            && let Some(struck) = Mob::snapshot(e, &self.environment, false, self.time)
        {
            self.protect_caravan(struck, brain::Focus::Creature(source.id));
            return;
        }
        if landed
            && e.health > 0
            && matches!(e.body, Body::Creature(kind) if kind.nautilus())
            && let Some(struck) = Mob::snapshot(e, &self.environment, false, self.time)
        {
            self.provoke_nautilus(struck, brain::Focus::Creature(source.id));
            return;
        }
        if landed
            && e.health > 0
            && matches!(e.body, Body::Creature(Creature::Dolphin))
            && let Some(struck) = Mob::snapshot(e, &self.environment, false, self.time)
        {
            self.warn_pod(struck, brain::Focus::Creature(source.id));
            return;
        }
        if landed
            && e.health > 0
            && source.kind != Creature::Endermite
            && matches!(e.body, Body::Creature(Creature::Endermite))
        {
            let at = e.at;
            self.warn_endermites(w, id, at, source.id);
            return;
        }
        if landed && e.health > 0 && e.bee() {
            let point = e.at;
            self.alarmed_by_mob(point, source.id);
            return;
        }
        if landed
            && e.health > 0
            && source.kind == Creature::Hoglin
            && matches!(e.body, Body::Creature(Creature::Piglin))
        {
            impact.piglin_gored = true;
            return;
        }
        if landed && e.health > 0 && e.glow_squid() {
            e.squirt();
            self.alarm(id, source.owner.unwrap_or(0), source.at);
            return;
        }
        if landed
            && e.health > 0
            && matches!(
                e.body,
                Body::Creature(Creature::Hoglin) | Body::Young(Creature::Hoglin)
            )
            && let Some(mut victim) = e.collision_body()
        {
            victim.id = id;
            self.warn_herd(victim, source.id);
            return;
        }
        if e.health > 0
            || !bite
            || self.mill.as_ref().is_some_and(|m| m.trader == Some(id))
            || !dangerous(
                self.rules.difficulty,
                w.seed() ^ id.rotate_left(13) ^ source.id.rotate_left(30) ^ self.time,
            )
        {
            return;
        }
        let look = e.villager().unwrap();
        if look.profession.offer().is_some() {
            self.careers
                .entry(id)
                .or_insert_with(|| villagers::Career::legacy(e))
                .suspend();
        }
        let young_nitwit = matches!(e.body, Body::Young(_))
            && self.recovery.cured(id)
            && matches!(
                e.form,
                Form::Villager {
                    outfit: Outfit {
                        profession: Profession::Nitwit,
                        ..
                    },
                    ..
                }
            );
        e.form = Form::Infected(look);
        e.body = if matches!(e.body, Body::Young(_)) {
            Body::Young(Creature::Zombie)
        } else {
            Body::Creature(Creature::Zombie)
        };
        e.health = 20;
        self.alchemy.armor_wounds.remove(&id);
        let local = self
            .night_watch
            .strength_at(cell(e.at), self.rules.difficulty, world_time);
        self.horde
            .convert(e, mix(w.seed() ^ self.time ^ id.rotate_left(19)), local);
        self.recent_hits.forget(id);
        self.families.forget(id);
        self.environment.love.remove(&id);
        self.creature_recovery.remove(&id);
        self.alchemy.infect(id);
        self.brains.remove(&id);
        self.recovery.dizzy.remove(&id);
        self.recovery.patients.insert(
            id,
            Infection {
                young_nitwit,
                ..Default::default()
            },
        );
    }

    pub(in crate::life) fn try_cure(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        index: usize,
        player: Option<&Player>,
    ) -> bool {
        let e = &self.entities[index];
        let Some(hand) = a
            .held(aim.slot)
            .filter(|s| s.id == 322 && e.zombie_villager().is_some())
        else {
            return false;
        };
        let eye = player.map_or_else(|| above(aim.feet, 1.62), |p| p.eye().to_array());
        let middle = above(
            e.at,
            if matches!(e.body, Body::Young(_)) {
                0.5
            } else {
                1.
            },
        );
        if e.health == 0
            || hand.meta != 0
            || !hand.valid()
            || !self.alchemy.weak(e.id)
            || !clear_line(w, eye, middle)
        {
            return true;
        }
        let patient = self.recovery.patients.entry(e.id).or_default();
        if patient.cure.is_some() {
            return true;
        }
        let draw = mix(w.seed() ^ e.id.rotate_left(29) ^ self.time ^ 0x6933_69a5);
        patient.cure = Some(Cure {
            owner: a.owner,
            left: 3600 + (draw % 2401) as u16,
        });
        self.alchemy.lift_weakness(e.id);
        consume(a.held_mut(aim.slot));
        a.journal.use_item(322);
        true
    }

    pub(super) fn tend_patients(&mut self, w: &World, mobs: &[(usize, Mob)], players: &[Observer]) {
        // Indices can shift when a creeper explodes. Match by persistent ID.
        for &(_, m) in mobs {
            if !m.infected {
                continue;
            }
            let Some(e) = self
                .entities
                .iter_mut()
                .find(|e| e.id == m.id && e.health > 0)
            else {
                continue;
            };
            let Some(look) = e.zombie_villager() else {
                continue;
            };
            let id = e.id;
            let Some(Infection {
                cure: Some(cure),
                young_nitwit,
                ..
            }) = self.recovery.patients.get_mut(&id)
            else {
                continue;
            };
            let draw = mix(w.seed() ^ id.rotate_left(37) ^ self.time);
            cure.left = cure.left.saturating_sub(progress(w, cell(e.at), draw));
            if cure.left != 0 {
                continue;
            }
            let owner = cure.owner;
            self.recovery.dizzy.insert(id, self.time + 200);
            e.health = 20;
            self.alchemy.armor_wounds.remove(&id);
            e.age = 0;
            e.body = if m.young {
                Body::Young(Creature::Villager)
            } else {
                Body::Creature(Creature::Villager)
            };
            let outfit = if m.young && *young_nitwit {
                Outfit {
                    profession: Profession::Nitwit,
                    ..look
                }
            } else {
                look
            };
            let exhausted = look.profession.offer().is_some()
                && self.careers.entry(id).or_default().exhausted();
            e.form = Form::Villager { outfit, exhausted };
            self.recovery.thank(id, owner, self.time);
            // The starter must still be in this dimension when the patient
            // recovers. Another player's presence can keep the patient ticking.
            if players.iter().any(|o| !o.position_only && o.owner == owner) {
                self.achievements
                    .award(owner, crate::progress::Goal::CureVillager);
            }
            self.brains.remove(&id);
            self.creature_recovery.remove(&id);
            self.recent_hits.forget(id);
            let cured = e.clone();
            self.release_gear(&cured, None);
        }
    }
}

fn progress(w: &World, [x, y, z]: Cell, draw: u64) -> u16 {
    if !draw.is_multiple_of(100) {
        return 1;
    }
    let (mut blocks, mut step) = (0, 1);
    for dx in -4..=4 {
        for dy in -4..=4 {
            for dz in -4..=4 {
                if w.loaded_block([x + dx, y + dy, z + dz])
                    .is_some_and(|b| matches!(b.launch_id(), 26 | 101))
                {
                    blocks += 1;
                    if mix(draw ^ blocks) % 10 < 3 {
                        step += 1;
                    }
                    if blocks == 14 {
                        return step;
                    }
                }
            }
        }
    }
    step
}
