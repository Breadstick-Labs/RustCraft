//! Authoritative flower interactions. Only ordinary health, age and inventory
//! changes travel in entity and player snapshots.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Growth {
    pub(super) locked: bool,
    ready: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Wither(BTreeMap<u64, u64>);

impl Wither {
    pub(super) fn empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn active(&self, id: u64, time: u64) -> bool {
        self.remaining(id, time) > 0
    }

    pub(super) fn remaining(&self, id: u64, time: u64) -> u16 {
        self.0.get(&id).map_or(0, |end| {
            end.saturating_sub(time).min(u64::from(u16::MAX)) as u16
        })
    }

    pub(super) fn clear(&mut self, id: u64) {
        self.0.remove(&id);
    }

    pub(super) fn pause(&mut self, id: u64, time: u64) -> u16 {
        self.0
            .remove(&id)
            .unwrap_or_default()
            .saturating_sub(time)
            .min(800) as u16
    }

    pub(super) fn suspend(&mut self, id: u64, time: u64) -> Option<u8> {
        let remaining = self.0.remove(&id)?.saturating_sub(time);
        (remaining > 0).then_some(remaining.min(40) as u8)
    }

    pub(super) fn expose(&mut self, id: u64, time: u64, duration: u64) {
        let until = self.0.entry(id).or_default();
        *until = (*until).max(time.saturating_add(duration));
    }

    // Wither I pulses on its own clock, independent of rose contact or world phase.
    // The first pulse one tick after a successful strike usually meets hurt recovery.
    pub(super) fn dose(&mut self, id: u64, time: u64) {
        self.expose(id, time, 200);
    }

    pub(super) fn skull(&mut self, id: u64, time: u64, difficulty: Difficulty) {
        match difficulty {
            Difficulty::Normal => self.expose(id, time, 200),
            Difficulty::Hard => self.expose(id, time, 800),
            _ => {}
        }
    }

    fn pulse(&mut self, id: u64, time: u64, enabled: bool, period: u64) -> bool {
        let Some(&end) = self.0.get(&id) else {
            return false;
        };
        if !enabled || time >= end {
            self.clear(id);
            return false;
        }
        (end - time) % period == period - 1
    }

    pub(super) fn tick(&mut self, id: u64, time: u64, touching: bool, enabled: bool) -> bool {
        if !enabled {
            self.0.remove(&id);
            return false;
        }
        if touching {
            self.expose(id, time, 20);
        }
        time.is_multiple_of(10) && self.0.get(&id).is_some_and(|&until| until >= time)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Flowers {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) growth: BTreeMap<u64, Growth>,
    #[serde(skip_serializing_if = "Wither::empty")]
    pub(super) mobs: Wither,
    #[serde(skip_serializing_if = "Wither::empty")]
    pub(super) players: Wither,
    #[serde(skip_serializing_if = "Wither::empty")]
    pub(super) struck_mobs: Wither,
    #[serde(skip_serializing_if = "Wither::empty")]
    pub(super) struck_players: Wither,
    #[serde(skip_serializing_if = "Wither::empty")]
    pub(super) skull_mobs: Wither,
    #[serde(skip_serializing_if = "Wither::empty")]
    pub(super) skull_players: Wither,
    // Kill credit belongs to a living Wither for 100 ticks, independently
    // of the effect's duration. Player and creature IDs have separate domains.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) rose_mobs: BTreeMap<u64, (u64, u64)>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) rose_players: BTreeMap<u64, (u64, u64)>,
    // A single dose of Wither I, separate from continually renewed contact.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) fed_bees: BTreeMap<u64, u8>,
}

impl Flowers {
    pub(super) fn check_records(&self, ids: crate::life::identity::Issued) -> std::io::Result<()> {
        ids.map(&self.growth)?;
        ids.map(&self.mobs.0)?;
        ids.map(&self.struck_mobs.0)?;
        ids.map(&self.skull_mobs.0)?;
        ids.map(&self.rose_mobs)?;
        for &(source, _) in self.rose_mobs.values().chain(self.rose_players.values()) {
            ids.actor(source)?;
        }
        ids.map(&self.fed_bees)?;
        Ok(())
    }

    pub(super) fn empty(&self) -> bool {
        self.growth.is_empty()
            && self.players.empty()
            && self.skull_mobs.empty()
            && self.skull_players.empty()
            && self.rose_mobs.is_empty()
            && self.rose_players.is_empty()
            && self.struck_mobs.empty()
            && self.struck_players.empty()
            && self.mobs.empty()
            && self.fed_bees.is_empty()
    }

    pub(super) fn clear_player(&mut self, id: u64) {
        self.players.clear(id);
        self.skull_players.clear(id);
        self.struck_players.clear(id);
    }

    /// A Wither I strike and stew share a single pulse schedule. Keep
    /// the longer dose and let both clocks age under stronger skull hits.
    pub(super) fn tick_player_effects(
        &mut self,
        actor: &Explorer,
        time: u64,
        touching: bool,
        enabled: bool,
    ) -> bool {
        let id = actor.owner;
        let mut meal_hit = false;
        if let Some(meal) = actor
            .gear
            .effects
            .iter()
            .find(|d| d.ticks > 0 && d.effect == crate::alchemy::Effect::Wither)
        {
            let stronger = self.skull_players.active(id, time);
            // Absolute expiry excludes the last tick. The meal count includes this one.
            let longer = self
                .struck_players
                .0
                .get(&id)
                .is_some_and(|&end| end.saturating_sub(time) >= u64::from(meal.ticks));
            if !enabled || !longer {
                self.struck_players.clear(id);
                meal_hit = (!enabled || !stronger) && meal.pulse(40);
            }
        }
        self.tick_player(id, time, touching, enabled) || meal_hit
    }

    pub(super) fn tick_player(
        &mut self,
        id: u64,
        time: u64,
        touching: bool,
        enabled: bool,
    ) -> bool {
        let strong = self.skull_players.pulse(id, time, enabled, 20);
        let pulse = strong
            || (!self.skull_players.0.contains_key(&id)
                && self.struck_players.pulse(id, time, enabled, 40));
        self.players.tick(id, time, touching, enabled) || pulse
    }

    pub(super) fn tick_mob(&mut self, id: u64, time: u64, touching: bool, enabled: bool) -> bool {
        // A bee fed a rose takes one hit on the first tick of its 40-tick
        // dose. Walking into a stem refreshes a different, faster exposure.
        // Store ticks remaining so re-entry from a hive cannot replay a hit.
        let mut fed = false;
        if let Some(ticks) = self.fed_bees.get_mut(&id) {
            fed = enabled && *ticks == 40;
            if enabled && *ticks > 1 {
                *ticks -= 1;
            } else {
                self.fed_bees.remove(&id);
            }
        }
        let strong = self.skull_mobs.pulse(id, time, enabled, 20);
        let pulse = strong
            || (!self.skull_mobs.0.contains_key(&id)
                && self.struck_mobs.pulse(id, time, enabled, 40));
        self.mobs.tick(id, time, touching, enabled) || fed || pulse
    }

    pub(super) fn locked(&self, id: u64) -> bool {
        self.growth.get(&id).is_some_and(|g| g.locked)
    }

    pub(super) fn restore_lock(&mut self, id: u64) {
        self.growth.insert(
            id,
            Growth {
                locked: true,
                ready: 0,
            },
        );
    }

    pub(super) fn prune(&mut self, time: u64, living: &BTreeSet<u64>) {
        self.growth
            .retain(|id, g| living.contains(id) && (g.locked || g.ready > time));
        self.mobs
            .0
            .retain(|id, until| living.contains(id) && *until > time);
        self.struck_mobs
            .0
            .retain(|id, until| living.contains(id) && *until > time);
        self.skull_mobs
            .0
            .retain(|id, until| living.contains(id) && *until > time);
        self.skull_players.0.retain(|_, until| *until > time);
        let recent =
            |(source, hit): &(u64, u64)| living.contains(source) && time.wrapping_sub(*hit) <= 100;
        self.rose_players.retain(|_, hit| recent(hit));
        self.rose_mobs
            .retain(|id, hit| living.contains(id) && recent(hit));
        self.struck_players.0.retain(|_, until| *until > time);
        self.fed_bees.retain(|id, _| living.contains(id));
        // Actor contacts are applied after the world tick.
        self.players.0.retain(|_, until| *until >= time);
    }
}

impl Life {
    pub(super) fn golden_dandelion(&mut self, a: &mut Explorer, slot: usize, index: usize) -> bool {
        let Some(item) = a.held(slot) else {
            return false;
        };
        if item.id != 250 || item.meta != 4 || !item.valid() {
            return false;
        }
        let e = &mut self.entities[index];
        let Body::Young(kind) = e.body else {
            return false;
        };
        if kind.monster() || kind == Creature::Villager || e.rolled_up() {
            return false;
        }
        let growth = self.flowers.growth.entry(e.id).or_default();
        if growth.ready <= self.time {
            growth.locked = !growth.locked;
            growth.ready = self.time.saturating_add(40);
            e.age = 0;
            self.affection.insert(e.id, self.time.saturating_add(16));
            if a.mode != crate::progress::Mode::Creative {
                consume(a.held_mut(slot));
            }
            a.journal.use_item(250);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::life::wildlife::Observer;
    use crate::progress::Mode;
    const FEET: Point = [0.5, 114., 0.5];
    const AIM: Aim = Aim {
        feet: [0.5, 114., 3.5],
        direction: [0., -0.4, -0.9165],
        slot: 0,
        hit: None,
        can_place: false,
    };

    #[test]
    fn small_flower_golden_resets_pauses_and_resumes_one_baby_across_save() {
        let mut w = World::new(43);
        let mut l = Life::default();
        let mut a = Explorer::default();
        let young = Body::Young(Creature::Cow);
        l.entity(FEET, young, 10);
        l.entities[0].age = DAY as u32 - 1;
        l.change(&mut w, [0, 113, 0], Block::Dirt);
        let old = serde_json::to_value(&l).unwrap();
        assert!(old.get("flowers").is_none());
        l = serde_json::from_value(old).unwrap();
        a.pack.items.belt[0] = Some(Stack {
            meta: 4,
            count: 2,
            ..Stack::one(250)
        });
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        let id = l.entities[0].id;
        assert!(l.flowers.locked(id));
        assert_eq!(l.entities[0].age, 0);
        assert_eq!(a.pack.items.belt[0].unwrap().count, 1);
        assert_eq!(a.journal.used[&250], 1);
        assert_eq!(l.affection[&id], 16);
        l = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        assert!(!l.affection.contains_key(&id));
        l.time = 39;
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert_eq!(a.journal.used[&250], 1);
        assert!(!l.affection.contains_key(&id));
        assert!(l.flowers.locked(id));
        assert_eq!(a.pack.items.belt[0].unwrap().count, 1);
        l.time = 40;
        l.wildlife_step(&mut w, &[]);
        assert_eq!(l.entities[0].age, 0);
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert!(!l.flowers.locked(id));
        assert_eq!(a.journal.used[&250], 2);
        assert_eq!(l.affection[&id], 56);
        assert!(a.pack.items.belt[0].is_none());
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert!(!l.flowers.locked(id));
        assert_eq!(l.entities[0].age, 0);
        let mut grown = l.clone();
        grown.entities[0].age = Creature::Cow.growth_ticks() - 1;
        grown.wildlife_step(&mut w, &[]);
        assert!(matches!(
            grown.entities[0].body,
            Body::Creature(Creature::Cow)
        ));
        l.time = 80;
        l.wildlife_step(&mut w, &[]);
        assert_eq!(l.entities[0].age, 1);
        assert!(l.flowers.empty());
        a.mode = Mode::Creative;
        a.pack.items.belt[0] = Some(Stack {
            meta: 4,
            ..Stack::one(250)
        });
        assert!(l.golden_dandelion(&mut a, 0, 0));
        assert!(a.pack.items.belt[0].is_some());
        l.entities.clear();
        l.time = 100;
        l.wildlife_step(&mut w, &[]);
        assert!(l.flowers.empty());
        for body in [
            Body::Creature(Creature::Cow),
            Body::Young(Creature::Villager),
            Body::Young(Creature::Slime),
        ] {
            l.entities.clear();
            l.entity(FEET, body, 10);
            assert!(!l.golden_dandelion(&mut a, 0, 0));
        }
    }

    #[test]
    fn pale_heart_blast_releases_clumps_instead_of_a_portable_heart() {
        let mut w = World::new(43);
        let mut l = Life::default();
        let p = [0, 114, 0];
        l.change(&mut w, p, Block::CreakingHeart);
        let blast = l.machines.detonate(&mut w, p, 5, l.time);
        assert_eq!(blast.broken.get(&p), Some(&Block::CreakingHeart));
        l.apply_blast(&mut w, blast);
        assert!(matches!(
            l.entities.as_slice(),
            [Entity {
                actor: Actor {
                    body: Body::Drop(Stack {
                        id: 653,
                        count: 1..=3,
                        meta: 0
                    }),
                    ..
                },
                ..
            }]
        ));
    }

    #[test]
    fn pale_open_blossoms_poison_bees_without_breeding() {
        for difficulty in [Difficulty::Normal, Difficulty::Peaceful] {
            let mut l = Life::default();
            l.rules.difficulty = difficulty;
            l.entity(FEET, Body::Creature(Creature::Bee), 10);
            let id = l.entities[0].id;
            let mut a = Explorer::default();
            a.pack.items.belt[0] = Some(Stack::one(4305));
            assert!(!l.pet_use(&mut a, 0, 0, 4305));
            a.pack.items.belt[0] = Some(Stack::one(4306));
            assert!(l.pet_use(&mut a, 0, 0, 4306));
            assert!(a.pack.items.belt[0].is_none());
            assert!(!l.environment.love.contains_key(&id));
            assert_eq!(
                l.alchemy
                    .active(id, crate::alchemy::Effect::Poison)
                    .map(|dose| dose.ticks),
                (difficulty != Difficulty::Peaceful).then_some(25)
            );
        }
    }

    #[test]
    fn small_flower_wither_mob_contact_and_bee_feeding_do_not_breed() {
        let mut w = World::new(43);
        let mut l = Life::default();
        l.rules.difficulty = Difficulty::Normal;
        l.entity(FEET, Body::Creature(Creature::Cow), 10);
        l.change(&mut w, [0, 113, 0], Block::Dirt);
        l.change(&mut w, [0, 114, 0], Block::WitherRose);
        l.time = 10;
        l.wildlife_step(&mut w, &[Observer::at(AIM.feet)]);
        assert_eq!(l.entities[0].health, 9);
        l.change(&mut w, [0, 114, 0], Block::Air);
        l.entity(FEET, Body::Creature(Creature::Bee), 10);
        let id = l.entities[1].id;
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack {
            meta: 12,
            ..Stack::one(250)
        });
        assert!(l.pet_use(&mut a, 0, 1, 250));
        assert!(a.pack.items.belt[0].is_none());
        assert!(!l.environment.love.contains_key(&id));
        assert_eq!(l.flowers.fed_bees[&id], 40);
        l = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        for t in 11..=50 {
            l.time = t;
            l.wildlife_step(&mut w, &[Observer::at(AIM.feet)]);
            assert_eq!(l.entities[1].health, 9, "tick {t}");
        }
        assert!(l.flowers.fed_bees.is_empty());
    }

    #[test]
    fn small_flower_wither_respects_last_tick_of_resistance() {
        let mut w = World::new(43);
        let mut l = Life::default();
        l.rules.difficulty = Difficulty::Normal;
        let mut a = Explorer::default();
        l.change(&mut w, [0, 113, 0], Block::Dirt);
        l.change(&mut w, [0, 114, 0], Block::WitherRose);
        a.apply(crate::alchemy::Dose {
            effect: crate::alchemy::Effect::Resistance,
            ticks: 1,
            amplifier: 4,
            splash: false,
        });
        l.time = 10;
        l.tick_actor(&mut w, &mut a, FEET, false);
        assert_eq!(a.vitals.health, 20);
        for t in 11..=20 {
            l.time = t;
            l.tick_actor(&mut w, &mut a, FEET, false);
        }
        assert_eq!(a.vitals.health, 19);
    }

    #[test]
    fn small_flower_wither_clears_only_for_the_actor_who_finished_milk() {
        let mut w = World::new(43);
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(335));
        l.act(&mut w, &mut a, AIM, false, Some(Command::Eat));
        l.time = 30;
        let other = a.owner + 1;
        for id in [a.owner, other] {
            l.flowers.players.expose(id, l.time, 20);
            l.flowers.struck_players.dose(id, l.time);
        }
        l.time = 31;
        l.act(&mut w, &mut a, AIM, false, None);
        assert!(l.flowers.players.0.contains_key(&a.owner));
        l.time = 32;
        l.act(&mut w, &mut a, AIM, false, None);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        assert!(!l.flowers.players.0.contains_key(&a.owner));
        assert!(l.flowers.players.0.contains_key(&other));
        assert!(!l.flowers.struck_players.0.contains_key(&a.owner));
        assert!(l.flowers.struck_players.0.contains_key(&other));
    }

    #[test]
    fn small_flower_wither_cannot_follow_a_player_through_death() {
        let mut w = World::new(43);
        let mut l = Life::default();
        l.rules.difficulty = Difficulty::Normal;
        let mut a = Explorer::default();
        a.vitals.health = 1;
        l.flowers.struck_players.dose(a.owner, l.time);
        l.change(&mut w, [0, 113, 0], Block::Dirt);
        l.change(&mut w, [0, 114, 0], Block::WitherRose);
        l.time = 10;
        l.tick_actor(&mut w, &mut a, FEET, false);
        assert_eq!(a.vitals.health, 0);
        assert!(l.flowers.players.empty());
        assert!(l.flowers.struck_players.empty());
    }

    #[test]
    fn old_rose_exposure_is_unmodified_and_strike_doses_refresh_or_cancel() {
        let mut f: Flowers = serde_json::from_str(r#"{"players":{"7":122}}"#).unwrap();
        assert!(f.tick_player(7, 120, false, true));
        assert!(f.struck_players.empty());
        f.struck_players.dose(8, 100);
        assert!(f.tick_player(8, 101, false, true));
        assert!(!f.tick_player(8, 102, false, true));
        f.struck_players.dose(8, 123);
        assert!(f.tick_player(8, 124, false, true));
        assert!(!f.tick_player(8, 141, false, true));
        assert!(!f.tick_player(8, 164, false, false));
        assert!(f.struck_players.empty());
        assert!(!f.tick_player(8, 204, false, true));
    }
}
