use super::*;
use crate::travel::{Dimension, Travel};
use rustcraft_voxel::portals;

fn passage() -> (World, World, Explorer, Travel) {
    let (_, mut target) = arena();
    let (_, mut origin) = arena_in(target.generator().nether());
    for w in [&mut origin, &mut target] {
        portals::build_gate(w, [0, Y, 0]);
    }
    let mut actor = Explorer {
        owner: 9,
        ..Explorer::default()
    };
    actor.journey.dimension = Dimension::Nether;
    for _ in 1..80 {
        assert!(actor.journey.contact(&mut origin, point(0, 0)).is_none());
    }
    let travel = actor.journey.contact(&mut origin, point(0, 0)).unwrap();
    assert_eq!(travel.dest, Dimension::Overworld);
    (origin, target, actor, travel)
}

#[test]
fn a_clutch_survives_relocation_and_only_the_new_bank_receives_it() {
    let (mut origin, mut target, actor, trip) = passage();
    let (mut src, mut dst) = (Life::default(), Life::default());
    let id = spawn(&mut src, Creature::Frog, false);
    let mut brain = Brain::new(Mob::unowned(Creature::Frog, point(0, 0), false), src.time);
    brain.nest_wait = Some(0);
    src.brains.insert(id, brain);
    dst.entity(point(-8, 0), Body::Creature(Creature::Pig), 10);
    dst.time = 500;
    let moving = src.take_gate_frogs(&mut origin, &actor, trip).unwrap();
    dst.bring_gate_frogs(moving, point(4, 4));
    assert!(!src.brains.contains_key(&id));
    assert!(!dst.brains.contains_key(&id));
    let new = dst.next_id;
    assert_ne!(id, new);
    reload(&mut dst);
    assert_eq!(dst.brains[&new].home, point(4, 4));
    target.set(5, Y - 1, 4, Block::Water);
    dst.lay_clutch(&mut target, new);
    assert_eq!(target.get(5, Y, 4), Block::Frogspawn);
    target.set(5, Y, 4, Block::Air);
    reload(&mut dst);
    dst.lay_clutch(&mut target, new);
    assert_eq!(target.get(5, Y, 4), Block::Air);
}

#[test]
fn a_leader_keeps_its_roll_and_damage_after_the_rider_leaves() {
    let (mut origin, mut target, actor, trip) = passage();
    let (mut src, mut dst) = (Life::default(), Life::default());
    src.time = 1234;
    src.set_world_time(15_000);
    src.rules.difficulty = crate::Difficulty::Hard;
    let id = spawn(&mut src, Pigman, false);
    src.equip_raider(236, Pigman);
    let cap = src.entities[0].health;
    assert!(cap > Pigman.max_hp());
    src.entities[0].health -= 3;
    let key = src.entities[0].identity(Dimension::Nether);
    dst.entity(point(-8, 0), Body::Creature(Creature::Pig), 10);
    src.pigman_riders.insert(id, (33, src.time - 5));
    assert!(src.gate_guests(&mut origin, &actor, trip).is_none());
    src.time += 1;
    let group = src.gate_guests(&mut origin, &actor, trip).unwrap();
    group.arrive(&mut src, &mut dst, &mut target, point(0, 0), &[]);
    assert!(src.entities.is_empty() && src.horde.empty());
    assert!(src.pigman_riders.is_empty());
    reload(&mut dst);
    let guest = &dst.entities[1];
    assert_eq!(guest.identity(Dimension::Overworld), key);
    assert_ne!(guest.id, id);
    assert_eq!(guest.health, cap - 3);
    assert_eq!(dst.horde.cap(guest, Pigman.max_hp()), cap);
    assert_eq!(dst.horde.cap(&dst.entities[0], 10), 10);
    Life::check_custody(
        [(Dimension::Nether, &src), (Dimension::Overworld, &dst)].into_iter(),
        [&actor].into_iter(),
    )
    .unwrap();
}

#[test]
fn a_guest_needs_a_live_player_an_intact_gate_and_a_free_exit() {
    let (mut origin, mut target, mut actor, trip) = passage();
    let mut src = Life::default();
    let mut dst = Life::default();
    let feet = point(0, 0);
    let id = spawn(&mut src, Piglin, false);
    src.passengers.insert(id, 2);
    assert!(src.gate_guests(&mut origin, &actor, trip).is_none());
    src.passengers.clear();
    actor.vitals.health = 0;
    assert!(src.gate_guests(&mut origin, &actor, trip).is_none());
    actor.vitals.health = 20;
    for trip in [
        Travel {
            return_home: true,
            ..trip
        },
        Travel {
            dest: Dimension::End,
            ..trip
        },
    ] {
        assert!(src.gate_guests(&mut origin, &actor, trip).is_none());
    }
    origin.set(1, Y + 2, 0, Block::Air);
    assert!(src.gate_guests(&mut origin, &actor, trip).is_none());
    origin.set(1, Y + 2, 0, Block::NetherPortal);
    actor.pack.items.belt[0] = Some(Stack::one(266));
    assert!(src.offer_gold(&mut actor, 0, 0));
    let mut cross = |target: &mut World, players: &[Point]| {
        let group = src.gate_guests(&mut origin, &actor, trip).unwrap();
        group.arrive(&mut src, &mut dst, target, feet, players);
        assert!(dst.entities.is_empty());
        assert!(src.brains[&id].inspecting_gold());
        assert_eq!(src.entities.len(), 1);
    };
    target.set(0, Y - 1, 0, Block::Air);
    cross(&mut target, &[feet]);
    target.set(0, Y - 1, 0, Block::Obsidian);
    cross(
        &mut target,
        &[feet, point(0, 1), point(1, 1), point(0, -1), point(1, -1)],
    );
    for z in [-1, 1] {
        for x in 0..=1 {
            target.set(x, Y + 1, z, Block::GlassPane);
        }
    }
    cross(&mut target, &[feet]);
}

#[test]
fn guest_age_and_custody_survive_id_conflicts_and_a_second_player_cannot_move_it_again() {
    for (kind, young) in [
        (Hoglin, false),
        (Hoglin, true),
        (Piglin, false),
        (Piglin, true),
        (PiglinBrute, false),
    ] {
        let (mut origin, mut target, mut actor, trip) = passage();
        let (mut src, mut dst) = (Life::default(), Life::default());
        for life in [&mut src, &mut dst] {
            life.rules.spawn_animals = false;
            life.rules.spawn_monsters = false;
        }
        src.time = 900;
        dst.time = 15;
        let id = spawn(&mut src, kind, young);
        src.entities[0].age = 127;
        src.entities[0].health = 7;
        src.entities[0].kit = src.entities[0].kit.with_left_handed(true);
        src.names.insert(id, "Hearth".into());
        src.creature_recovery.insert(id, (897, 3));
        src.burning.insert(id, 905);
        src.helmet_wear.insert(id, 7);
        src.sentries.residents.insert(id);
        src.environment.cooldown.insert(id, 932);
        let paid = kind == Piglin && !young;
        if paid {
            src.entities[0].kit = src.entities[0].kit.with_weapon(Weapon::GoldenSword);
            actor.pack.items.belt[0] = Some(Stack::one(266));
            assert!(src.offer_gold(&mut actor, 0, 0));
            for seed in 1..256 {
                src.recovery.enchant_spawn(
                    &src.entities[0],
                    kind,
                    seed,
                    Difficulty::Hard,
                    3_600_000,
                );
                if src.recovery.worn_hand(id).is_some() {
                    break;
                }
            }
            assert!(src.recovery.worn_hand(id).is_some());
        }
        let gear = src.recovery.worn_hand(id);
        let expected = src.entities[0].weapon();
        // A second field and an occupied ID in the destination are independent.
        portals::build_gate(&mut origin, [0, Y, 4]);
        src.entity(point(0, 4), Body::Creature(kind), 8);
        dst.entity(point(4, 4), Body::Creature(Creature::Cow), 10);
        dst.names.insert(id, "Resident".into());
        let group = src.gate_guests(&mut origin, &actor, trip).unwrap();
        let repeat = src.gate_guests(&mut origin, &actor, trip).unwrap();
        for arrival in [group, repeat] {
            arrival.arrive(&mut src, &mut dst, &mut target, point(0, 0), &[point(0, 0)]);
            Life::check_custody(
                [(Dimension::Nether, &src), (Dimension::Overworld, &dst)].into_iter(),
                [&actor].into_iter(),
            )
            .unwrap();
            reload(&mut src);
            reload(&mut dst);
        }
        assert_eq!(src.entities.len(), 1);
        assert_eq!(src.entities[0].at, point(0, 4));
        assert_eq!(src.name_for(id), None);
        assert!(!src.brains.contains_key(&id));
        assert!(!src.sentries.residents.contains(&id));
        assert_eq!(src.recovery.worn_hand(id), None);
        assert_eq!(dst.entities.len(), 2);
        assert_eq!(dst.name_for(id), Some("Resident"));
        let e = &dst.entities[1];
        assert_ne!(e.id, id);
        assert_eq!(dst.name_for(e.id), Some("Hearth"));
        assert_eq!((e.age, e.health, e.weapon()), (127, 7, expected));
        assert_eq!(matches!(e.body, Body::Young(_)), young);
        assert!(e.kit.left_handed());
        assert!(dst.sentries.residents.contains(&e.id));
        assert_eq!(dst.creature_recovery[&e.id], (12, 3));
        assert_eq!(dst.burning[&e.id], 20);
        assert_eq!(dst.environment.cooldown[&e.id], 47);
        assert_eq!(dst.helmet_wear[&e.id], 7);
        assert_eq!(dst.recovery.worn_hand(e.id), gear);
        assert_eq!(
            dst.brains.get(&e.id).is_some_and(Brain::inspecting_gold),
            paid
        );
        let moved = e.id;
        if paid {
            let dead = e.clone();
            let mut dst = dst.clone();
            dst.return_unspent_gold(&dead);
            dst.return_unspent_gold(&dead);
            assert_eq!(
                dst.entities
                    .iter()
                    .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(266)))
                    .count(),
                1
            );
        }
        // No fire damage or other new injuries during the exposure trial.
        dst.burning.clear();
        ticks(&mut dst, &mut target, point(20, 0), 300);
        reload(&mut dst);
        let before = mob(&dst, moved);
        assert_eq!(before.health, 7);
        assert!(matches!(before.body, Body::Creature(k)|Body::Young(k) if k==kind));
        ticks(&mut dst, &mut target, point(20, 0), 1);
        reload(&mut dst);
        let after = mob(&dst, moved);
        let undead = if kind == Hoglin { Zoglin } else { Pigman };
        assert!(matches!(after.body,Body::Creature(k)|Body::Young(k) if k==undead));
        assert_eq!(matches!(after.body, Body::Young(_)), young);
        assert_eq!((after.health, after.weapon()), (undead.max_hp(), expected));
        assert!(after.kit.left_handed());
        assert_eq!(dst.name_for(moved), Some("Hearth"));
        assert_eq!(dst.recovery.worn_hand(moved), gear);
        ticks(&mut src, &mut origin, point(20, 0), 301);
        assert!(matches!(mob(&src,id+1).body,Body::Creature(k) if k==kind));
        Life::check_custody(
            [(Dimension::Nether, &src), (Dimension::Overworld, &dst)].into_iter(),
            [&actor].into_iter(),
        )
        .unwrap();
    }
}

#[test]
fn a_younger_destination_preserves_only_remaining_hurt_and_player_credit() {
    for clock in [0, 2, 3, 180] {
        for elapsed in [0, 3, 9, 10, 99, 100] {
            let (mut origin, mut target, actor, trip) = passage();
            let (mut src, mut dst) = (Life::default(), Life::default());
            src.time = 180;
            dst.time = clock;
            let id = spawn(&mut src, Piglin, false);
            dst.entity(point(4, 4), Body::Creature(Creature::Cow), 10);
            src.creature_recovery.insert(id, (src.time - elapsed, 4));
            src.recent_hits.remember(id, src.time - elapsed);
            let group = src.gate_guests(&mut origin, &actor, trip).unwrap();
            group.arrive(&mut src, &mut dst, &mut target, point(0, 0), &[point(0, 0)]);
            let moved = dst.entities[1].id;
            assert_ne!(id, moved);
            reload(&mut dst);
            let mut trial = dst.creature_recovery.clone();
            let raw = combat::creature_impact(&mut trial, moved, dst.time, 1);
            assert_eq!(raw, if elapsed < 10 { (0, false) } else { (1, true) });
            if elapsed < 10 {
                assert_eq!(
                    combat::creature_impact(&mut trial, moved, dst.time, 5),
                    (1, false)
                );
                ticks(&mut dst, &mut target, point(20, 0), (9 - elapsed) as usize);
                reload(&mut dst);
                assert_eq!(
                    combat::creature_impact(&mut dst.creature_recovery, moved, dst.time, 1),
                    (0, false)
                );
                ticks(&mut dst, &mut target, point(20, 0), 1);
                assert!(!dst.creature_recovery.contains_key(&moved));
            }
            assert!(!src.creature_recovery.contains_key(&id));
            assert!(src.recent_hits.is_empty());
            assert!(!dst.recent_hits.take(id, dst.time));
            if elapsed < 100 {
                let mut pending = dst.recent_hits.clone();
                assert!(pending.take(moved, clock + 99 - elapsed));
                assert!(!pending.take(moved, clock + 99 - elapsed));
            }
            assert!(!dst.recent_hits.take(moved, clock + 100 - elapsed));
        }
    }
}

#[test]
fn only_loaded_dry_exit_space_can_receive_the_entire_body() {
    for kind in [Piglin, Hoglin] {
        for (height, hazard) in [
            (0, Block::WitherRose),
            (1, Block::Water),
            (1, Block::PowderSnow),
            (0, Block::sweet_berry_bush(3)),
            (0, Block::Cobweb),
        ] {
            let (mut origin, mut target, actor, trip) = passage();
            let (mut src, mut dst) = (Life::default(), Life::default());
            let id = spawn(&mut src, kind, false);
            for x in 0..=1 {
                for z in [-1, 1] {
                    target.set(x, Y + height, z, hazard);
                }
            }
            let group = src.gate_guests(&mut origin, &actor, trip).unwrap();
            group.arrive(&mut src, &mut dst, &mut target, point(0, 0), &[point(0, 0)]);
            assert!(dst.entities.is_empty(), "{kind:?} {hazard:?}");
            for z in [-1, 1] {
                target.set(1, Y + height, z, Block::Air);
            }
            if kind == Hoglin {
                // The center is clear, but the leading corner still reaches x=0.
                let group = src.gate_guests(&mut origin, &actor, trip).unwrap();
                group.arrive(&mut src, &mut dst, &mut target, point(0, 0), &[point(0, 0)]);
                assert!(dst.entities.is_empty(), "{kind:?} {hazard:?}");
                target.set(0, Y + height, -1, Block::Air);
            }
            let group = src.gate_guests(&mut origin, &actor, trip).unwrap();
            group.arrive(&mut src, &mut dst, &mut target, point(0, 0), &[point(0, 0)]);
            assert!(src.entities.is_empty(), "{kind:?} {hazard:?}");
            let landed = mob(&dst, id);
            if kind == Piglin {
                assert_eq!(landed.at[0], 1.5);
            } else {
                assert_eq!(landed.at[2], -0.5);
            }
        }
    }
}

#[test]
fn rose_strike_and_skull_timers_cross_once_with_their_remaining_durations() {
    let (mut origin, mut target, actor, trip) = passage();
    let (mut src, mut dst) = (Life::default(), Life::default());
    src.time = 80;
    dst.time = 9;
    let id = spawn(&mut src, Piglin, false);
    src.flowers.mobs.expose(id, src.time, 20);
    src.flowers.struck_mobs.dose(id, src.time);
    src.flowers.skull_mobs.skull(id, src.time, Difficulty::Hard);
    let group = src.gate_guests(&mut origin, &actor, trip).unwrap();
    group.arrive(&mut src, &mut dst, &mut target, point(0, 0), &[point(0, 0)]);
    assert!(src.flowers.mobs.empty());
    assert!(src.flowers.struck_mobs.empty());
    assert!(src.flowers.skull_mobs.empty());
    reload(&mut dst);
    ticks(&mut dst, &mut target, point(20, 0), 1);
    assert_eq!(mob(&dst, id).health, Piglin.max_hp() - 1);
    assert_eq!(dst.flowers.mobs.pause(id, dst.time), 19);
    assert_eq!(dst.flowers.struck_mobs.pause(id, dst.time), 199);
    assert_eq!(dst.flowers.skull_mobs.pause(id, dst.time), 799);
}

#[test]
fn only_storm_protection_uses_a_future_hurt_clock() {
    for age in 0..=60 {
        assert_eq!(combat::recovering(age, 50, u8::MAX), age < 60);
    }
    assert!(!combat::recovering(50, 51, 4));
    let mut source = Life::default();
    source.recent_hits.remember(1, 100);
    assert!(!source.recent_hits.take(1, 99));
    assert!(!source.recent_hits.take(1, 100));
}

#[test]
fn a_juvenile_keeps_one_paid_ingot_across_remap_and_returns_it_once_on_death() {
    for second in [false, true] {
        let (mut origin, mut target, actor, trip) = passage();
        let (mut src, mut dst) = (Life::default(), Life::default());
        for life in [&mut src, &mut dst] {
            life.rules.spawn_animals = false;
            life.rules.spawn_monsters = false;
        }
        let id = spawn(&mut src, Piglin, true);
        src.entities[0].kit = src.entities[0]
            .kit
            .with_left_handed(second)
            .with_weapon(Weapon::GoldenSword);
        for seed in 1..256 {
            src.recovery
                .enchant_spawn(&src.entities[0], Piglin, seed, Difficulty::Hard, 3_600_000);
            if src.recovery.worn_hand(id).is_some() {
                break;
            }
        }
        assert!(src.recovery.worn_hand(id).is_some());
        src.drop_stack(point(0, 0), Stack::one(266));
        src.entities.last_mut().unwrap().age = 10;
        ticks(&mut src, &mut origin, point(20, 0), 121);
        reload(&mut src);
        assert!(
            src.visible(point(0, 0))
                .iter()
                .any(|e| e.id == id && e.kit.keeping_gold())
        );
        src.entities[0].at = point(0, 0);
        dst.entity(point(4, 4), Body::Creature(Creature::Cow), 10);
        let group = src.gate_guests(&mut origin, &actor, trip).unwrap();
        group.arrive(&mut src, &mut dst, &mut target, point(0, 0), &[point(0, 0)]);
        assert!(src.entities.is_empty());
        assert!(!src.brains.contains_key(&id));
        let new = dst.entities[1].id;
        assert_ne!(id, new);
        reload(&mut dst);
        ticks(&mut dst, &mut target, point(20, 0), 299);
        if second {
            dst.drop_stack(mob(&dst, new).at, Stack::one(266));
            dst.entities.last_mut().unwrap().age = 10;
        }
        ticks(&mut dst, &mut target, point(20, 0), 1);
        assert_eq!(dst.brains[&new].inspecting_gold(), second);
        assert!(matches!(mob(&dst, new).body, Body::Young(Piglin)));
        reload(&mut dst);
        ticks(&mut dst, &mut target, point(20, 0), 1);
        reload(&mut dst);
        let e = mob(&dst, new);
        assert!(matches!(e.body, Body::Young(Pigman)));
        let at = e.at;
        let copy = dst.visible(at).into_iter().find(|e| e.id == new).unwrap();
        assert!(copy.kit.keeping_gold() && !copy.kit.inspecting_gold());
        assert_eq!(copy.kit.left_handed(), second);
        assert_eq!(e.weapon(), Weapon::Bare);
        assert_eq!(dst.recovery.worn_hand(new), None);
        assert!(dst.valid_scavengers());
        let gold = |l: &Life| {
            l.entities
                .iter()
                .map(|e| match e.body {
                    Body::Drop(s) if s.id == 266 => s.count,
                    _ => 0,
                })
                .sum::<u8>()
        };
        assert_eq!(gold(&dst), u8::from(second));
        ticks(&mut dst, &mut target, point(20, 0), 5);
        let index = dst.entities.iter().position(|e| e.id == new).unwrap();
        let victim = dst.entities.remove(index);
        dst.finish_creature(&mut target, victim, 0);
        assert_eq!(gold(&dst), 1 + u8::from(second));
        reload(&mut dst);
        ticks(&mut dst, &mut target, point(20, 0), 3);
        assert_eq!(gold(&dst), 1 + u8::from(second));
        Life::check_custody(
            [(Dimension::Nether, &src), (Dimension::Overworld, &dst)].into_iter(),
            [&actor].into_iter(),
        )
        .unwrap();
    }
}

#[test]
fn all_nine_gate_travelers_cross_once_in_each_direction_without_a_player_trip() {
    for (kind, young) in [
        (Hoglin, false),
        (Hoglin, true),
        (Piglin, false),
        (Piglin, true),
        (PiglinBrute, false),
        (Pigman, false),
        (Pigman, true),
        (Zoglin, false),
        (Zoglin, true),
    ] {
        for home in [true, false] {
            let (mut origin, mut target, _, _) = passage();
            if home {
                std::mem::swap(&mut origin, &mut target);
            }
            let (mut src, mut dst) = (Life::default(), Life::default());
            src.rules.spawn_animals = false;
            src.rules.spawn_monsters = false;
            let id = spawn(&mut src, kind, young);
            src.names.insert(id, "Trail".into());
            if kind == Pigman {
                assert_eq!(
                    src.alchemy
                        .physical_hit(&src.entities[0], 1, &mut src.recovery),
                    (0, true)
                );
            }
            dst.gates.push(portals::build_gate(&mut target, [12, Y, 0]));
            dst.gates.push([0, Y, 0]);
            dst.entity(point(11, 3), Body::Creature(Creature::Cow), 10);
            ticks(&mut src, &mut origin, point(20, 0), 1);
            let mut groups = src.walking_guests(&origin);
            assert_eq!(groups.len(), 1, "{kind:?} young={young} home={home}");
            assert!(src.walking_guests(&origin).is_empty());
            let group = groups.pop().unwrap();
            assert_eq!(group.destination(), Dimension::of(&target));
            group.arrive_loaded(&mut src, &mut dst, &mut target, &[]);
            assert!(src.entities.is_empty());
            reload(&mut dst);
            let moved = &dst.entities[1];
            assert_ne!(moved.id, id);
            assert!(moved.at[0] < 2.);
            assert_eq!(dst.name_for(moved.id), Some("Trail"));
            assert!(src.alchemy.armor_wounds.is_empty());
            assert!(!dst.alchemy.armor_wounds.contains_key(&id));
            if kind == Pigman {
                assert_eq!(
                    dst.alchemy.physical_hit(moved, 1, &mut dst.recovery),
                    (1, true)
                );
            }
            assert!(matches!(moved.body, Body::Creature(k) | Body::Young(k) if k==kind));
            assert_eq!(matches!(moved.body, Body::Young(_)), young);
            assert_eq!(dst.gate_delay[&moved.id], 300);
            assert_eq!(moved.form, Form::Natural);
        }
    }
}

#[test]
fn conversion_and_gate_delay_tick_independently_across_reloads_and_pauses() {
    let (mut home, mut away, mut actor, mut trip) = passage();
    let (mut src, mut dst) = (Life::default(), Life::default());
    for l in [&mut src, &mut dst] {
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.gates.push([0, Y, 0]);
    }
    let id = spawn(&mut src, Piglin, true);
    src.names.insert(id, "Traveler".into());
    let group = src.gate_guests(&mut home, &actor, trip).unwrap();
    group.arrive(&mut src, &mut dst, &mut away, point(0, 0), &[]);
    assert_eq!(dst.gate_delay[&id], 300);
    let outside = |l: &mut Life, w: &mut World, n| {
        for _ in 0..n {
            l.entities[0].at = point(5, 0);
            ticks(l, w, point(20, 0), 1);
        }
    };
    outside(&mut dst, &mut away, 299);
    reload(&mut dst);
    assert_eq!(dst.gate_delay[&id], 1);
    dst.time += 1200;
    ticks(&mut dst, &mut away, point(400, 0), 2);
    assert_eq!(dst.gate_delay[&id], 1);
    dst.entities[0].at = point(0, 0);
    ticks(&mut dst, &mut away, point(20, 0), 1);
    assert_eq!(dst.gate_delay[&id], 300);
    assert!(dst.walking_guests(&away).is_empty());
    actor.journey.dimension = Dimension::Nether;
    trip.dest = Dimension::Nether;
    assert!(dst.gate_guests(&mut away, &actor, trip).is_none());
    reload(&mut dst);
    assert!(matches!(mob(&dst, id).body, Body::Young(Piglin)));
    outside(&mut dst, &mut away, 1);
    reload(&mut dst);
    assert!(matches!(mob(&dst, id).body, Body::Young(Pigman)));
    assert_eq!(dst.gate_delay[&id], 299);
    outside(&mut dst, &mut away, 298);
    assert_eq!(dst.gate_delay[&id], 1);
    outside(&mut dst, &mut away, 1);
    reload(&mut dst);
    assert!(!dst.gate_delay.contains_key(&id));
    dst.entities[0].at = point(0, 0);
    ticks(&mut dst, &mut away, point(20, 0), 1);
    let group = dst.walking_guests(&away).pop().unwrap();
    group.arrive_loaded(&mut dst, &mut src, &mut home, &[]);
    assert!(dst.entities.is_empty());
    assert!(matches!(src.entities[0].body, Body::Young(Pigman)));
    assert_eq!(src.name_for(src.entities[0].id), Some("Traveler"));
    assert_eq!(src.gate_delay[&src.entities[0].id], 300);
}

#[test]
fn final_frame_edits_and_passengers_block_departure_without_loading_a_neighbor() {
    let (mut src, mut w) = arena();
    portals::build_gate(&mut w, [0, Y, 0]);
    let id = spawn(&mut src, Pigman, false);
    ticks(&mut src, &mut w, point(20, 0), 1);
    let mut transport = src.clone();
    transport.passengers.insert(id, 7);
    assert!(transport.walking_guests(&w).is_empty());
    let mut broken = src.clone();
    w.set(0, Y + 2, 0, Block::Air);
    assert!(broken.walking_guests(&w).is_empty());
    w.set(0, Y + 2, 0, Block::NetherPortal);
    // The touched cell is visible. Its left pillar alone is unavailable.
    w.unload(rustcraft_voxel::ChunkPos::at(-1, 0));
    let loaded = w.loaded_count();
    assert!(src.walking_guests(&w).is_empty());
    assert_eq!(w.loaded_count(), loaded);
    assert_eq!(src.entities.len(), 1);
    assert!(src.gate_delay.is_empty());
}

#[test]
fn portal_guest_transfer_cannot_split_a_converting_pair() {
    let (mut origin, _, actor, trip) = passage();
    for host in [Hoglin, Zoglin] {
        for guest in [Piglin, Pigman] {
            let mut src = Life::default();
            let mount = spawn(&mut src, host, true);
            let rider = spawn(&mut src, guest, true);
            src.jockeys.push(crate::life::Jockey { mount, rider });
            src.sync_jockeys();
            reload(&mut src);
            assert!(src.valid_horses());
            assert!(src.gate_guests(&mut origin, &actor, trip).is_none());
            src.release_passenger_mob(rider);
            assert!(src.gate_guests(&mut origin, &actor, trip).is_some());
        }
    }
}
