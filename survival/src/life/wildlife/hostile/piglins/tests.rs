use super::*;
use Body::{Creature as Adult, Young};

fn pen(actors: &[(f32, Body)]) -> (World, Life, Vec<(usize, Mob)>) {
    let mut w = World::with_generator(467, rustcraft_voxel::Generator::RegionalNether);
    for x in 1..=14 {
        for z in 4..=11 {
            for y in 108..=113 {
                w.set(x, y, z, if y == 108 { Block::Stone } else { Block::Air });
            }
        }
    }
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    for &(x, body) in actors {
        l.entity([x, 109., 7.5], body, 16);
    }
    let mut mobs = Vec::new();
    for (i, e) in l.entities.iter().enumerate() {
        let me = Mob::snapshot(e, &l.environment, false, l.time).unwrap();
        l.brains.insert(me.id, Brain::new(me, l.time));
        mobs.push((i, me));
    }
    (w, l, mobs)
}

fn wait(l: &mut Life, id: u64, ticks: u16) {
    l.brains
        .get_mut(&id)
        .unwrap()
        .piglin
        .get_or_insert_with(Default::default)
        .wait = Some(ticks);
}

fn reload(l: &mut Life) {
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}

fn holder(owner: u64, x: f32, hand: usize, item: Stack) -> Observer {
    let mut actor = Explorer {
        owner,
        ..Default::default()
    };
    let mut player = Player::new(467);
    player.feet = [x, 109., 7.5];
    actor.gear.armor[0] = Some(Stack::one(314));
    if hand == 0 {
        actor.pack.items.belt[player.slot] = Some(item);
    } else {
        actor.gear.offhand = Some(item);
    }
    Observer::new(&actor, &player)
}

#[test]
fn either_hand_turns_an_idle_piglin_toward_the_nearest_visible_gold_only() {
    for hand in [0, 1] {
        for reverse in [false, true] {
            let (mut w, mut life, _) = pen(&[(7.5, Adult(Piglin))]);
            let mut players = [
                holder(9, 4.5, hand, Stack::one(266)),
                holder(2, 10.5, hand, Stack::one(266)),
                holder(1, 6.5, hand, Stack::one(371)), // Gold nuggets do not count.
            ];
            if reverse {
                players.reverse();
            }
            life.time = 1;
            life.wildlife_step(&mut w, &players);
            let piglin = &life.visible(players[0].feet)[0];
            assert!(piglin.valid_for_play());
            assert_eq!(piglin.mob_signal(), MobSignal::Rest);
            assert!((piglin.aim_yaw().unwrap() - std::f32::consts::FRAC_PI_2).abs() < 0.03);
            assert!(!life.brains[&1].inspecting_gold());
            assert!(life.brains[&1].plan.focus.is_none());

            // Start afresh to distinguish line of sight from the head turn rate.
            let (mut w, mut life, _) = pen(&[(7.5, Adult(Piglin))]);
            w.set(9, 110, 7, Block::Stone);
            life.time = 1;
            life.wildlife_step(&mut w, &players);
            let yaw = life.brains[&1].gaze(life.time).unwrap().0;
            assert!((yaw - 1.5 * std::f32::consts::PI).abs() < 0.03);
            reload(&mut life);
            for player in &mut players {
                player.hands = [None; 2];
            }
            life.time += 1;
            life.wildlife_step(&mut w, &players);
            assert!(life.brains[&1].gaze(life.time).is_none());
        }
    }
}

#[test]
fn wild_gold_attention_has_a_shorter_reach_for_hoglin_riders() {
    for (riding, distance, visibility, watches) in [
        (false, 14., 1., true),
        (false, 14.01, 1., false),
        (false, 8., 0.5, true),
        (false, 8.01, 0.5, false),
        (true, 7.5, 1., true),
        (true, 8.5, 1., false),
    ] {
        let (mut w, mut life, _) = if riding {
            pen(&[(1., Young(Piglin)), (1., Young(Hoglin))])
        } else {
            pen(&[(1., Adult(Piglin))])
        };
        for y in 109..=111 {
            w.set(15, y, 7, Block::Air);
        }
        if riding {
            life.jockeys.push(Jockey { rider: 1, mount: 2 });
            life.brains.get_mut(&1).unwrap().play = Some(jockeys::Play::Ride(10));
        }
        let mut player = holder(13, 1. + distance, 1, Stack::one(347));
        player.target_visibility = visibility;
        life.time = 1;
        life.wildlife_step(&mut w, &[player]);
        assert_eq!(life.in_jockey_pair(1), riding);
        assert_eq!(
            life.brains[&1].gaze(life.time).is_some(),
            watches,
            "riding={riding}, distance={distance}"
        );
    }
}

#[test]
fn held_gold_never_overrides_a_fight_a_retreat_or_a_barter() {
    for reason in ["attack", "retreat", "barter", "brute", "inactive"] {
        let kind = if reason == "brute" {
            PiglinBrute
        } else {
            Piglin
        };
        let (mut w, mut life, _) = pen(&[(6.5, Adult(kind))]);
        let mut player = holder(3, 10.5, 1, Stack::one(266));
        match reason {
            "attack" => {
                life.entities[0].kit = life.entities[0].kit.with_weapon(Weapon::GoldenSword);
                player.gold = false;
            }
            "retreat" => life.entity([4.5, 109., 7.5], Adult(Pigman), 20),
            "barter" => {
                let mut visitor = Explorer::default();
                visitor.pack.items.belt[0] = Some(Stack::one(266));
                assert!(life.offer_gold(&mut visitor, 0, 0));
            }
            "inactive" => player.active = false,
            _ => {}
        }
        life.time = 1;
        life.wildlife_step(&mut w, &[player]);
        let b = &life.brains[&1];
        assert!(b.gaze(life.time).is_none(), "{reason}");
        match reason {
            "attack" => assert_eq!(b.plan.focus, Some(Focus::Player(3))),
            "retreat" => assert_eq!(b.plan.goal, Goal::Flee),
            "barter" => assert!(b.inspecting_gold()),
            _ => {}
        }
    }
}

#[test]
fn initial_and_repeat_hunts_need_active_time_and_survive_restart() {
    let (mut w, mut l, mobs) = pen(&[(4.5, Adult(Piglin)), (10.5, Adult(Hoglin))]);
    assert!(
        serde_json::to_value(&l.brains[&1])
            .unwrap()
            .get("piglin")
            .is_none()
    );
    reload(&mut l);
    let first = delay(w.seed(), 1, 1);
    assert_eq!(first, 600);
    for t in 1..first {
        l.time = t.into();
        l.piglin_hunts(&mut w, &mobs);
        assert!(l.brains[&1].defend.is_none());
    }
    reload(&mut l);
    l.time += 5000;
    l.piglin_hunts(&mut w, &[]);
    assert_eq!(l.brains[&1].piglin.as_ref().unwrap().wait, Some(1));
    l.time += 1;
    l.piglin_hunts(&mut w, &mobs);
    reload(&mut l);
    assert_eq!(l.brains[&1].defend, Some((2, l.time + 600)));
    let next = l.brains[&1].piglin.as_ref().unwrap().wait.unwrap();
    assert!((600..=2400).contains(&next));
    for t in 1..=next {
        l.time += 1;
        l.piglin_hunts(&mut w, &mobs);
        assert_eq!(l.brains[&1].defend.unwrap().1 == l.time + 600, t == next);
    }
}

#[test]
fn visible_cooldown_vetoes_the_pack_both_orders_then_allies_choose_nearest_adult() {
    for backwards in [false, true] {
        let (mut w, mut l, mut mobs) = pen(&[
            (4.5, Adult(Piglin)),
            (6.5, Adult(Piglin)),
            (3., Young(Hoglin)),
            (13., Adult(Hoglin)),
            (9., Adult(Hoglin)),
            (7., Young(Piglin)),
            (11., Adult(PiglinBrute)),
        ]);
        if backwards {
            mobs.reverse();
        }
        wait(&mut l, 1, 1);
        wait(&mut l, 2, 2);
        l.piglin_hunts(&mut w, &mobs);
        assert!(l.brains.values().all(|b| b.defend.is_none()));
        reload(&mut l);
        l.time += 1;
        l.piglin_hunts(&mut w, &mobs);
        for (&id, b) in &l.brains {
            if matches!(id, 1 | 2) {
                assert_eq!(b.defend, Some((5, l.time + 600)));
                assert!((600..=2400).contains(&b.piglin.as_ref().unwrap().wait.unwrap()));
            } else {
                assert!(b.defend.is_none());
            }
        }
    }
}

#[test]
fn a_hidden_ally_can_receive_the_call_but_cannot_veto_or_select_hidden_prey() {
    let (mut w, mut l, mobs) = pen(&[
        (6.5, Adult(Piglin)),
        (3.5, Adult(Piglin)),
        (4., Adult(Hoglin)),
        (12., Adult(Hoglin)),
    ]);
    wait(&mut l, 1, 1);
    wait(&mut l, 2, 3);
    for y in 109..=112 {
        w.set(5, y, 7, Block::Stone);
    }
    l.piglin_hunts(&mut w, &mobs);
    for id in [1, 2] {
        assert_eq!(l.brains[&id].defend, Some((4, l.time + 600)));
    }
}

#[test]
fn bastion_residents_are_excluded_from_both_roles() {
    for id in [1, 2] {
        let (mut w, mut l, mobs) = pen(&[(4.5, Adult(Piglin)), (10.5, Adult(Hoglin))]);
        l.sentries.residents.insert(id);
        wait(&mut l, 1, 1);
        reload(&mut l);
        l.piglin_hunts(&mut w, &mobs);
        assert!(l.brains[&1].defend.is_none());
    }
}

#[test]
fn a_goring_only_scatters_visible_adults_when_outnumbered() {
    for (extra, scatter) in [
        (Adult(Hoglin), true),
        (Young(Hoglin), false),
        (Adult(PiglinBrute), false),
    ] {
        let (mut w, mut l, mobs) = pen(&[
            (4.5, Adult(Piglin)),
            (2.5, Adult(Piglin)),
            (6.5, Adult(Hoglin)),
            (8.5, Adult(Hoglin)),
            (10.5, extra),
            (12.5, Young(Piglin)),
        ]);
        let mut hit = recovery::WeaponImpact::default();
        l.resolve_strike(&w, 1, mobs[2].1, &mut hit);
        assert!(hit.piglin_gored);
        l.scatter_piglins(&mut w, 1, mobs[2].1);
        reload(&mut l);
        for id in [1, 2, 6] {
            let retreat = l.brains[&id].piglin.as_ref().and_then(|p| p.retreat);
            assert_eq!(matches!(retreat, Some((3, 100..=400))), scatter && id != 6);
        }
    }
}

#[test]
fn visible_nemeses_outrank_players_but_an_idle_repellent_does_not() {
    for weapon in [Weapon::Crossbow, Weapon::GoldenSword] {
        for nemesis in [false, true] {
            let (mut w, mut l, _) = pen(&[(4.5, Adult(Piglin))]);
            if nemesis {
                l.entity([11.5, 109., 7.5], Adult(WitherSkeleton), 20);
            }
            w.set(4, 109, 6, Block::SoulLantern);
            l.entities[0].kit = l.entities[0].kit.with_weapon(weapon);
            l.time = 1;
            l.wildlife_step(&mut w, &[Observer::at([4.5, 109., 10.5])]);
            let target = if nemesis {
                Focus::Creature(2)
            } else {
                Focus::Player(0)
            };
            assert_eq!(l.brains[&1].plan.focus, Some(target), "{weapon:?}");
        }
    }
}

#[test]
fn repellent_cache_rechecks_removed_blocks_and_vertical_bounds() {
    let (mut w, mut l, mobs) = pen(&[(4.5, Adult(Piglin))]);
    let me = mobs[0].1;
    for block in [Block::SoulLantern, Block::SoulTorch, Block::SoulFire] {
        let b = l.brains.get_mut(&1).unwrap();
        w.set(7, 113, 7, block);
        assert!(b.avoid_souls(&w, me).is_some());
        w.set(7, 113, 7, Block::Air);
        w.set(7, 114, 7, block);
        assert!(b.avoid_souls(&w, me).is_none());
        b.piglin = None;
    }
}

#[test]
fn peaceful_abandons_a_player_even_after_a_saved_alarm_and_never_fires() {
    for weapon in [Weapon::Crossbow, Weapon::GoldenSword, Weapon::GoldenSpear] {
        let (mut w, mut l, _) = pen(&[(4.5, Adult(Piglin))]);
        let feet = [4.5, 109., 10.5];
        l.entities[0].kit = l.entities[0].kit.with_weapon(weapon);
        l.tick(&mut w, &[feet]);
        assert_eq!(
            l.brains[&1].plan.focus,
            Some(Focus::Player(0)),
            "{weapon:?}"
        );
        l.brains.get_mut(&1).unwrap().anger_at(0, feet, l.time);
        l.rules.difficulty = Difficulty::Peaceful;
        reload(&mut l);
        for _ in 0..48 {
            l.tick(&mut w, &[feet]);
            let brain = &l.brains[&1];
            assert!(
                brain.alarm.is_none() && brain.plan.focus.is_none(),
                "{weapon:?}"
            );
            assert!(
                brain.barrage.is_none() && brain.pursuit.is_none(),
                "{weapon:?}"
            );
            assert!(
                !l.entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Missile { arrow: true, .. }))
            );
        }
    }
}
