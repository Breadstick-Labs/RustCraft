//! An infected resident keeps the same entity, birthplace and career. The
//! host owns the cure and items.
use super::*;
use std::collections::BTreeMap;
use villagers::{Origin, Outfit, Profession};
mod gear;
#[cfg(test)]
mod tests;
mod view;
pub use super::trader::TraderOffer;
pub use view::{Patient, TraderStock, VillageView};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct Recovery {
    patients: BTreeMap<u64, Infection>,
    grateful: BTreeMap<u64, BTreeSet<u64>>,
    dizzy: BTreeMap<u64, u64>,
    pub(in crate::life) cages: BTreeSet<Cell>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Infection {
    cure: Option<Cure>,
    gear: gear::Worn,
    // Kill credit lasts only until this step's removal pass.
    #[serde(skip)]
    credited: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Cure {
    owner: u64,
    left: u16,
}

impl Recovery {
    pub(super) fn admit(&mut self, id: u64) {
        self.patients.entry(id).or_default();
    }

    pub(in crate::life) fn is_empty(&self) -> bool {
        self.patients.is_empty()
            && self.grateful.is_empty()
            && self.dizzy.is_empty()
            && self.cages.is_empty()
    }

    pub(in crate::life) fn prune(&mut self, entities: &[Entity], now: u64) {
        self.patients.retain(|&id, _| {
            entities
                .iter()
                .any(|e| e.id == id && e.zombie_villager().is_some())
        });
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
    }

    pub(in crate::life) fn assign_solo_owner(&mut self, owner: u64) {
        for p in self.patients.values_mut() {
            if let Some(cure) = &mut p.cure
                && cure.owner == 0
            {
                cure.owner = owner;
            }
        }
        for owners in self.grateful.values_mut() {
            if owners.remove(&0) {
                owners.insert(owner);
            }
        }
    }

    pub(super) fn grateful(&self, id: u64, owner: u64) -> bool {
        self.grateful.get(&id).is_some_and(|s| s.contains(&owner))
    }
}

impl Entity {
    pub fn zombie_villager(&self) -> Option<Outfit> {
        let young = match self.body {
            Body::Creature(Creature::Zombie) => false,
            Body::Young(Creature::Zombie) => true,
            _ => return None,
        };
        let look = Outfit::from_code(self.fleece, young);
        // Reject zero, future codes, a living seller's exhausted flag and
        // professions on children, even on a malformed old snapshot.
        (look.code() == self.fleece).then_some(look)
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

fn dangerous(difficulty: Difficulty, roll: u64) -> bool {
    match difficulty {
        Difficulty::Easy | Difficulty::Peaceful => false,
        Difficulty::Normal => mix(roll ^ 0x5622_2523) & 1 == 0,
        Difficulty::Hard => true,
    }
}

impl Life {
    pub(super) fn infected_arrival(&mut self, w: &World, mob: Mob, roll: u64) {
        let mut look = Outfit::newcomer(Origin::at(w, mob.at));
        let body = if mob.young {
            Body::Young(Creature::Zombie)
        } else {
            let draw = mix(roll ^ 0x17da_2094);
            look.profession = Profession::ALL[(draw % Profession::ALL.len() as u64) as usize];
            Body::Creature(Creature::Zombie)
        };
        self.entity(mob.at, body, 20);
        let e = self.entities.last_mut().unwrap();
        e.fleece = look.code();
        self.recovery.patients.insert(
            e.id,
            Infection {
                gear: gear::Worn::spawn(self.rules.difficulty, roll),
                ..Default::default()
            },
        );
    }

    pub(super) fn creature_strike(&mut self, w: &World, id: u64, source: Mob) {
        let mut base = if source.cube_size().is_some() {
            source.cube_damage()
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
                    | Creature::Dolphin
                    | Creature::PolarBear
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
            base = brain.hit_strength(attacker);
            dose = brain.melee_dose(attacker.weapon(), self.rules.difficulty);
        }
        let Some(e) = self
            .entities
            .iter_mut()
            .find(|e| e.id == id && e.health > 0)
        else {
            return;
        };
        let undead = matches!(
            source.kind,
            Creature::Zombie | Creature::Frostbite | Creature::Husk | Creature::Drowned
        );
        let bite = undead && e.villager().is_some();
        // A second attacker may already have converted this target.
        if undead && e.zombie_villager().is_some() {
            return;
        }
        let damage = self.recovery.attack(&self.alchemy, source.id, base);
        if self.families.launch_cube(
            e,
            std::array::from_fn(|i| e.at[i] - source.at[i]),
            f32::from(damage),
            0.5,
        ) {
            return;
        }
        let damage = self
            .alchemy
            .damage(e, e.physical_damage(self.recovery.protect(id, damage)));
        if Brain::axolotl_impact(&mut self.brains, w, e, self.time, damage) {
            self.alchemy.grant_regeneration(e.id, 200);
        }
        e.health = e.health.saturating_sub(damage);
        if damage > 0 && e.health > 0 && source.kind == Creature::Goat {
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
        if damage > 0
            && e.health > 0
            && matches!(
                e.body,
                Body::Creature(Creature::PolarBear) | Body::Young(Creature::PolarBear)
            )
            && let Some(me) = Mob::snapshot(e, &self.environment, false, self.time)
        {
            self.warn_bears(me, brain::Focus::Creature(source.id), source.at);
            return;
        }
        if damage > 0
            && e.health > 0
            && source.kind == Creature::IronGolem
            && let Some(brain) = self.brains.get_mut(&id)
        {
            brain.receive_swing(e);
        }
        if damage > 0
            && e.health > 0
            && matches!(e.body, Body::Creature(Creature::IronGolem))
            && let Some(me) = Mob::snapshot(e, &self.environment, false, self.time)
        {
            self.provoke_guardian(me, brain::Focus::Creature(source.id));
            return;
        }
        if damage > 0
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
            self.startle_shell(id, brain::Focus::Creature(source.id));
            return;
        }
        if source.kind == Creature::Axolotl
            && damage > 0
            && e.health == 0
            && let Body::Creature(kind) | Body::Young(kind) = e.body
            && pond::passive_prey(kind, matches!(e.body, Body::Young(_)))
        {
            self.families
                .hunt_pause
                .insert(source.id, self.time.saturating_add(2400));
        }
        if damage > 0
            && e.health > 0
            && source.tusked()
            && let Some(brain) = self.brains.get_mut(&id)
        {
            brain.receive_tusk(e, source, self.time);
        }
        if damage > 0
            && e.health > 0
            && let Body::Creature(kind) | Body::Young(kind) = e.body
        {
            if let Some(dose) = dose {
                self.alchemy.apply_coating(id, kind, dose);
            }
            if source.kind == Creature::WitherSkeleton
                && !matches!(kind, Creature::Wither | Creature::WitherSkeleton)
            {
                self.flowers.struck_mobs.dose(id, self.time);
            }
        }
        if damage > 0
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
        if damage > 0
            && e.health > 0
            && matches!(e.body, Body::Creature(Creature::Dolphin))
            && let Some(struck) = Mob::snapshot(e, &self.environment, false, self.time)
        {
            self.warn_pod(struck, brain::Focus::Creature(source.id));
            return;
        }
        if damage > 0 && e.health > 0 && e.bee() {
            let point = e.at;
            self.alarmed_by_mob(point, source.id);
            return;
        }
        if damage > 0 && e.health > 0 && e.glow_squid() {
            e.squirt();
            self.alarm(id, source.owner.unwrap_or(0), source.at);
            return;
        }
        if e.health == 0 && source.kind == Creature::Wolf && source.owner.is_some() {
            if e.zombie_villager().is_some()
                || e.glow_squid()
                || matches!(
                    e.body,
                    Body::Creature(Creature::Shulker | Creature::Wither | Creature::WitherSkeleton)
                )
            {
                self.recovery.reward(&mut self.encounter, e, self.time);
            }
            if let Some((at, stack)) =
                crate::life::loot::player_drop(e, self.time, 0, &self.burning)
            {
                self.drop_stack(at, stack);
            }
            return;
        }
        if damage > 0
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
        e.fleece = look.code();
        e.body = if matches!(e.body, Body::Young(_)) {
            Body::Young(Creature::Zombie)
        } else {
            Body::Creature(Creature::Zombie)
        };
        e.health = 20;
        self.families.forget(id);
        self.environment.love.remove(&id);
        self.creature_recovery.remove(&id);
        self.alchemy.infect(id);
        self.brains.remove(&id);
        self.recovery.dizzy.remove(&id);
        self.recovery.patients.insert(id, Infection::default());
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
        let Some(hand) =
            a.pack.items.belt[aim.slot].filter(|s| s.id == 322 && e.zombie_villager().is_some())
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
        consume(&mut a.pack.items.belt[aim.slot]);
        a.journal.use_item(322);
        true
    }

    pub(super) fn tend_patients(&mut self, w: &World, mobs: &[(usize, Mob)]) {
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
            let Some(cure) = self
                .recovery
                .patients
                .get_mut(&id)
                .and_then(|p| p.cure.as_mut())
            else {
                continue;
            };
            let draw = mix(w.seed() ^ id.rotate_left(37) ^ self.time);
            cure.left = cure.left.saturating_sub(progress(w, cell(e.at), draw));
            if cure.left != 0 {
                continue;
            }
            self.recovery
                .grateful
                .entry(id)
                .or_default()
                .insert(cure.owner);
            self.recovery.dizzy.insert(id, self.time + 200);
            e.health = 20;
            e.age = 0;
            e.body = if m.young {
                Body::Young(Creature::Villager)
            } else {
                Body::Creature(Creature::Villager)
            };
            if look.profession.offer().is_some() && self.careers.entry(id).or_default().exhausted()
            {
                e.fleece |= villagers::EXHAUSTED;
            }
            self.brains.remove(&id);
            self.creature_recovery.remove(&id);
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
