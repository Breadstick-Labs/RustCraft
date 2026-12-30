use super::*;
use crate::life::loot::gear::drops;

#[test]
fn undead_consume_the_held_totem_once_without_regenerating_or_dropping_it() {
    for (kind, patient) in [
        (Creature::Zombie, false),
        (Creature::Skeleton, false),
        (Creature::Zombie, true),
    ] {
        let mut life = Life::default();
        let mut w = World::new(92);
        let at = [1.5, 116., 1.5];
        let gear = if patient {
            life.infected_arrival(&w, infected(at, 18), 18);
            &mut life.recovery.patients.get_mut(&life.next_id).unwrap().gear
        } else {
            life.entity(at, Body::Creature(kind), 20);
            life.recovery.scavengers.entry(life.next_id).or_default()
        };
        *gear = Worn::default();
        assert_eq!(gear.take(Stack::one(rescue::TOTEM)), Some(None));
        life.entities[0].kit = MobKit::default().with_weapon(Weapon::Bare);
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        let mut e = life.entities.remove(0);
        if kind == Creature::Zombie {
            assert_eq!(
                life.alchemy.physical_hit(&e, 1, &mut life.recovery),
                (0, true)
            );
        }
        e.health = 2;
        rescue::hands!(life).injure(&mut e, 1, &mut life.alchemy);
        assert_eq!(life.recovery.acquired_stacks().count(), 1);
        rescue::hands!(life).injure(&mut e, 1, &mut life.alchemy);
        assert_eq!(e.health, 1);
        assert_eq!(life.recovery.acquired_stacks().count(), 0);
        assert!(life.alchemy.fireproof(e.id));
        assert!(
            life.alchemy
                .active(e.id, crate::alchemy::Effect::Regeneration)
                .is_none()
        );
        assert!(!life.alchemy.potion_wounded(&e, 1));
        if kind == Creature::Zombie {
            // A 0.94 wound is fully intercepted. After reload, eight
            // bypass points should spill exactly that much onto the last HP.
            assert_eq!(
                life.alchemy.physical_hit(&e, 1, &mut life.recovery),
                (0, false)
            );
            life.entities.push(e);
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            e = life.entities.remove(0);
        }
        assert_eq!(life.alchemy.damage(&e, 8), 0);
        assert_eq!(life.alchemy.potion_wounded(&e, 1), kind == Creature::Zombie);
        assert_eq!(life.alchemy.damage(&e, 1), 1);
        rescue::hands!(life).injure(&mut e, 1, &mut life.alchemy);
        assert_eq!(e.health, 0);
        life.finish_creature(&mut w, e, 0);
        assert!(
            !life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(s) if s.id == rescue::TOTEM))
        );
    }
}

#[test]
fn patient_weapon_rolls_separate_iron_spear_sword_and_shovel_and_survive_arrival() {
    let w = World::new(95);
    for (difficulty, gate) in [(Difficulty::Normal, 1), (Difficulty::Hard, 5)] {
        for (residue, expected) in [267, 256, 256, 536, 256, 256].into_iter().enumerate() {
            for (draw, id) in [(gate - 1, expected), (gate, 0)] {
                let seed = (0..100000)
                    .find(|n| {
                        mix(n ^ 0x1849) % 100 == draw && mix(n ^ 0x097a) % 6 == residue as u64
                    })
                    .unwrap();
                let mut l = Life::default();
                l.rules.difficulty = difficulty;
                l.infected_arrival(&w, infected([1.5, 116., 1.5], seed), seed);
                let l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                let e = &l.entities[0];
                assert!(e.zombie_villager().is_some());
                assert_eq!(l.recovery.patients[&e.id].gear.ids()[0], id);
                let kit = l.recovery.patient_kit(e.id, e.kit);
                assert_eq!(
                    kit.weapon(Creature::Zombie),
                    match id {
                        267 => Weapon::IronSword,
                        256 => Weapon::IronShovel,
                        536 => Weapon::IronSpear,
                        _ => Weapon::Bare,
                    }
                );
                assert!(
                    crate::life::loot::credited_drops(e, 0, 3, &l.burning)[2..]
                        .iter()
                        .all(Option::is_none)
                );
            }
        }
    }
}

#[test]
fn patient_acquired_spears_preserve_wear_and_return_exactly_once() {
    for (id, weapon) in (533..=539).zip([
        Weapon::WoodenSpear,
        Weapon::StoneSpear,
        Weapon::CopperSpear,
        Weapon::IronSpear,
        Weapon::GoldenSpear,
        Weapon::DiamondSpear,
        Weapon::NetheriteSpear,
    ]) {
        let mut l = Life::default();
        l.entity([1.5, 116., 1.5], Body::Creature(Creature::Zombie), 20);
        let mut e = l.entities.pop().unwrap();
        e.form = Form::Infected(crate::life::villagers::Outfit::from_code(2, false));
        let p = l.recovery.patients.entry(e.id).or_default();
        let item = Stack {
            meta: 4,
            ..Stack::one(id)
        };
        assert_eq!(p.gear.take(Stack::one(4)), Some(None));
        assert_eq!(p.gear.take(item), Some(Some(Stack::one(4))));
        assert_eq!(
            l.recovery.patient_kit(e.id, e.kit).weapon(Creature::Zombie),
            weapon
        );
        l.release_gear(&e, None);
        l.release_gear(&e, Some(3));
        assert_eq!(l.entities.len(), 1);
        assert!(matches!(l.entities[0].body, Body::Drop(s) if s == item));
    }
}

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
        e.form = Form::Infected(crate::life::villagers::Outfit::from_code(2, false));
        l.recovery.patients.insert(
            e.id,
            Infection {
                gear: worn.clone(),
                ..Default::default()
            },
        );
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert!(l.recovery.attack(&l.alchemy, e.id, 3) >= 9);
        assert!(l.alchemy.physical_hit(&e, 8, &mut l.recovery).0 < 8);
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
    for (roof, exposed) in [
        (Block::Stone, false),
        (Block::Lectern, false),
        (Block::PistonHeadWest, true),
        (Block::PistonHeadUp, false),
        (Block::Ice, true),
    ] {
        w.set(0, 119, 0, roof);
        for n in 0..100 {
            assert_eq!(mob.sun_check(&mut w, n, 1_000_000), exposed, "{roof:?}");
        }
    }
    assert_eq!(l.recovery.patients[&8].gear.items[1], Some(armor));
    w.set(0, 119, 0, Block::Air);
    let amount = (0..1000)
        .take_while(|&n| {
            mob.sun_check(&mut w, n, 1_000_000) && l.recovery.shaded(mob.id, n % 2 == 0)
        })
        .count();
    assert_eq!(amount, 329);
    assert_eq!(l.recovery.patients[&8].gear.ids(), [267, 0, 0, 0, 0]);
}

#[test]
fn only_credited_deaths_can_release_worn_generated_patient_items() {
    for credited in [false, true] {
        let mut life = Life::default();
        life.entity([0.; 3], Body::Creature(Creature::Zombie), 1);
        let mut e = life.entities.pop().unwrap();
        e.form = Form::Infected(crate::life::villagers::Outfit::from_code(1, false));
        e.kit = e.kit.with_weapon(Weapon::IronSword);
        let p = life.recovery.patients.entry(e.id).or_default();
        p.gear.items[0] = Some(Stack::one(267));
        life.time = (0..)
            .find(|&t| drops(mix(e.id.rotate_left(37) ^ t), 0))
            .unwrap();
        if credited {
            life.recovery.reward(&mut life.encounter, &e, life.time);
            life.player_loot(&e, 0);
            assert!(
                !life
                    .entities
                    .iter()
                    .any(|v| matches!(v.body,Body::Drop(s) if s.id==267))
            );
        }
        life.release_gear(&e, Some(0));
        life.release_gear(&e, Some(0));
        assert_eq!(
            life.entities
                .iter()
                .filter(
                    |v| matches!(v.body,Body::Drop(s) if s.id==267 && s.valid() && s.damage()>0)
                )
                .count(),
            usize::from(credited)
        );
    }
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
            e.form = Form::Infected(crate::life::villagers::Outfit::from_code(1, false));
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
        e.form = Form::Infected(crate::life::villagers::Outfit::from_code(2, false));
        let mut m = infected(feet, 1);
        m.id = id;
        mobs.push((mobs.len(), m));
    }
    l.drop_stack(feet, Stack::one(276));
    l.entities[2].age = 9;
    l.rules.difficulty = Difficulty::Hard;
    l.scavenge(&mut w, &mobs, &mut BTreeSet::new());
    assert!(l.recovery.patients.is_empty());
    l.entities[2].age = 10;
    l.rules.difficulty = Difficulty::Easy;
    l.scavenge(&mut w, &mobs, &mut BTreeSet::new());
    assert!(l.recovery.patients.is_empty());
    l.rules.difficulty = Difficulty::Hard;
    l.scavenge(&mut w, &mobs, &mut BTreeSet::new());
    assert_eq!(l.entities[2].health, 0);
    let view = l.village_view(feet, 0, &l.resident_views());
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
    for (owned, player) in [(false, false), (true, false), (false, true)] {
        let w = World::new(18);
        let mut l = Life::default();
        l.entity([0.; 3], Body::Young(Creature::Zombie), 1);
        let e = &mut l.entities[0];
        e.form = Form::Infected(crate::life::villagers::Outfit::from_code(3, false));
        let id = e.id;
        l.recovery.admit(id);
        l.time = (0..)
            .find(|t| {
                crate::life::loot::zombie_rare(e, *t, 0, &l.burning)
                    .is_some_and(|(_, s)| s == Stack::one(265))
            })
            .unwrap();
        if player {
            for _ in 0..2 {
                l.recovery.reward(&mut l.encounter, e, l.time);
            }
            let victim = e.clone();
            l.player_loot(&victim, 0);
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
        // A credited kill has already appended its rare item.
        let e = l.entities.remove(0);
        assert_eq!(e.id, id);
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
    for _ in 0..100 {
        l.time += 1;
        l.prepare_mobs(&mut w, &[Observer::at(viewer)], false);
    }
    assert!(!l.burning.contains_key(&id));
    assert!(l.recovery.patients[&id].gear.items[1].unwrap().damage() > 0);
    l.recovery.patients.get_mut(&id).unwrap().gear.items[1] = None;
    for _ in 0..120 {
        l.tick(&mut w, &[viewer]);
        if l.burning.contains_key(&id) {
            break;
        }
    }
    assert!(
        l.visible(viewer)
            .iter()
            .any(|e| e.id == id && e.zombie_villager().is_some() && e.on_fire())
    );
}

#[test]
fn recovered_weapon_belongs_only_to_the_infected_villager_after_load() {
    let mut life = Life::default();
    let w = World::new(92);
    let at = [1.5, 116., 1.5];
    life.infected_arrival(&w, infected(at, 18), 18);
    let id = life.next_id;
    let gear = &mut life.recovery.patients.get_mut(&id).unwrap().gear;
    *gear = Worn::default();
    assert_eq!(gear.take(Stack::one(276)), Some(None));
    let valid = |life: &Life| {
        let cold: Life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
        let dim = crate::travel::Dimension::of(&w);
        Life::check_custody([(dim, &cold)].into_iter(), std::iter::empty()).is_ok()
    };
    assert!(valid(&life));
    life.entity(at, Body::Creature(Creature::Fox), 10);
    let patient = life.recovery.patients.remove(&id).unwrap();
    life.recovery.patients.insert(life.next_id, patient);
    assert!(!valid(&life));
    life.entities.pop();
    assert!(!valid(&life));
}

#[test]
fn a_patients_shell_protects_alongside_plate_and_returns_once() {
    let mut life = Life::default();
    let w = World::new(92);
    let at = [1.5, 116., 1.5];
    life.infected_arrival(&w, infected(at, 18), 18);
    let id = life.next_id;
    let gear = &mut life.recovery.patients.get_mut(&id).unwrap().gear;
    *gear = Worn::default();
    let shell = Stack::one(crate::alchemy::SHELL);
    let chest = Stack::one(311);
    assert_eq!(gear.take(shell), Some(None));
    assert_eq!(gear.take(chest), Some(None));
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert!(life.valid_patients());
    assert_eq!(life.recovery.defense(&life.entities[0]), (12, 2, 0, 0));
    let visible = life.visible(at);
    let village = life.village_view(at, 1, &visible);
    assert!(village.valid() && village.equipment_matches(&visible));
    assert_eq!(
        village.patient(id).unwrap().gear,
        [0, shell.id, chest.id, 0, 0]
    );
    let patient = life.entities.pop().unwrap();
    life.release_gear(&patient, None);
    life.release_gear(&patient, None);
    assert_eq!(life.physical_stacks().collect::<Vec<_>>(), [shell, chest]);
}

#[test]
fn patient_custody_rejects_misplaced_gear_and_hidden_hand_cargo() {
    let mut life = Life::default();
    let w = World::new(92);
    let at = [1.5, 116., 1.5];
    life.infected_arrival(&w, infected(at, 18), 18);
    let id = life.next_id;
    let mut valid = |worn: Worn| {
        life.recovery.patients.get_mut(&id).unwrap().gear = worn;
        let cold: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        let dim = crate::travel::Dimension::of(&w);
        Life::check_custody([(dim, &cold)].into_iter(), std::iter::empty()).is_ok()
    };
    let mut worn = Worn::default();
    worn.items[0] = Some(Stack::one(536));
    assert!(valid(worn.clone()));
    let book = Stack {
        meta: 4,
        ..Stack::one(386)
    };
    assert!(book.has_payload());
    worn.items[0] = Some(book);
    assert!(!valid(worn.clone()));
    worn.taken = 1;
    assert!(!valid(worn.clone()));
    worn.items[0] = Some(Stack::one(310));
    assert!(!valid(worn.clone()));
    worn.items[0] = Some(Stack::one(276));
    assert!(valid(worn.clone()));
    worn.taken |= 1 << 5;
    assert!(!valid(worn));
}

#[test]
fn a_broken_patient_helmet_retires_its_claim_and_allows_old_saves() {
    let mut life = Life::default();
    let w = World::new(92);
    let at = [1.5, 116., 1.5];
    life.infected_arrival(&w, infected(at, 18), 18);
    let id = life.next_id;
    let gear = &mut life.recovery.patients.get_mut(&id).unwrap().gear;
    *gear = Worn::default();
    let mut helmet = Stack::one(306);
    helmet.set_damage(helmet.durability().unwrap().total - 1);
    assert_eq!(gear.take(helmet), Some(None));
    assert!(life.recovery.shaded(id, true));
    assert!(!life.recovery.shaded(id, false));
    assert_eq!(life.recovery.patients[&id].gear.taken, 0);
    assert!(life.valid_patients());
    life.recovery.patients.get_mut(&id).unwrap().gear.taken = 2;
    let cold: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert!(cold.valid_patients());
    assert_eq!(cold.physical_stacks().count(), 0);
}

#[test]
fn copper_plate_patient_spawns_and_scavenged_sets_keep_distinct_rewards() {
    let gear = (0..4096)
        .map(|seed| Worn::spawn(Difficulty::Hard, seed))
        .find(|gear| {
            gear.ids() == [0, 725, 726, 727, 728]
                && gear.items[1].is_some_and(|piece| piece.spells().0 != 0)
        })
        .unwrap();
    for difficulty in [Difficulty::Peaceful, Difficulty::Easy] {
        assert!((0..1024).all(|seed| Worn::spawn(difficulty, seed).items[1].is_none()));
    }
    for acquired in [false, true] {
        for credited in [false, true] {
            let mut l = Life::default();
            l.entity([1.5, 116., 1.5], Body::Creature(Creature::Zombie), 20);
            let e = &mut l.entities[0];
            e.form = Form::Infected(crate::life::villagers::Outfit::from_code(2, false));
            let p = l.recovery.patients.entry(e.id).or_default();
            if acquired {
                for piece in gear.items.into_iter().flatten() {
                    let worn = Stack {
                        meta: piece.meta | 11,
                        ..piece
                    };
                    assert_eq!(p.gear.take(worn), Some(None));
                    assert_eq!(p.gear.take(worn), None);
                }
                assert_eq!(p.gear.take(Stack::one(298)), None);
            } else {
                p.gear = gear.clone();
            }
            let saved = serde_json::to_vec(&l).unwrap();
            let mut l: Life = serde_json::from_slice(&saved).unwrap();
            let e = l.entities.pop().unwrap();
            let kit = l.recovery.patient_kit(e.id, e.kit);
            assert!((0..4).all(|i| kit.armor(i) == ArmorMaterial::Copper));
            l.time = (0..)
                .find(|t| drops(mix(e.id.rotate_left(37) ^ t ^ 1), 0))
                .unwrap();
            let xp = l.recovery.base_reward(&e, l.time);
            if acquired {
                assert_eq!(xp, 5);
            } else {
                assert!((9..=17).contains(&xp));
            }
            if credited {
                l.recovery.reward(&mut l.encounter, &e, l.time);
                l.player_loot(&e, 0);
            }
            assert!(
                l.entities
                    .iter()
                    .all(|e| !matches!(e.body, Body::Drop(s) if (725..=728).contains(&s.id)))
            );
            l.release_gear(&e, Some(0));
            l.release_gear(&e, Some(0));
            for (i, piece) in gear.items.into_iter().enumerate().skip(1) {
                let piece = piece.unwrap();
                let expected =
                    acquired || credited && drops(mix(e.id.rotate_left(37) ^ l.time ^ i as u64), 0);
                let mut found = l.entities.iter().filter_map(|item| match item.body {
                    Body::Drop(s) if s.id == piece.id => Some(s),
                    _ => None,
                });
                if expected {
                    let item = found.next().unwrap();
                    assert_eq!(item.spells(), piece.spells());
                    assert!(item.valid() && item.damage() > 0);
                    if acquired {
                        assert_eq!(item.damage(), 11);
                    }
                }
                assert_eq!(found.next(), None);
            }
        }
    }
}

#[test]
fn copper_plate_replaces_a_weaker_helmet_and_keeps_an_equal_wear_tie() {
    let mut gear = Worn::default();
    let helmet = |id| Stack {
        meta: 11,
        ..Stack::one(id)
    };
    assert_eq!(gear.take(helmet(298)), Some(None));
    assert_eq!(gear.take(helmet(725)), Some(Some(helmet(298))));
    assert_eq!(gear.take(helmet(306)), None);
    assert_eq!(gear.items[1], Some(helmet(725)));
    assert_eq!(gear.take(Stack::one(306)), Some(Some(helmet(725))));
}

#[test]
fn copper_plate_material_boundaries_match_for_patients_and_natural_kits() {
    use ArmorMaterial::{Chain, Copper, Diamond, Gold, Iron, Leather};
    let mut expected = Vec::new();
    for (material, count) in [
        (Leather, 2360),
        (Gold, 3329),
        (Copper, 3224),
        (Chain, 973),
        (Iron, 110),
        (Diamond, 4),
    ] {
        expected.extend(std::iter::repeat_n(material, count));
    }
    // Reach every material roll through both real spawn paths. The armor
    // chance and the draw salts remain independent of the material weights.
    let mut natural = [false; 10000];
    let mut patient = [false; 10000];
    for seed in 0..2_000_000 {
        let r = (mix(seed ^ 0xc161) % 10000) as usize;
        if !natural[r] && mix(seed ^ 0xd345) % 10000 < 1500 {
            let (kit, _) =
                loadout::outfit(Creature::Skeleton, seed, Difficulty::Hard, 3_600_000).unwrap();
            assert_eq!(kit.armor(0), expected[r], "natural draw {r}");
            natural[r] = true;
        }
        let r = (mix(seed ^ 0xc091) % 10000) as usize;
        if !patient[r] && mix(seed ^ 0x6a02) % 100 < 15 {
            let worn = Worn::spawn(Difficulty::Hard, seed);
            assert_eq!(material(worn.ids()[1]), expected[r], "patient draw {r}");
            patient[r] = true;
        }
    }
    assert!(natural.into_iter().all(|seen| seen));
    assert!(patient.into_iter().all(|seen| seen));
}

#[test]
fn an_infected_resident_uses_one_layer_of_iron_and_restores_old_gear_debt_once() {
    for old in [0, 24] {
        let mut l = Life::default();
        l.entity([0.; 3], Body::Creature(Creature::Zombie), 20);
        let e = &mut l.entities[0];
        e.form = Form::Infected(crate::life::villagers::Outfit::from_code(2, false));
        let id = e.id;
        let p = l.recovery.patients.entry(id).or_default();
        for item in 306..=309 {
            assert_eq!(p.gear.take(Stack::one(item)), Some(None));
        }
        p.gear.remainder = old;
        // A fully resisted contact cannot consume historic debt.
        let mut immune = l.clone();
        immune.alchemy.absorb(
            id,
            crate::alchemy::Dose {
                effect: crate::alchemy::Effect::Resistance,
                amplifier: 4,
                ticks: 100,
                splash: false,
            },
            true,
        );
        assert_eq!(
            immune
                .alchemy
                .physical_hit(&immune.entities[0], 5, &mut immune.recovery),
            (0, false)
        );
        assert_eq!(immune.recovery.patients[&id].gear.remainder, old);
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        let mut total = 0;
        for n in 1..=10 {
            let e = &l.entities[0];
            // The projection carries iron, while the authority stores
            // the items in the patient record. A hit costs 2.1 HP.
            let mut projected = e.clone();
            projected.kit = l.recovery.patient_kit(id, e.kit);
            let (damage, landed) = l.alchemy.physical_hit(&projected, 5, &mut l.recovery);
            assert!(landed);
            total += damage;
            assert_eq!(total, (105 * n + u16::from(old) * 2) / 50);
            assert_eq!(l.recovery.patients[&id].gear.remainder, 0);
            if n == 2 {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
        }
    }
}
