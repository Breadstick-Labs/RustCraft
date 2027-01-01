use super::*;

const P: Point = [0.5, 116., 0.5];

#[test]
fn captured_bow_power_scales_after_shooter_removal_and_reload() {
    use crate::enchant::{Enchantments, FLAME, POWER, PUNCH};
    for (difficulty, expected) in [
        (Difficulty::Normal, 8),
        (Difficulty::Hard, 12),
        (Difficulty::Easy, 5),
    ] {
        let (mut w, mut l, m) = fixture(Skeleton);
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.rules.difficulty = difficulty;
        let mut bow = Stack::one(261);
        let mut spells = Enchantments::default();
        spells.add(POWER, 3);
        spells.add(PUNCH, 2);
        spells.add(FLAME, 1);
        bow.enchant(spells);
        assert!(offer(&mut w, &mut l, m, bow));
        l.resolve_actions(
            &mut w,
            vec![Action::Missile([0.5, 117., 0.5], [2., 0., 0.], true, m.id)],
        );
        let arrow = l.next_id;
        l.entities.retain(|e| e.id != m.id);
        l.recovery.scavengers.remove(&m.id);
        let mut l = reload(&l);
        // Replay the saved flight against an unarmored creature. Difficulty
        // scales only the player's damage, and the shooter no longer exists.
        let mut other = reload(&l);
        for x in 1..=5 {
            w.set(x, 115, 0, Block::Stone);
        }
        other.entity([2., 116., 0.5], Body::Creature(Creature::Villager), 12);
        let id = other.next_id;
        other.tick(&mut w, &[[5., 116., 0.5]]);
        let target = other.entities.iter().find(|e| e.id == id).unwrap();
        assert_eq!(target.health, 4);
        assert!(target.at[0] > 3.);
        assert_eq!(other.burning.get(&id), Some(&(other.time + 100)));
        let mut actor = Explorer {
            owner: 3,
            ..Explorer::default()
        };
        let mut p = rustcraft_voxel::player::Player::new(881);
        p.feet = [2., 116., 0.5];
        l.tick_players(&mut w, [(&actor, &p)]);
        assert_eq!(l.arrow_flights[&arrow].pending, Some((l.time, actor.owner)));
        l.tick_avatar(&mut w, &mut actor, &mut p, false);
        assert_eq!(actor.vitals.health, 20 - expected);
        assert_eq!(actor.vitals.fire_ticks, 100);
        assert_eq!(p.launch_velocity(), Some([24., 2., 0.]));
    }
}

fn fixture(kind: Creature) -> (World, Life, Mob) {
    let mut w = World::new(881);
    w.set(0, 115, 0, Block::Stone);
    let mut l = Life::default();
    l.entity(P, Body::Creature(kind), 20);
    let mut m = Mob::unowned(kind, P, false);
    m.id = l.entities[0].id;
    l.recovery.scavengers.insert(m.id, Worn::default());
    l.wild_since.insert(m.id, 0);
    (w, l, m)
}

fn offer(w: &mut World, l: &mut Life, m: Mob, item: Stack) -> bool {
    l.drop_stack(P, item);
    let pos = l.entities.len() - 1;
    l.entities[pos].age = 9;
    let mut collected = BTreeSet::new();
    l.scavenge(w, &[(0, m)], &mut collected);
    assert!(collected.is_empty());
    assert_ne!(l.entities[pos].health, 0);
    l.entities[pos].age = 10;
    l.scavenge(w, &[(0, m)], &mut collected);
    assert_eq!(
        collected.contains(&l.entities[pos].id),
        l.entities[pos].health == 0
    );
    let taken = l.entities[pos].health == 0;
    if taken {
        l.entities.remove(pos);
    }
    taken
}

fn reload(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}

fn legacy_map(life: &mut Life, world: &World) -> Stack {
    let mut sheet = 0;
    life.atlas.survey(world, &mut sheet, [0, 0]);
    Stack::checked(358, u64::from(sheet), 1).unwrap()
}

#[test]
fn a_walking_scavenger_binds_a_legacy_map_only_after_a_successful_crossing() {
    use crate::travel::Dimension;
    use rustcraft_voxel::portals;

    let (mut w, mut src, mut guest) = fixture(Pigman);
    guest.young = true;
    src.entities[0].body = Body::Young(Pigman);
    src.entities[0].kit = src.entities[0].kit.with_weapon(Weapon::Bare);
    let map = legacy_map(&mut src, &w);
    assert!(offer(&mut w, &mut src, guest, map));
    let mut src = reload(&src);
    portals::build_gate(&mut w, cell(P));
    let mut dest = Life::default();
    let mut other = World::with_generator(w.seed(), w.generator().nether());
    // Both atlases own the same sheet number. An untagged copy would
    // silently switch to the Nether survey the first time it was held.
    assert_eq!(legacy_map(&mut dest, &other), map);
    for linked in [false, true] {
        if linked {
            dest.gates.push(portals::build_gate(&mut other, cell(P)));
        }
        src.guest_steps(&w, &[(0, guest)]);
        let group = src.walking_guests(&w).pop().unwrap();
        group.arrive_loaded(&mut src, &mut dest, &mut other, &[]);
        if !linked {
            assert_eq!(src.recovery.worn_hand(guest.id), Some(map));
            assert!(dest.entities.is_empty());
        }
    }
    assert!(src.entities.is_empty());
    let dest = reload(&dest);
    assert_eq!(
        dest.recovery.worn_hand(dest.next_id),
        Some(Stack::chart(map.meta as u16, Dimension::Overworld))
    );
}

#[test]
fn a_scavenged_container_and_its_contents_cross_the_gate_together() {
    use crate::travel::{Dimension, Travel};
    use rustcraft_voxel::portals;

    let (mut w, mut src, guest) = fixture(Pigman);
    // A Pigman with its usual golden sword will not trade it for a box.
    assert_eq!(src.entities[0].weapon(), Weapon::GoldenSword);
    src.entities[0].kit = src.entities[0].kit.with_weapon(Weapon::Bare);
    let p = cell(P);
    let map = legacy_map(&mut src, &w);
    let mut bundle = Some(Stack::one(780));
    let mut input = Some(map);
    assert!(
        src.bundles
            .click(Dimension::Overworld, &mut bundle, &mut input, false)
    );
    assert!(input.is_none());
    src.register_shulker(&w, p, Block::ShulkerBox);
    let slots = src.environment.chests.get_mut(&p).unwrap();
    slots[0] = bundle;
    slots[1] = Some(Stack::one(264));
    src.detach_shulker(p, Block::Air, p);
    let Body::Drop(item) = src.entities.pop().unwrap().body else {
        panic!()
    };
    assert!(offer(&mut w, &mut src, guest, item));
    let mut src = reload(&src);
    let mut dest = Life::default();
    dest.entity([10.; 3], Body::Creature(Pig), 10);
    let mut other = World::with_generator(w.seed(), w.generator().nether());
    let travel = Travel {
        from: portals::build_gate(&mut w, p),
        dest: Dimension::Nether,
        return_home: false,
    };
    portals::build_gate(&mut other, p);
    let mut owner = Explorer::default();
    owner.journey.dimension = travel.dest;
    let group = src.gate_guests(&mut w, &owner, travel).unwrap();
    group.arrive(&mut src, &mut dest, &mut other, P, &[]);
    let dest = reload(&dest);
    assert!(src.shulkers.packed.is_empty());
    assert_eq!(dest.entities.len(), 2);
    assert_eq!(dest.recovery.worn_hand(dest.next_id), Some(item));
    assert_eq!(dest.shulkers.packed[&item.meta][0], bundle);
    assert_eq!(dest.shulkers.packed[&item.meta][1], Some(Stack::one(264)));
    assert!(
        dest.bundles
            .stacks()
            .eq([Stack::chart(map.meta as u16, Dimension::Overworld)])
    );
    Life::check_custody(
        [(Dimension::Overworld, &src), (travel.dest, &dest)].into_iter(),
        [&owner].into_iter(),
    )
    .unwrap();
}

#[test]
fn scavenging_a_packed_box_preserves_contents_until_void_or_handoff() {
    let (mut w, mut l, m) = fixture(Zombie);
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    l.set_world_time(18_000);
    let p = cell(P);
    l.register_shulker(&w, p, Block::ShulkerBox);
    l.environment.chests.get_mut(&p).unwrap()[1] = Some(Stack::one(264));
    l.detach_shulker(p, Block::Air, p);
    let e = l.entities.last_mut().unwrap();
    e.age = 10;
    let Body::Drop(box_item) = e.body else {
        panic!()
    };
    let dim = crate::travel::Dimension::of(&w);
    let observer = Observer::at([0.5, 116., 5.5]);
    l.wildlife_step(&mut w, &[observer]);
    assert!(l.recovery.has_acquired(m.id));
    assert_eq!(l.entities.len(), 1);
    let check = |l: &Life| {
        Life::check_custody([(dim, l)].into_iter(), std::iter::empty()).unwrap();
        assert_eq!(l.shulkers.packed[&box_item.meta][1], Some(Stack::one(264)));
        assert_eq!(l.physical_stacks().filter(|s| *s == box_item).count(), 1);
    };
    check(&l);
    let mut dead = reload(&l);
    check(&dead);
    let mut peaceful = reload(&l);
    peaceful.rules.difficulty = Difficulty::Peaceful;
    peaceful.tick(&mut w, &[[0.5, 116., 5.5]]);
    assert!(peaceful.entities.is_empty());
    assert!(peaceful.shulkers.packed.is_empty());
    assert!(!peaceful.recovery.has_acquired(m.id));
    Life::check_custody([(dim, &peaceful)].into_iter(), std::iter::empty()).unwrap();
    for pvp in [false, true] {
        let mut pending = reload(&l);
        pending.entities[0].health = 0;
        let feet = [0.5, 116., 5.5];
        if pvp {
            pending.rules.pvp = true;
            assert!(pending.hit_arrows(&mut w, &[(1, feet)]).is_empty());
        } else {
            pending.collect_drops(&mut Explorer::default(), feet);
        }
        check(&pending);
        pending.tick(&mut w, &[feet]);
        check(&pending);
        assert!(!pending.recovery.has_acquired(m.id));
        assert_eq!(
            pending
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(s) if s == box_item))
                .count(),
            1
        );
    }
    dead.entities[0].health = 0;
    dead.wildlife_step(&mut w, &[observer]);
    check(&dead);
    assert!(!dead.recovery.has_acquired(m.id));
    assert!(
        dead.entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s==box_item))
    );
    l.entities[0].health = 0;
    l.entities[0].at[1] = w.min_y() as f32 - 65.;
    l.wildlife_step(&mut w, &[observer]);
    assert!(l.shulkers.packed.is_empty());
    assert!(l.physical_stacks().next().is_none());
    Life::check_custody([(dim, &l)].into_iter(), std::iter::empty()).unwrap();
}

#[test]
fn custody_rejects_orphaned_mismatched_and_malformed_gear() {
    let (mut w, mut l, m) = fixture(Zombie);
    let ok = |l: &Life| {
        Life::check_custody(
            [(crate::travel::Dimension::Overworld, l)].into_iter(),
            std::iter::empty(),
        )
        .is_ok()
    };
    assert!(ok(&l));
    assert!(offer(&mut w, &mut l, m, Stack::one(267)));
    assert!(ok(&l));
    for fault in 0..9 {
        let mut copy = reload(&l);
        let gear = copy.recovery.scavengers.get_mut(&m.id).unwrap();
        match fault {
            0 => copy.entities.clear(),
            1 => copy.entities.push(copy.entities[0].clone()),
            2 => copy.entities[0].body = Body::Creature(Cow),
            3 => copy.entities[0].kit = MobKit::default(),
            4 => gear.taken = 3,
            5 => gear.taken = 129,
            6 => gear.items[0].as_mut().unwrap().count = 65,
            7 => gear.items[0] = Some(Stack::one(310)),
            _ => gear.taken = 0,
        }
        assert!(!ok(&copy), "fault {fault}");
    }
}

#[test]
fn picked_up_cargo_survives_reload_and_returns_on_uncredited_death() {
    let (mut w, mut l, m) = fixture(Zombie);
    let stack = Stack {
        count: 12,
        ..Stack::one(1)
    };
    assert!(offer(&mut w, &mut l, m, stack));
    assert!(!l.wild_since.contains_key(&m.id));
    let mut l = reload(&l);
    assert_eq!(l.physical_stacks().collect::<Vec<_>>(), [stack]);
    let mut dead = l.entities.remove(0);
    dead.health = 0;
    l.finish_creature(&mut w, dead.clone(), 0);
    l.release_gear(&dead, Some(0));
    assert_eq!(
        l.entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s==stack))
            .count(),
        1
    );
    assert!(!l.recovery.has_acquired(m.id));
    assert_eq!(l.encounter.consume_creature_reward(m.id), None);
}

#[test]
fn equipped_slots_do_not_roll_extra_worn_items_or_experience() {
    let (mut w, mut l, m) = fixture(Zombie);
    let sword = Stack {
        meta: 13,
        ..Stack::one(276)
    };
    let helmet = Stack {
        meta: 3,
        ..Stack::one(310)
    };
    for s in [sword, helmet] {
        assert!(offer(&mut w, &mut l, m, s));
    }
    let mut l = reload(&l);
    let mut e = l.entities.remove(0);
    assert_eq!(e.weapon(), Weapon::DiamondSword);
    assert_eq!(e.kit.armor(0), ArmorMaterial::Diamond);
    assert!(l.recovery.wear_acquired_helmet(&mut e, true));
    e.health = 0;
    for t in 0..512 {
        assert_eq!(l.recovery.base_reward(&e, t), 5);
        let drops = loot::rewards(&e, t, 3, &l.burning, None, &l.recovery, &l.jockeys);
        assert_eq!(drops[2..], [None; 5]);
    }
    l.recovery.reward(&mut l.encounter, &e, 0);
    l.player_loot(&e, 3);
    l.finish_creature(&mut w, e, 3);
    let gear: Vec<_> = l
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == 276 || s.id == 310 => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(gear, [sword, Stack { meta: 4, ..helmet }]);
    assert_eq!(l.encounter.consume_creature_reward(m.id), Some(5));
}

#[test]
fn hand_choice_tracks_species_and_returns_displaced_player_gear() {
    for (kind, old, new, take) in [
        (Skeleton, 261, 276, false),
        (Stray, 261, 276, false),
        (WitherSkeleton, 272, 261, false),
        (Drowned, 346, 536, false),
        (Drowned, 531, 276, false),
        (Zombie, 261, 276, true),
        (Zombie, 267, 258, true),
        (Husk, 267, 531, true),
    ] {
        let (mut w, mut l, m) = fixture(kind);
        l.entities[0].kit = l.entities[0].kit.with_weapon(project(old));
        assert_eq!(offer(&mut w, &mut l, m, Stack::one(new)), take, "{kind:?}");
        assert_eq!(
            l.entities[0].weapon(),
            project(if take { new } else { old })
        );
    }
    let (mut w, mut l, m) = fixture(Zombie);
    let worn = Stack {
        meta: 37,
        ..Stack::one(267)
    };
    assert!(offer(&mut w, &mut l, m, worn));
    let mut l = reload(&l);
    assert!(offer(&mut w, &mut l, m, Stack::one(276)));
    assert_eq!(l.entities.len(), 2);
    assert!(matches!(l.entities[1].body,Body::Drop(s) if s==worn));
}

#[test]
fn held_tools_hit_once_and_prevent_an_empty_hand_hunger_attack() {
    for (id, sharpness, bonus) in [
        (1, 0, 0),
        (267, 0, 5),
        (267, 3, 7),
        (663, 0, 7),
        (275, 0, 8),
        (666, 0, 9),
        (761, 3, 6),
        (762, 0, 2),
        (763, 0, 3),
        (764, 0, 8),
        (531, 0, 8),
        (256, 0, 4),
        (270, 0, 1),
    ] {
        let (mut w, mut l, m) = fixture(Husk);
        let brain = Brain::new(m, 0);
        let before = brain.hit_strength(&l.entities[0], &l.recovery);
        assert!(
            brain
                .melee_dose(&l.entities[0], &l.recovery, Difficulty::Normal)
                .is_some()
        );
        let mut s = Stack::one(id);
        if sharpness > 0 {
            let mut spells = crate::enchant::Enchantments::default();
            spells.add(16, sharpness);
            s.enchant(spells);
        }
        assert!(offer(&mut w, &mut l, m, s));
        let l = reload(&l);
        assert_eq!(
            brain.hit_strength(&l.entities[0], &l.recovery),
            before + bonus,
            "{id}"
        );
        assert!(
            brain
                .melee_dose(&l.entities[0], &l.recovery, Difficulty::Normal)
                .is_none()
        );
    }
}

#[test]
fn tools_compare_by_attack_attribute_including_fractional_shovels() {
    // Tiers from offers to an adult with a fresh hand. A damaged item
    // never wins a tie. A hoe and the weakest spear have no attack bonus.
    let tiers: &[&[u16]] = &[
        &[1, 293, 261, 533],
        &[270],
        &[269],
        &[536, 762],
        &[763],
        &[256],
        &[278, 539, 761],
        &[267, 678],
        &[665],
        &[286],
        &[663],
        &[275, 258, 531, 764],
        &[666],
    ];
    for (i, a) in tiers.iter().enumerate() {
        for (j, b) in tiers.iter().enumerate() {
            for &old in *a {
                for &new in *b {
                    let mut next = Stack::one(new);
                    if next.durability().is_some() {
                        next.meta = 7;
                    }
                    assert_eq!(
                        can_replace(Zombie, Stack::one(old), next),
                        j > i,
                        "{old}->{new}"
                    );
                }
            }
        }
    }
}

#[test]
fn spawn_roll_is_stable_and_cannot_be_rerolled_by_world_time() {
    for (difficulty, age, min, max) in [
        (Difficulty::Easy, 3_600_000, 0, 0),
        (Difficulty::Normal, 0, 0, 0),
        (Difficulty::Hard, 3_600_000, 510, 590),
    ] {
        let mut l = Life {
            time: age,
            ..Life::default()
        };
        l.rules.difficulty = difficulty;
        for seed in 1..=1000 {
            l.entity(P, Body::Creature(Zombie), 20);
            l.equip_raider(seed, Zombie);
        }
        let count = |life: &Life| {
            life.recovery
                .scavengers
                .values()
                .filter(|gear| !gear.generated_only)
                .count()
        };
        let n = count(&l);
        assert!((min..=max).contains(&n), "{n}");
        l.set_world_time(0);
        assert_eq!(count(&reload(&l)), n);
    }
}

#[test]
fn enchanted_weapon_never_grants_pickup_and_still_obeys_slot_drop_rules() {
    for kind in [
        Pigman,
        Vex,
        Vindicator,
        WitherSkeleton,
        Skeleton,
        Stray,
        Bogged,
        Parched,
    ] {
        let mut l = Life::default();
        l.rules.difficulty = Difficulty::Hard;
        l.time = 3_600_000;
        let mut enchanted = 0;
        let mut sample = None;
        for seed in 1..=2048 {
            l.entity(P, Body::Creature(kind), kind.max_hp());
            l.equip_raider(seed, kind);
            let id = l.next_id;
            if let Some(s) = l.recovery.worn_hand(id) {
                assert!(s.spells().0 != 0 && s.valid());
                assert!(!l.recovery.acquired_slot(id, 0));
                enchanted += 1;
                if l.recovery.scavengers[&id].generated_only {
                    sample = Some((l.entities.last().unwrap().clone(), s));
                }
            }
        }
        if kind == WitherSkeleton {
            assert_eq!(enchanted, 0);
            continue;
        }
        assert!((420..=600).contains(&enchanted), "{kind:?} {enchanted}");
        let (e, s) = sample.unwrap();
        let mut copy = reload(&l);
        assert!(copy.valid_scavengers());
        assert_eq!(copy.recovery.worn_hand(e.id), Some(s));
        let mut drops = 0;
        for time in 0..512 {
            if let Some((_, item)) = loot::rewards(
                &e,
                time,
                0,
                &copy.burning,
                None,
                &copy.recovery,
                &copy.jockeys,
            )[2]
            {
                assert_eq!((item.id, item.spells()), (s.id, s.spells()));
                assert!(item.valid());
                drops += 1;
            }
        }
        assert_eq!(drops > 0, kind != Vex);
        assert_eq!(copy.recovery.acquired_stacks().count(), 0);
        copy.recovery.scavengers.get_mut(&e.id).unwrap().taken = 1;
        assert!(!copy.valid_scavengers());
    }
}

#[test]
fn generated_helmet_wears_and_protects_without_creating_a_second_inventory() {
    let (mut w, mut l, m) = fixture(Zombie);
    let mut helmet = Stack::one(310);
    let mut spells = crate::enchant::Enchantments::default();
    spells.add(0, 4);
    helmet.enchant(spells);
    helmet.meta |= u64::from(helmet.durability().unwrap().total - 1);
    l.entities[0].kit = MobKit::default().with_armor(0, ArmorMaterial::Diamond);
    let gear = l.recovery.scavengers.get_mut(&m.id).unwrap();
    gear.items[1] = Some(helmet);
    gear.generated_only = true;
    assert!(l.valid_scavengers());
    assert!(!offer(&mut w, &mut l, m, Stack::one(276)));
    assert_eq!(l.recovery.defense(&l.entities[0]).2, 4);
    assert!(l.recovery.wear_acquired_helmet(&mut l.entities[0], true));
    assert!(l.recovery.scavengers.is_empty());
    assert_eq!(l.entities[0].kit.armor(0), ArmorMaterial::None);
    assert_eq!(l.recovery.defense(&l.entities[0]).2, 0);
    assert!(l.valid_scavengers());
}

#[test]
fn observers_see_the_equipped_shape_and_shimmer_without_the_inventory() {
    let (mut world, mut life, mob) = fixture(Zombie);
    let id = mob.id;
    let view = |l: &Life| l.village_view(P, 53, &l.resident_views());
    assert!(view(&life).equipment.is_empty());
    assert!(offer(
        &mut world,
        &mut life,
        mob,
        Stack {
            count: 7,
            meta: 14,
            ..Stack::one(35)
        }
    ));
    assert_eq!(view(&reload(&life)).equipment, [(id, 1, 0)]);
    let mut helmet = Stack::one(310);
    let mut spells = crate::enchant::Enchantments::default();
    spells.add(0, 4);
    helmet.enchant(spells);
    assert!(offer(&mut world, &mut life, mob, helmet));
    let axe = Stack {
        meta: 133,
        ..Stack::one(666)
    };
    assert!(offer(&mut world, &mut life, mob, axe));
    let mut life = reload(&life);
    let mut scene = view(&life);
    assert!(scene.valid());
    assert_eq!(scene.equipment, [(id, 666, 2)]);
    assert_eq!(scene.equipment_for(id), (666, 2));
    assert!(scene.equipment_matches(&life.resident_views()));
    assert!(!scene.equipment_matches(&[]));
    let e = life.entities[0].as_view();
    let mut wrong = e.clone();
    wrong.body = Body::Creature(Cow);
    assert!(!scene.equipment_matches(&[wrong]));
    let mut wrong = e.clone();
    wrong.health = 0;
    assert!(!scene.equipment_matches(&[wrong]));
    let mut wrong = e.clone();
    wrong.kit = wrong.kit.with_weapon(Weapon::Bow);
    assert!(!scene.equipment_matches(&[wrong]));
    for (hand, sheen) in [(0, 1), (666, 4), (267, 0)] {
        let mut forged = scene.clone();
        forged.equipment = vec![(id, hand, sheen)];
        assert!(forged.valid());
        assert!(!forged.equipment_matches(std::slice::from_ref(&e)));
    }
    assert_eq!(scene.equipment_for(id + 1), (0, 0));
    assert!(life.village_view(P, 53, &[]).equipment.is_empty());
    life.entities[0].health = 0;
    assert!(view(&life).equipment.is_empty());
    for row in [
        (id, 0, 0),
        (0, 666, 1),
        (id, 310, 2),
        (id, 666, 32),
        (id, u16::MAX, 0),
    ] {
        scene.equipment = vec![row];
        assert!(!scene.valid());
    }
    scene.equipment = vec![(id, 0, 1), (id, 1, 0)];
    assert!(!scene.valid());
}

#[test]
fn worn_trim_is_visible_only_on_the_carrier_that_picked_it_up() {
    let (mut w, life, mob) = fixture(Zombie);
    let plate = Stack::one(311);
    let gold = plate.with_trim(crate::trim::TIDE, Stack::one(266)).unwrap();
    let scene = |l: &Life| l.village_view(P, 53, &l.resident_views());
    let mut plain = reload(&life);
    assert!(offer(&mut w, &mut plain, mob, plate));
    let mut adorned = reload(&life);
    assert!(offer(&mut w, &mut adorned, mob, gold));
    let a = scene(&reload(&adorned));
    let b = scene(&reload(&plain));
    assert_ne!(a, b);
    let word = gold.worn_appearance();
    assert!(a.valid() && a.equipment_matches(&adorned.resident_views()));
    assert_eq!(a.trims_for(mob.id), [0, word, 0, 0]);
    assert!(b.armor_trims.is_empty());
    assert!(!a.equipment_matches(&[]));
    let mut cart = adorned.entities[0].as_view();
    cart.body = Body::Vehicle(rustcraft_voxel::vehicles::VehicleKind::Cart, 0.);
    let mut frame = vec![cart.clone(), adorned.entities[0].as_view()];
    assert!(a.equipment_matches(&frame));
    frame.insert(0, adorned.entities[0].as_view());
    assert!(!a.equipment_matches(&frame));
    let mut culled = vec![cart; Life::VIEW_LIMIT];
    culled.push(adorned.entities[0].as_view());
    assert!(!a.equipment_matches(&culled));
    assert!(scene(&adorned).valid());
    assert!(adorned.village_view(P, 53, &culled).armor_trims.is_empty());
    assert!(adorned.village_view(P, 53, &[]).armor_trims.is_empty());
    let mut old = serde_json::to_value(&b).unwrap();
    old.as_object_mut().unwrap().remove("armor_trims");
    assert_eq!(serde_json::from_value::<VillageView>(old).unwrap(), b);
    for row in [
        [word, 0, 0, 0],
        [0; 4],
        [0, 311, 0, 0],
        [0, word | 0x4000, 0, 0],
    ] {
        let mut bad = a.clone();
        bad.armor_trims[0].1 = row;
        assert!(!bad.valid());
    }
    let mut dup = a.clone();
    dup.armor_trims.extend_from_slice(&a.armor_trims);
    assert!(!dup.valid());
    adorned.entities[0].health = 0;
    assert!(!a.equipment_matches(&adorned.resident_views()));
    assert!(scene(&adorned).armor_trims.is_empty());
}

#[test]
fn worn_trim_leaves_with_the_replaced_piece() {
    let (mut w, mut l, mob) = fixture(Skeleton);
    let iron = Stack::one(307)
        .with_trim(crate::trim::TIDE, Stack::one(266))
        .unwrap();
    assert!(offer(&mut w, &mut l, mob, iron));
    let old = l.village_view(P, 53, &l.resident_views());
    assert_eq!(old.trims_for(mob.id)[1], iron.worn_appearance());
    assert!(offer(&mut w, &mut l, mob, Stack::one(311)));
    let l = reload(&l);
    assert!(
        l.village_view(P, 53, &l.resident_views())
            .armor_trims
            .is_empty()
    );
    assert!(!old.equipment_matches(&l.resident_views()));
    assert_eq!(
        l.entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s==iron))
            .count(),
        1
    );
}

#[test]
fn worn_trim_and_sheen_roundtrip_in_each_ordinary_and_patient_slot() {
    for patient in [false, true] {
        let (mut w, mut l, mob) = fixture(Zombie);
        if patient {
            l.recovery.scavengers.clear();
            l.entities[0].form =
                Form::Infected(crate::life::villagers::Outfit::from_code(2, false));
            assert!(l.entities[0].zombie_villager().is_some());
        }
        let mut words = [0; 4];
        for (i, metal) in [266, 605, 654, 388].into_iter().enumerate() {
            let mut piece = Stack::one(725 + i as u16)
                .with_trim(crate::trim::TIDE, Stack::one(metal))
                .unwrap();
            if i % 2 == 0 {
                let mut spells = crate::enchant::Enchantments::default();
                spells.add(0, 4);
                piece.enchant(spells);
            }
            words[i] = piece.worn_appearance();
            if patient {
                let p = l.recovery.patients.entry(mob.id).or_default();
                assert_eq!(p.gear.take(piece), Some(None));
            } else {
                assert!(offer(&mut w, &mut l, mob, piece));
            }
        }
        let l = reload(&l);
        let visible = l.visible(P);
        let scene = l.village_view(P, 53, &visible);
        assert!(scene.valid() && scene.equipment_matches(&visible));
        assert_eq!(scene.equipment_for(mob.id), (0, 0b01010));
        assert_eq!(scene.trims_for(mob.id), words);
        if let Some(p) = scene.patient(mob.id) {
            assert!(patient);
            assert_eq!(&p.gear[1..], &[725, 726, 727, 728]);
            let mut conflicting = scene.clone();
            conflicting.patients.push(*p);
            assert!(!conflicting.equipment_matches(&visible));
        } else {
            assert!(!patient);
        }
    }
}

#[test]
fn retiring_a_carrier_keeps_acquisitions_and_rejects_orphaned_records() {
    let (mut w, mut l, m) = fixture(Zombie);
    let observer = |distance| Observer::at([P[0] + distance, P[1], P[2]]);
    let check = |life: &Life| {
        Life::check_custody(
            [(crate::travel::Dimension::Overworld, life)].into_iter(),
            std::iter::empty(),
        )
    };
    l.time = 7;
    l.retire_wildlife(&w, &[observer(128.)]);
    assert!(l.recovery.scavengers.contains_key(&m.id));
    check(&l).unwrap();
    let mut malformed = reload(&l);
    malformed.entities.clear();
    assert_eq!(
        check(&malformed).unwrap_err().to_string(),
        "Invalid mob equipment record"
    );
    let mut acquired = reload(&l);
    assert!(offer(&mut w, &mut acquired, m, Stack::one(267)));
    // An older save can still contain a stale distance clock after pickup.
    acquired.wild_since.insert(m.id, 1);
    acquired.retire_wildlife(&w, &[observer(128.01)]);
    assert_eq!(acquired.entities.len(), 1);
    assert!(!acquired.wild_since.contains_key(&m.id));
    assert_eq!(acquired.recovery.worn_hand(m.id), Some(Stack::one(267)));
    check(&acquired).unwrap();
    l.retire_wildlife(&w, &[observer(128.01)]);
    assert!(l.entities.is_empty());
    assert!(!l.recovery.scavengers.contains_key(&m.id));
    check(&reload(&l)).unwrap();
}

#[test]
fn dyed_leather_round_trips_as_an_item_and_only_projects_its_worn_color() {
    let (mut w, mut l, mob) = fixture(Skeleton);
    let tunic = Stack::one(299).with_armor_tint([61, 68, 169]).unwrap();
    assert!(offer(&mut w, &mut l, mob, tunic));
    let mut loaded = reload(&l);
    let views = loaded.resident_views();
    let shown = loaded.village_view(P, 53, &views);
    let word = shown.trims_for(mob.id)[1];
    assert!(shown.valid() && shown.equipment_matches(&views));
    assert_eq!(crate::trim::worn_dye(word), Some([60, 68, 170]));
    assert_eq!(crate::trim::worn_piece(word), (299, None));
    assert!(offer(&mut w, &mut loaded, mob, Stack::one(311)));
    assert!(
        loaded
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(s) if s==tunic))
    );
}

#[test]
fn mob_griefing_pauses_scavenging_without_losing_the_pickup_or_its_claim() {
    let (mut w, mut l, m) = fixture(Zombie);
    let item = Stack::one(1);
    l.rules.mob_griefing = false;
    assert!(!offer(&mut w, &mut l, m, item));
    assert!(l.wild_since.contains_key(&m.id));
    assert_eq!(l.physical_stacks().collect::<Vec<_>>(), [item]);
    let drop = l.entities[1].id;
    let mut collected = BTreeSet::new();
    l.rules.mob_griefing = true;
    l.scavenge(&mut w, &[(0, m)], &mut collected);
    assert_eq!(collected, BTreeSet::from([drop]));
    assert_eq!(l.entities[1].health, 0);
    l.entities.remove(1);
    l.rules.mob_griefing = false;
    let l = reload(&l);
    assert_eq!(l.physical_stacks().collect::<Vec<_>>(), [item]);
    assert!(!l.wild_since.contains_key(&m.id));
}
