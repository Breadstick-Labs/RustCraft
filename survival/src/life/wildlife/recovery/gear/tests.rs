use super::*;

#[test]
fn acquired_gear_upgrades_once_and_preserves_wear_and_enchantments_on_return() {
    let mut worn = Worn::default();
    let mut tool = Stack {
        meta: 27,
        ..Stack::one(267)
    };
    tool.enchant(crate::enchant::roll(267, 20, 1).unwrap());
    let helmet = Stack {
        meta: 12,
        ..Stack::one(306)
    };
    assert_eq!(worn.take(Stack::one(4)), Some(None));
    assert_eq!(worn.take(Stack::one(5)), None);
    assert_eq!(worn.take(tool), Some(Some(Stack::one(4))));
    assert_eq!(worn.take(Stack::one(268)), None);
    assert_eq!(worn.take(Stack::one(298)), Some(None));
    assert_eq!(worn.take(helmet), Some(Some(Stack::one(298))));
    assert_eq!(worn.take(Stack { meta: 30, ..helmet }), None);
    assert!(worn.take(helmet).is_none());
    for death in [None, Some(0), Some(3)] {
        let mut l = Life::default();
        l.entity([0., 116., 0.], Body::Creature(Creature::Zombie), 20);
        let mut e = l.entities.pop().unwrap();
        e.fleece = 2;
        l.recovery.patients.insert(
            e.id,
            Infection {
                gear: worn.clone(),
                ..Default::default()
            },
        );
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert!(l.recovery.attack(&l.alchemy, e.id, 3) >= 9);
        assert!(l.recovery.protect(e.id, 8) < 8);
        l.release_gear(&e, death);
        l.release_gear(&e, death);
        assert_eq!(l.entities.len(), 2);
        for (drop, stack) in l.entities.iter().zip([tool, helmet]) {
            assert!(matches!(drop.body,Body::Drop(s) if s==stack));
            assert_eq!(drop.age, 0);
        }
    }
}

#[test]
fn daylight_only_wears_the_helmet_and_a_held_weapon_cannot_act_as_a_hat() {
    let mut w = World::new(95);
    let mut l = Life::default();
    let mut mob = infected([0.5, 116., 0.5], 83);
    mob.id = 8;
    let armor = Stack::one(306);
    let p = l.recovery.patients.entry(mob.id).or_default();
    p.gear.items[1] = Some(armor);
    p.gear.items[0] = Some(Stack::one(267));
    w.set(0, 119, 0, Block::Stone);
    for n in 0..100 {
        assert!(l.recovery.shaded(&mut w, mob, n));
    }
    assert_eq!(l.recovery.patients[&8].gear.items[1], Some(armor));
    w.set(0, 119, 0, Block::Air);
    let amount = (0..1000)
        .take_while(|&n| l.recovery.shaded(&mut w, mob, n))
        .count();
    assert!((150..500).contains(&amount));
    assert_eq!(l.recovery.patients[&8].gear.ids(), [267, 0, 0, 0, 0]);
}

#[test]
fn only_spawned_items_roll_looting_and_experience_and_cures_cannot_mint_them() {
    for (level, expected) in [(0, 85), (1, 95), (2, 105), (3, 115)] {
        assert_eq!((0..1000).filter(|&n| drops(n, level)).count(), expected);
    }
    let mut l = Life::default();
    for (age, base) in [
        (Body::Young(Creature::Zombie), 12),
        (Body::Creature(Creature::Zombie), 5),
    ] {
        for acquired in [false, true] {
            l.entity([0.; 3], age, 20);
            let mut e = l.entities.pop().unwrap();
            e.fleece = 1;
            let p = l.recovery.patients.entry(e.id).or_default();
            p.gear.items[0] = Some(Stack::one(267));
            p.gear.taken = u8::from(acquired);
            l.recovery.reward(&mut l.encounter, &e, l.time);
            let xp = serde_json::to_value(&l.encounter).unwrap()["rewards"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()["xp"]
                .as_u64()
                .unwrap();
            if acquired {
                assert_eq!(xp, base);
            } else {
                assert!((base + 1..=base + 3).contains(&xp));
            }
            l.release_gear(&e, None);
            assert_eq!(l.entities.len(), usize::from(acquired));
            l.entities.clear();
        }
    }
}

#[test]
fn pickup_delay_and_one_winner_are_respected_in_a_group() {
    let mut w = World::new(97);
    let mut l = Life::default();
    let feet = [0.5, 116., 0.5];
    let mut mobs = Vec::new();
    for id in (1u64..)
        .filter(|id| mix(w.seed() ^ id.rotate_left(33) ^ 0x2805) % 100 < 55)
        .take(2)
    {
        l.entity(feet, Body::Creature(Creature::Zombie), 20);
        let e = l.entities.last_mut().unwrap();
        e.id = id;
        e.fleece = 2;
        let mut m = infected(feet, 1);
        m.id = id;
        mobs.push((mobs.len(), m));
    }
    l.drop_stack(feet, Stack::one(276));
    l.entities[2].age = 9;
    l.rules.difficulty = Difficulty::Hard;
    l.scavenge(&mut w, &mobs);
    assert!(l.recovery.patients.is_empty());
    l.entities[2].age = 10;
    l.rules.difficulty = Difficulty::Easy;
    l.scavenge(&mut w, &mobs);
    assert!(l.recovery.patients.is_empty());
    l.rules.difficulty = Difficulty::Hard;
    l.scavenge(&mut w, &mobs);
    assert_eq!(l.entities[2].health, 0);
    let view = l.village_view(feet, 0, &l.entities);
    assert_eq!(view.patients.iter().filter(|p| p.gear[0] == 276).count(), 1);
    assert!(view.valid());
    let mut invalid = view.clone();
    invalid.patients[1].gear[1] = 276;
    assert!(!invalid.valid());
    let mut invalid = view;
    invalid
        .patients
        .resize(Life::VIEW_LIMIT + 1, Default::default());
    assert!(!invalid.valid());
}

#[test]
fn rare_iron_requires_a_player_or_tamed_wolf_and_a_real_death() {
    for (level, expected) in [(0, 25), (1, 35), (2, 45), (3, 55)] {
        assert_eq!((0..3000).filter(|&n| iron(n, level)).count(), expected);
    }
    for (owned, player) in [(false, false), (true, false), (false, true)] {
        let w = World::new(18);
        let mut l = Life::default();
        l.entity([0.; 3], Body::Young(Creature::Zombie), 1);
        let e = &mut l.entities[0];
        e.fleece = 3;
        let id = e.id;
        l.recovery.admit(id);
        l.time = (0..)
            .find(|t| iron(mix(id.rotate_left(17) ^ t ^ 0x59e1), 0))
            .unwrap();
        if player {
            for _ in 0..2 {
                l.recovery.reward(&mut l.encounter, e, l.time);
            }
        } else {
            l.creature_strike(
                &w,
                id,
                Mob {
                    owner: owned.then_some(7),
                    ..Mob::unowned(Creature::Wolf, [0.; 3], false)
                },
            );
            assert_eq!(l.entities[0].health, 0);
        }
        let e = l.entities.pop().unwrap();
        l.release_gear(&e, Some(0));
        l.release_gear(&e, Some(0));
        assert_eq!(l.entities.len(), usize::from(owned || player));
        if owned || player {
            assert!(matches!(l.entities[0].body,Body::Drop(s) if s==Stack::one(265)));
            assert_eq!(
                serde_json::to_value(&l.encounter).unwrap()["rewards"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
        }
    }
}

#[test]
fn infected_villager_helmet_blocks_ignition_until_removed() {
    let mut w = World::new(95);
    let mut l = Life::default();
    l.rules.spawn_monsters = false;
    l.rules.spawn_animals = false;
    l.set_world_time(1000);
    for x in -3..4 {
        for z in -3..4 {
            w.set(x, 115, z, Block::Stone);
        }
    }
    l.infected_arrival(&w, infected([0.5, 116., 0.5], 83), 83);
    let id = l.entities[0].id;
    l.recovery.patients.get_mut(&id).unwrap().gear.items[1] = Some(Stack::one(306));
    let viewer = [3.5, 116., 0.5];
    l.tick(&mut w, &[viewer]);
    assert!(!l.burning.contains_key(&id));
    l.recovery.patients.get_mut(&id).unwrap().gear.items[1] = None;
    l.tick(&mut w, &[viewer]);
    assert!(
        l.visible(viewer)
            .iter()
            .any(|e| e.id == id && e.zombie_villager().is_some() && e.on_fire())
    );
}
