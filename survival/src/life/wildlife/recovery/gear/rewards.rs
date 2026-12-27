//! Compute one death's value from the victim's equipment before releasing it.
//! A catalyst uses the same amount, including when no player earned the kill.
use super::*;
use crate::encounter::Encounter;

impl Recovery {
    pub(in crate::life::wildlife) fn base_reward(&self, e: &Entity, time: u64) -> u32 {
        use Creature::*;
        let bonus = |i: usize| 1 + (mix(e.id.rotate_left(41) ^ time ^ i as u64) % 3) as u32;
        if e.zombie_villager().is_some() {
            let mut xp = if matches!(e.body, Body::Young(_)) {
                12
            } else {
                5
            };
            if let Some(patient) = self.patients.get(&e.id) {
                for (i, item) in patient.gear.items.iter().enumerate() {
                    if item.is_some() && patient.gear.taken & (1 << i) == 0 {
                        xp += bonus(i);
                    }
                }
            }
            return xp;
        }
        if let Some(size) = e.cube_size() {
            return u32::from(size);
        }
        let seed = time ^ e.id.rotate_left(11);
        let (kind, mut xp) = match e.body {
            Body::Creature(Chicken) if self.jockey_chickens.contains(&e.id) => return 10,
            Body::Young(k @ (Zombie | Drowned | Husk | Frostbite | Pigman)) => (k, 12),
            Body::Young(Hoglin) => return 3,
            Body::Young(k @ (Zoglin | Piglin)) => (k, 5),
            Body::SaddledPig => return Encounter::creature_xp(Pig, seed),
            Body::ChargedCreeper => return 5,
            Body::Creature(kind) => (kind, Encounter::creature_xp(kind, seed)),
            _ => return 0,
        };
        // Only naturally equipped slots count. A Drowned's guaranteed shell,
        // captain banners, saddles and spell visuals are outside this set.
        if xp > 0
            && kind.monster()
            && !matches!(
                kind,
                CamelHusk | ZombieHorse | ZombieNautilus | Hoglin | Piglin | SulfurCube
            )
        {
            if loot::gear::hand(e).is_some() && !self.acquired_slot(e.id, 0) {
                xp += bonus(0);
            }
            for slot in 0..4 {
                if e.kit.armor(slot) != ArmorMaterial::None && !self.acquired_slot(e.id, slot + 1) {
                    xp += bonus(slot + 1);
                }
            }
        }
        xp
    }

    pub(in crate::life) fn reward(&mut self, encounter: &mut Encounter, e: &Entity, time: u64) {
        if e.zombie_villager().is_some() {
            let patient = self.patients.entry(e.id).or_default();
            if patient.credited {
                return;
            }
            patient.credited = true;
        }
        encounter.creature_reward(e.id, self.base_reward(e, time), e.at, time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Creature::*;

    fn awards(body: Body, kit: MobKit) -> BTreeSet<u32> {
        let mut life = Life::default();
        life.entity([0., 100., 0.], body, 1);
        let e = &mut life.entities[0];
        e.kit = kit;
        (0..1024).map(|t| life.recovery.base_reward(e, t)).collect()
    }

    #[test]
    fn wolf_kill_credits_the_victim_once_even_after_a_player_hit() {
        let mut w = World::new(31);
        for kind in [Skeleton, Bogged, WitherSkeleton, Creeper, Cow, Zombie] {
            for (owned, hit) in [(false, false), (true, false), (false, true), (true, true)] {
                let mut l = Life::default();
                l.entity([0., 100., 0.], Body::Creature(kind), 1);
                let e = &l.entities[0];
                let id = e.id;
                let xp = l.recovery.base_reward(e, l.time);
                assert!(xp > 0);
                if hit {
                    l.recent_hits.struck(e, l.time);
                }
                let wolf = Mob {
                    owner: owned.then_some(42),
                    ..Mob::unowned(Wolf, e.at, false)
                };
                l.creature_strike(&w, id, wolf);
                l.creature_strike(&w, id, wolf);
                let dead = l.entities.remove(0);
                assert_eq!(dead.health, 0);
                l.finish_creature(&mut w, dead, 0);
                assert_eq!(
                    l.encounter.consume_creature_reward(id),
                    (owned || hit).then_some(xp),
                    "{kind:?} owned={owned} hit={hit}"
                );
                assert_eq!(l.encounter.consume_creature_reward(id), None);
            }
        }
    }

    #[test]
    fn experience_uses_species_before_adding_inherited_equipment() {
        for (kind, min, max) in [
            (Skeleton, 6, 8),
            (Pigman, 6, 8),
            (Bogged, 6, 8),
            (WitherSkeleton, 6, 8),
            (Vindicator, 6, 8),
            (Vex, 4, 6),
            (Pillager, 6, 8),
            (Illusioner, 6, 8),
            (PiglinBrute, 21, 23),
            (Ravager, 20, 20),
            (Evoker, 10, 10),
            (Blaze, 10, 10),
            (Breeze, 10, 10),
            (Guardian, 10, 10),
            (ElderGuardian, 10, 10),
            (Witch, 5, 5),
            (Endermite, 3, 3),
            (WanderingTrader, 0, 0),
            (Wither, 50, 50),
            (ZombieHorse, 1, 3),
            (ZombieNautilus, 1, 3),
            (CamelHusk, 1, 3),
            (SulfurCube, 1, 2),
        ] {
            assert_eq!(
                awards(Body::Creature(kind), MobKit::default()),
                (min..=max).collect(),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn experience_distinguishes_infants_from_hostile_young_and_special_bodies() {
        for (body, min, max) in [
            (Body::Young(Hoglin), 3, 3),
            (Body::Young(Zoglin), 5, 5),
            (Body::Young(Piglin), 5, 5),
            (Body::Young(Zombie), 12, 12),
            (Body::Young(Pigman), 13, 15),
            (Body::Young(Frostbite), 12, 12),
            (Body::Young(Cow), 0, 0),
            (Body::Young(Frog), 0, 0),
            (Body::Young(ZombieHorse), 0, 0),
            (Body::Young(SulfurCube), 0, 0),
            (Body::ChargedCreeper, 5, 5),
            (Body::SaddledPig, 1, 3),
        ] {
            assert_eq!(
                awards(body, MobKit::default()),
                (min..=max).collect(),
                "{body:?}"
            );
        }
    }

    #[test]
    fn each_ordinary_gear_slot_counts_once_and_guaranteed_shells_do_not_count() {
        let kit = MobKit::default()
            .with_weapon(Weapon::Trident)
            .with_shell(true);
        let rolls = awards(Body::Creature(Drowned), kit);
        assert_eq!(rolls, (6..=8).collect());
        assert_eq!(
            rolls,
            awards(Body::Creature(Drowned), kit.with_shell(false))
        );
        let armored = (0..4).fold(kit, |kit, i| kit.with_armor(i, ArmorMaterial::Iron));
        assert_eq!(awards(Body::Young(Drowned), armored), (17..=27).collect());
        for kind in [Piglin, Hoglin] {
            assert_eq!(awards(Body::Creature(kind), armored), BTreeSet::from([5]));
        }
        let bare = MobKit::default().with_weapon(Weapon::Bare);
        assert_eq!(awards(Body::Creature(Skeleton), bare), BTreeSet::from([5]));
    }
}
