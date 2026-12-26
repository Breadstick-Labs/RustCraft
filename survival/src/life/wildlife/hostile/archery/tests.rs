use super::*;
use Creature::{Bogged, CopperGolem, IronGolem, Parched, Skeleton, Stray, Turtle, Villager};
mod powder;
mod seam;

const WATCHER: Point = [27.5, 116., 8.5];

fn archer_arena(archer: Creature) -> (Life, World, u64) {
    seeded_arena(archer, 7)
}

fn seeded_arena(archer: Creature, seed: u64) -> (Life, World, u64) {
    let mut w = World::new(seed);
    for x in 0..=1 {
        w.install(
            rustcraft_voxel::ChunkPos { x, z: 0 },
            rustcraft_voxel::Column::empty_for(w.generator()),
        );
    }
    for x in 0..32 {
        for z in 0..16 {
            w.set(x, 115, z, Block::Stone);
        }
    }
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    l.rules.difficulty = Difficulty::Hard;
    l.set_world_time(15_000);
    l.entity([4.5, 116., 8.5], Body::Creature(archer), archer.max_hp());
    let shooter = l.next_id;
    (l, w, shooter)
}

fn encounter(archer: Creature, target: Body, range: f32) -> (Life, World, u64, u64) {
    let (mut l, w, shooter) = archer_arena(archer);
    l.entity([4.5 + range, 116., 8.5], target, 20);
    let other = l.next_id;
    (l, w, shooter, other)
}

#[test]
fn idle_archers_wait_for_a_stroll_and_keep_the_route_between_decisions() {
    // A stroll roll on 4 is off the goal schedule. Rolls on 1 and 5 count.
    for (seed, start) in [(121, None), (124, Some(1)), (120, Some(5))] {
        let (mut l, mut w, id) = seeded_arena(Skeleton, seed);
        let mut destination = None;
        for tick in 1..=10 {
            let before = l.entities[0].at;
            if matches!(tick, 5 | 6) {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
            l.tick(&mut w, &[WATCHER]);
            let plan = l.brains[&id].plan;
            assert!(plan.focus.is_none());
            if start.is_some_and(|t| tick >= t) {
                assert_eq!(plan.goal, Goal::Roam);
                assert_eq!(
                    plan.destination,
                    *destination.get_or_insert(plan.destination)
                );
                let step = dist(l.entities[0].at, before).sqrt();
                assert!((0.137..0.139).contains(&step));
            } else {
                assert_eq!(plan.goal, Goal::Rest);
                assert_eq!(l.entities[0].at, before);
            }
        }
    }
}

#[test]
fn a_running_player_draws_the_last_sidestep_into_pursuit() {
    for kind in [Skeleton, Stray, Bogged, Parched] {
        let (mut l, mut w, id) = seeded_arena(kind, 11241);
        l.rules.difficulty = Difficulty::Normal;
        for t in 1_i32..=81 {
            let player = [14.5 + (t - 40).max(0) as f32 * 0.22, 116., 8.5];
            if matches!(t, 68 | 69 | 81) {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
            let before = l.entities[0].at;
            l.tick(&mut w, &[player]);
            let brain = &l.brains[&id];
            let after = l.entities[0].at;
            if t == 67 {
                assert_eq!(brain.plan.goal, Goal::Skirmish);
            }
            if t >= 68 {
                assert!((225.0..=256.0).contains(&dist(before, player)));
                assert_eq!(brain.plan.goal, Goal::Pursue);
                assert_eq!(brain.plan.focus, Some(Focus::Player(0)));
                assert!(dist(before, after).sqrt() <= 0.251);
            }
            if t == 68 || t == 69 {
                assert!(before[2] - after[2] > 0.12);
                assert!(after[0] - before[0] > if t == 68 { 0.12 } else { 0.17 });
            }
            let repeat = t == 81 && matches!(kind, Skeleton | Stray);
            assert_eq!(
                brain.release.is_some_and(|(tick, _)| tick == l.time),
                t == 21 || repeat
            );
        }
    }
}

fn running_archer(kind: Creature) -> (Life, World, u64) {
    let (mut l, mut w, id) = seeded_arena(kind, 11241);
    l.rules.difficulty = Difficulty::Normal;
    for t in 1..=50 {
        l.tick(&mut w, &[[14.5 + t as f32 * 0.22, 116., 8.5]]);
    }
    let brain = &l.brains[&id];
    assert_eq!(brain.plan.goal, Goal::Pursue);
    assert!(brain.bow.as_ref().unwrap().stride.is_some());
    (l, w, id)
}

#[test]
fn an_archer_keeps_moving_after_losing_a_running_player() {
    let (mut l, mut w, id) = running_archer(Skeleton);
    for t in 51..=55 {
        let before = l.entities[0].at;
        if t == 53 {
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        }
        l.tick(&mut w, &[WATCHER]);
        let brain = &l.brains[&id];
        assert_eq!(brain.plan.goal, Goal::Investigate);
        assert!(brain.plan.focus.is_none() && brain.bow.is_none() && brain.release.is_none());
        assert_eq!(brain.archer_walk.as_ref().unwrap().last, [25.5, 116., 8.5]);
        assert_eq!(brain.plan.until, 167);
        let step = dist(before, l.entities[0].at).sqrt();
        assert!((0.15..=0.251).contains(&step), "{t} {step}");
    }
}

#[test]
fn lost_archer_walks_drop_momentum_on_interruption_or_an_older_save() {
    for mode in ["legacy", "departed", "dead", "creative", "paused", "wall"] {
        let (mut l, mut w, id) = running_archer(Skeleton);
        l.tick(&mut w, &[WATCHER]);
        let last = l.brains[&id].archer_walk.as_ref().unwrap().last;
        let mut a = Explorer::default();
        let mut p = Player::new(11241);
        p.feet = WATCHER;
        match mode {
            "legacy" => {
                let brain = l.brains.get_mut(&id).unwrap();
                brain.plan.destination = last;
                brain.plan.speed = WALK_SPEED;
                brain.archer_walk = None;
                let saved = serde_json::to_value(&l).unwrap();
                assert!(saved.pointer("/brains/1/archer_walk").is_none());
                l = serde_json::from_value(saved).unwrap();
            }
            "departed" => a.owner = 42,
            "dead" => a.vitals.health = 0,
            "creative" => a.mode = crate::progress::Mode::Creative,
            "paused" => l.time += 1,
            "wall" => {
                for z in 0..16 {
                    w.set(16, 117, z, Block::Stone);
                }
            }
            _ => unreachable!(),
        }
        l.tick_players(&mut w, [(&a, &p)]);
        let brain = &l.brains[&id];
        assert!(brain.archer_walk.is_none() && brain.bow.is_none());
        if mode == "wall" {
            assert_ne!(brain.plan.goal, Goal::Investigate);
            continue;
        }
        assert_eq!(brain.plan.goal, Goal::Investigate);
        assert_eq!(brain.plan.destination, last);
        assert_eq!(brain.plan.speed, WALK_SPEED);
        let near = [16., 116., 8.5];
        l.alarm(id, 0, near);
        l.tick(&mut w, &[near]);
        let brain = &l.brains[&id];
        assert_eq!(brain.plan.goal, Goal::Pursue);
        assert_eq!(brain.next_attack, 61);
    }
}

#[test]
fn an_interrupted_step_cannot_resume_an_archers_strafe() {
    for shift in [0., 2.] {
        let (mut l, mut w, id) = running_archer(Skeleton);
        let mut at = l.entities[0].at;
        l.tick(&mut w, &[WATCHER]);
        at[2] += shift;
        l.entities[0].at = at;
        let near = [16., 116., 8.5];
        l.alarm(id, 0, near);
        l.tick(&mut w, &[near]);
        let brain = &l.brains[&id];
        assert_eq!(brain.plan.focus, Some(Focus::Player(0)));
        assert_eq!(brain.plan.goal, Goal::Pursue);
        assert!(brain.archer_walk.is_none());
        assert_eq!(brain.next_attack, 61);
    }
}

#[test]
fn only_the_same_runner_resumes_the_remaining_archer_cooldown() {
    for kind in [Skeleton, Stray, Bogged, Parched] {
        for owner in [0, 42] {
            let (mut l, mut w, id) = running_archer(kind);
            let deadline = l.brains[&id].next_attack;
            assert_eq!(
                deadline,
                if matches!(kind, Skeleton | Stray) {
                    61
                } else {
                    91
                }
            );
            for _ in 51..=56 {
                l.tick(&mut w, &[WATCHER]);
            }
            let a = Explorer {
                owner,
                ..Default::default()
            };
            let mut p = Player::new(11241);
            p.feet = [16., 116., 8.5];
            l.alarm(id, owner, p.feet);
            let draw = deadline + if owner == 0 { 6 } else { 0 };
            for t in 57..=draw + 20 {
                if t == 57 || t == draw || t == draw + 20 {
                    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                }
                l.tick_players(&mut w, [(&a, &p)]);
                let brain = &l.brains[&id];
                assert_eq!(brain.plan.focus, Some(Focus::Player(owner)));
                if t == 57 {
                    assert_eq!(brain.next_attack, draw);
                    assert_eq!(brain.plan.goal == Goal::Skirmish, owner == 0);
                }
                let bow = brain.bow.as_ref().unwrap();
                assert_eq!(bow.draw.is_some(), (draw..draw + 20).contains(&t));
                assert_eq!(brain.release.is_some(), t == draw + 20);
            }
        }
    }
}

#[test]
fn losing_a_runner_on_release_requires_twenty_fresh_ticks_after_return() {
    let (mut l, mut w, id) = seeded_arena(Skeleton, 11241);
    l.rules.difficulty = Difficulty::Normal;
    for t in 1_i32..=80 {
        let x = 14.5 + (t - 40).max(0) as f32 * 0.22;
        l.tick(&mut w, &[[x, 116., 8.5]]);
    }
    assert_eq!(l.brains[&id].bow.as_ref().unwrap().draw, Some(19));
    l.tick(&mut w, &[WATCHER]);
    let brain = &l.brains[&id];
    assert!(brain.bow.is_none() && brain.release.is_none() && brain.archer_walk.is_some());
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    let near = [20., 116., 8.5];
    l.alarm(id, 0, near);
    for t in 82..=103 {
        if t >= 102 {
            let block = if t == 102 { Block::Stone } else { Block::Air };
            for z in 0..16 {
                w.set(15, 117, z, block);
            }
        }
        l.tick(&mut w, &[near]);
        let brain = &l.brains[&id];
        assert_eq!(brain.plan.focus, Some(Focus::Player(0)));
        assert_eq!(brain.release.is_some(), t == 103);
        let charge = brain.bow.as_ref().unwrap().draw;
        assert_eq!(charge, (t <= 102).then_some(t - 82));
    }
}

#[test]
fn cover_and_replacement_interrupt_an_archers_running_shot() {
    for replace in [false, true] {
        let (mut l, mut w, id) = seeded_arena(Skeleton, 11241);
        l.rules.difficulty = Difficulty::Normal;
        for t in 1_i32..=80 {
            let x = 14.5 + (t - 40).max(0) as f32 * 0.22;
            l.tick(&mut w, &[[x, 116., 8.5]]);
        }
        let bow = l.brains[&id].bow.as_ref().unwrap();
        assert_eq!(bow.draw, Some(19));
        assert!(bow.stride.is_some());
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        let owner = if replace { 42 } else { 0 };
        let a = Explorer {
            owner,
            ..Default::default()
        };
        let mut p = Player::new(11241);
        p.feet = [23.52, 116., 8.5];
        if replace {
            l.alarm(id, owner, p.feet);
        } else {
            for z in 5..=9 {
                w.set(14, 117, z, Block::Stone);
            }
        }
        for delay in 0..=if replace { 20 } else { 1 } {
            if !replace && delay == 1 {
                for z in 5..=9 {
                    w.set(14, 117, z, Block::Air);
                }
            }
            l.tick_players(&mut w, [(&a, &p)]);
            let brain = &l.brains[&id];
            assert_eq!(brain.plan.focus, Some(Focus::Player(owner)));
            let bow = brain.bow.as_ref().unwrap();
            if delay == 0 {
                assert!(bow.stride.is_none());
                assert_eq!(bow.draw, Some(if replace { 0 } else { DRAW }));
            }
            assert_eq!(
                brain.release.is_some(),
                delay == if replace { 20 } else { 1 }
            );
        }
    }
}

#[test]
fn archers_keep_aim_but_strafe_only_within_loaded_columns() {
    for (distance, forward) in [(4., -1.), (10., 1.)] {
        for (margin, loaded, slow, scale) in [
            (0.31, false, false, 0.),
            (0.31, true, false, 1.),
            (0.39, false, false, 1.),
            (0.33, false, true, 0.25),
        ] {
            let (mut l, mut w, id) = seeded_arena(Skeleton, 11241);
            if loaded {
                w.install(
                    rustcraft_voxel::ChunkPos { x: 0, z: 1 },
                    rustcraft_voxel::Column::empty_for(w.generator()),
                );
            }
            if slow {
                w.set(4, 116, 15, Block::Cobweb);
            }
            let count = w.loaded_positions().count();
            let origin = [4.5, 116., 16. - margin];
            let player = [4.5 + distance, 116., origin[2]];
            for t in 1..=21 {
                // Isolate one diagonal stride, including on the release tick.
                l.entities[0].at = origin;
                if t == 20 {
                    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                }
                // Ambient weather also reads adjacent columns. Count only navigation.
                l.time += 1;
                l.wildlife_step(&mut w, &[Observer::at(player)]);
                assert_eq!(w.loaded_positions().count(), count, "tick {t}");
                if t >= 20 {
                    let brain = &l.brains[&id];
                    assert_eq!(brain.plan.goal, Goal::Skirmish);
                    assert_eq!(brain.plan.focus, Some(Focus::Player(0)));
                    assert_eq!(brain.release.is_some(), t == 21);
                    let step = STRAFE_SPEED * scale / 2_f32.sqrt();
                    let at = l.entities[0].at;
                    assert!((at[0] - origin[0] - step * forward).abs() < 0.0001);
                    assert!((at[2] - origin[2] - step).abs() < 0.0001);
                }
            }
        }
    }
}

#[test]
fn an_archers_sidestep_requires_a_loaded_level_landing() {
    let (_, mut w, _) = archer_arena(Skeleton);
    let count = w.loaded_positions().count();
    for (z, wall, legal) in [
        (1.4, Block::Air, true),
        (0.4, Block::Air, false),
        (1.4, Block::Stone, false),
    ] {
        w.set(5, 116, 0, wall);
        let me = Mob::unowned(Skeleton, [5.5, 116., z], false);
        let mut stride = Stride::strafe([5.43, 116., z + 0.07], true);
        assert_eq!(stride.follow(&mut w, me, [21., 116., z]).is_some(), legal);
        assert_eq!(w.loaded_positions().count(), count);
    }
}

#[test]
fn a_lost_player_leaves_only_a_bounded_walk_to_the_last_visible_point() {
    let last = [14.5, 116., 8.5];
    for pinned in [false, true] {
        let (mut l, mut w, id) = archer_arena(Skeleton);
        for _ in 1..=12 {
            l.tick(&mut w, &[last]);
        }
        assert_eq!(l.brains[&id].plan.goal, Goal::Pursue);
        let origin = l.entities[0].at;
        let columns = w.loaded_positions().count();
        for t in 0..=116 {
            if pinned {
                l.entities[0].at = origin;
            }
            if matches!(t, 0 | 5 | 115) {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
            let before = l.entities[0].at;
            let z = if t % 2 == 0 { 3.5 } else { 12.5 };
            // Isolate the route's column reads from ambient world updates.
            l.time += 1;
            l.wildlife_step(&mut w, &[Observer::at([30.5, 116., z])]);
            let brain = &l.brains[&id];
            assert!(brain.plan.focus.is_none() && brain.bow.is_none() && brain.release.is_none());
            assert_eq!(w.loaded_positions().count(), columns);
            let done = t == 116 || dist(before, last) <= 0.75 * 0.75;
            assert_eq!(brain.plan.goal == Goal::Investigate, !done, "{pinned} {t}");
            if done {
                assert_eq!(t == 116, pinned);
                break;
            }
            assert_eq!(brain.plan.destination, last);
            assert_eq!(l.entities[0].at[2], last[2]);
            assert!((0.137..0.139).contains(&(l.entities[0].at[0] - before[0])));
        }
    }
}

#[test]
fn a_strafe_hidden_target_or_invalid_owner_leaves_no_walk_on_range_loss() {
    for mode in ["strafe", "hidden", "departed", "creative", "dead", "cover"] {
        let (mut l, mut w, id) = archer_arena(Skeleton);
        let mut a = Explorer {
            owner: 41,
            ..Default::default()
        };
        let mut p = Player::new(7);
        p.feet = [14.5, 116., 8.5];
        for t in 1..=if mode == "strafe" { 22 } else { 12 } {
            if t == 12 && mode == "hidden" {
                w.set(9, 117, 8, Block::Stone);
            }
            l.tick_players(&mut w, [(&a, &p)]);
        }
        let plan = l.brains[&id].plan;
        assert_eq!(plan.focus, Some(Focus::Player(41)));
        assert_eq!(plan.goal == Goal::Skirmish, mode == "strafe");
        p.feet = WATCHER;
        match mode {
            "departed" => a.owner = 42,
            "creative" => a.mode = crate::progress::Mode::Creative,
            "dead" => a.vitals.health = 0,
            "hidden" => {
                w.set(9, 117, 8, Block::Air);
            }
            "cover" => {
                l.tick_players(&mut w, [(&a, &p)]);
                assert_eq!(l.brains[&id].plan.goal, Goal::Investigate);
                w.set(9, 117, 8, Block::Stone);
            }
            _ => {}
        }
        l.tick_players(&mut w, [(&a, &p)]);
        let brain = &l.brains[&id];
        assert_ne!(brain.plan.goal, Goal::Investigate, "{mode}");
        assert!(brain.plan.focus.is_none() && brain.bow.is_none(), "{mode}");
    }
}

#[test]
fn switching_to_a_bow_drops_a_hidden_melee_target_even_after_reload() {
    let (mut l, mut w, id) = archer_arena(Skeleton);
    l.entities[0].kit = l.entities[0].kit.with_weapon(Weapon::IronSword);
    for t in 1..=12 {
        if t == 12 {
            w.set(9, 117, 8, Block::Stone);
        }
        l.tick(&mut w, &[[14.5, 116., 8.5]]);
    }
    let old = l.brains[&id].plan;
    assert_eq!(old.goal, Goal::Investigate);
    assert_eq!(old.until, u64::MAX);
    w.set(9, 117, 8, Block::Air);
    l.entities[0].kit = l.entities[0].kit.with_weapon(Weapon::Bow);
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    l.tick(&mut w, &[WATCHER]);
    assert_ne!(l.brains[&id].plan.goal, Goal::Investigate);
    assert!(l.brains[&id].bow.is_none());
}

#[test]
fn a_new_attacker_interrupts_the_walk_and_starts_a_fresh_draw() {
    let (mut l, mut w, id) = archer_arena(Skeleton);
    for _ in 1..=12 {
        l.tick(&mut w, &[[14.5, 116., 8.5]]);
    }
    l.tick(&mut w, &[WATCHER]);
    assert_eq!(l.brains[&id].plan.goal, Goal::Investigate);
    let a = Explorer {
        owner: 42,
        ..Default::default()
    };
    let mut p = Player::new(7);
    p.feet = [6.5, 116., 13.5];
    l.alarm(id, a.owner, p.feet);
    for t in 0..=20 {
        l.tick_players(&mut w, [(&a, &p)]);
        let brain = &l.brains[&id];
        assert_eq!(brain.plan.focus, Some(Focus::Player(a.owner)));
        assert_eq!(brain.release.is_some(), t == 20);
    }
}

#[test]
fn overlapping_archers_open_space_without_delaying_the_first_arrow() {
    for kind in [Skeleton, Stray, Bogged, Parched] {
        for gap in [0., 0.0001, -0.0001, 0.01, 0.05, 0.25] {
            let (mut l, mut w, id) = archer_arena(kind);
            let origin = l.entities[0].at;
            let player = [origin[0] + gap, origin[1], origin[2]];
            for tick in 1..=40 {
                if tick <= 3 {
                    l.entities[0].at = origin;
                }
                if matches!(tick, 22 | 23) {
                    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                }
                l.tick(&mut w, &[player]);
                let brain = &l.brains[&id];
                let at = l.entities[0].at;
                if (3..22).contains(&tick) {
                    assert_eq!(at, origin);
                }
                if tick == 22 {
                    assert_eq!(brain.plan.goal, Goal::Skirmish);
                    assert!(dist(at, player) > gap * gap, "{kind:?} gap {gap}");
                }
                assert_eq!(brain.release.is_some_and(|(t, _)| t == l.time), tick == 23);
            }
            assert!(dist(l.entities[0].at, player) > 1.);
        }
    }
}

#[test]
fn bow_spacing_and_release_have_different_boundaries() {
    for (range, closing, retreat) in [
        (3.999, false, true),
        (4., false, true),
        (4.001, false, true),
        (7.499, false, true),
        (7.5, false, false),
        (7.501, false, false),
        (15., false, false),
        (15.001, true, false),
        (16., true, false),
        (16.001, true, false),
    ] {
        let (mut l, mut w, id) = archer_arena(Skeleton);
        let origin = l.entities[0].at;
        for tick in 1..=23 {
            l.entities[0].at = origin;
            l.tick(&mut w, &[[4.5 + range, 116., 8.5]]);
            let brain = &l.brains[&id];
            if tick == 22 && range <= 16. {
                assert_eq!(brain.plan.goal == Goal::Pursue, closing);
                assert_eq!(l.entities[0].at[0] < origin[0], retreat);
                assert_eq!(l.entities[0].at[2] == origin[2], closing);
                if !closing {
                    let step = dist(l.entities[0].at, origin).sqrt();
                    assert!((0.095..0.098).contains(&step));
                }
            }
            assert_eq!(brain.release.is_some(), tick == 23 && range <= 16.);
        }
    }
}

#[test]
fn bow_side_changes_count_only_continuous_strafing() {
    // These rolls change direction on both 42 and 62 if eligible.
    for outside in [0..0, 1..42, 28..42] {
        let (mut l, mut w, id) = archer_arena(Skeleton);
        for tick in 1..=63 {
            l.entities[0].at = [4.5, 116., 8.5];
            let range = if outside.contains(&tick) { 15.01 } else { 10. };
            if matches!(tick, 42 | 62) {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
            l.tick(&mut w, &[[4.5 + range, 116., 8.5]]);
            let brain = &l.brains[&id];
            if tick >= 22 {
                let strafe = !outside.contains(&tick);
                assert_eq!(brain.plan.goal == Goal::Skirmish, strafe);
                if strafe {
                    let turned = if outside.is_empty() {
                        (42..62).contains(&tick)
                    } else {
                        tick >= 62
                    };
                    assert_eq!(l.entities[0].at[2] < 8.5, turned, "{outside:?} {tick}");
                }
            }
            assert_eq!(
                brain.release.is_some_and(|(t, _)| t == l.time),
                matches!(tick, 23 | 63)
            );
        }
    }
}

#[test]
fn retreat_persists_in_the_middle_band_until_the_outer_threshold() {
    for (range, retreat) in [(7.5, true), (12.99, true), (12.991, false)] {
        let (mut l, mut w, id) = archer_arena(Skeleton);
        for tick in 1..=27 {
            l.entities[0].at = [4.5, 116., 8.5];
            let d = if tick < 27 { 5. } else { range };
            l.tick(&mut w, &[[4.5 + d, 116., 8.5]]);
        }
        assert_eq!(l.brains[&id].plan.goal, Goal::Skirmish);
        assert_eq!(l.entities[0].at[0] < 4.5, retreat);
    }
}

#[test]
fn bow_users_draw_and_fire_at_an_unprovoked_iron_golem() {
    for kind in [Skeleton, Stray, Bogged, Parched] {
        let (mut l, mut w, id, golem) = encounter(kind, Body::Creature(IronGolem), 16.);
        for tick in 1..=23 {
            if tick <= 3 {
                l.entities[0].at = [4.5, 116., 8.5];
                l.entities[1].at = [20.5, 116., 8.5];
            }
            l.tick(&mut w, &[WATCHER]);
            let brain = &l.brains[&id];
            assert_eq!(
                brain.plan.focus,
                (tick >= 3).then_some(Focus::Creature(golem)),
                "{kind:?} tick {tick}"
            );
            assert_eq!(brain.release.is_some(), tick == 23);
        }
        assert!(
            l.arrow_flights
                .values()
                .any(|f| f.source == Some((id, kind)))
        );
        for _ in 0..10 {
            l.tick(&mut w, &[WATCHER]);
        }
        assert!(l.entities.iter().any(|e| e.id == golem && e.health < 20));
    }
}

#[test]
fn archers_respect_sight_range_and_species_when_choosing_creatures() {
    for (body, range, cover, expected) in [
        (Body::Creature(IronGolem), 16.01, Block::Air, false),
        (Body::Creature(IronGolem), 10., Block::Stone, false),
        (Body::Creature(CopperGolem), 10., Block::Air, false),
        (Body::Creature(Villager), 10., Block::Air, false),
        (Body::Creature(Turtle), 10., Block::Air, false),
        (Body::Young(Turtle), 16., Block::Air, true),
        (Body::Young(Turtle), 10., Block::Water, false),
    ] {
        let (mut l, mut w, id, other) = encounter(Skeleton, body, range);
        if cover == Block::Stone {
            for y in 116..=119 {
                w.set(9, y, 8, cover);
            }
        } else if cover == Block::Water {
            w.set(14, 116, 8, cover);
        }
        // Keep the original range through both creature scans.
        for _ in 0..9 {
            l.entities[0].at = [4.5, 116., 8.5];
            l.entities[1].at = [4.5 + range, 116., 8.5];
            l.tick(&mut w, &[WATCHER]);
        }
        assert_eq!(
            l.brains[&id].plan.focus,
            expected.then_some(Focus::Creature(other)),
            "{body:?} range {range} cover {cover:?}"
        );
    }
}

#[test]
fn a_visible_player_has_priority_over_a_nearer_iron_golem() {
    let (mut l, mut w, id, _) = encounter(Skeleton, Body::Creature(IronGolem), 6.);
    // Both scans succeed on tick three in this world.
    for _ in 0..3 {
        l.tick(&mut w, &[[16.5, 116., 3.5]]);
    }
    assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(0)));
}

#[test]
fn separate_scans_keep_equal_priority_targets_and_restart_a_draw_for_a_player() {
    for late_player in [false, true] {
        let (mut l, mut w, id, golem) = encounter(Skeleton, Body::Creature(IronGolem), 9.);
        l.entity([4.5, 116., 4.5], Body::Young(Turtle), 20);
        for tick in 1..=37 {
            l.entities[0].at = [4.5, 116., 8.5];
            l.entities[1].at = [13.5, 116., 8.5];
            l.entities[2].at = [4.5, 116., 4.5];
            let player = if late_player && tick >= 4 {
                [16.5, 116., 4.5]
            } else {
                WATCHER
            };
            l.tick(&mut w, &[player]);
            // Golem scan on 3, nearer turtle on 9, player on 17.
            let expected = match tick {
                1..=2 => None,
                17.. if late_player => Some(Focus::Player(0)),
                _ => Some(Focus::Creature(golem)),
            };
            let brain = &l.brains[&id];
            assert_eq!(brain.plan.focus, expected, "tick {tick}");
            assert_eq!(
                brain.release.is_some_and(|(t, _)| t == l.time),
                tick == if late_player { 37 } else { 23 }
            );
        }
    }
}

#[test]
fn an_archer_flees_a_visible_wolf_at_exactly_six_blocks() {
    for (range, flee) in [(5.99, true), (6., true), (6.01, false)] {
        let (mut l, mut w, id, _) = encounter(Skeleton, Body::Creature(Creature::Wolf), range);
        l.tick(&mut w, &[WATCHER]);
        assert_eq!(l.brains[&id].plan.goal == Goal::Flee, flee, "{range}");
    }
}

#[test]
fn a_bitten_archer_flees_then_returns_fire_at_the_wolf_after_reload() {
    for kind in [Skeleton, Stray, Bogged, Parched] {
        let (mut l, mut w, id, wolf) = encounter(kind, Body::Creature(Creature::Wolf), 1.);
        l.tick(&mut w, &[WATCHER]);
        assert!(l.entities[0].health < kind.max_hp());
        assert_eq!(l.brains[&id].plan.goal, Goal::Flee);
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        for tick in 1..=24 {
            l.entities[0].at = [4.5, 116., 8.5];
            l.entities[1].at = [if tick <= 3 { 7.5 } else { 13.5 }, 116., 8.5];
            l.tick(&mut w, &[[4.5, 116., 1.5]]);
            let brain = &l.brains[&id];
            if tick <= 3 {
                assert_eq!(brain.plan.goal, Goal::Flee);
                assert!(brain.bow.is_none());
            } else {
                assert_eq!(brain.plan.focus, Some(Focus::Creature(wolf)), "{kind:?}");
            }
            assert_eq!(brain.release.is_some(), tick == 24);
        }
    }
}

#[test]
fn a_wolf_must_bite_and_be_visible_in_range_to_draw_return_fire() {
    for (bite, range, cover) in [(false, 9., false), (true, 16.01, false), (true, 9., true)] {
        let (mut l, mut w, id, _) = encounter(
            Skeleton,
            Body::Creature(Creature::Wolf),
            if bite { 1. } else { 3. },
        );
        l.tick(&mut w, &[WATCHER]);
        assert_eq!(l.entities[0].health < Skeleton.max_hp(), bite);
        if cover {
            for y in 116..=119 {
                w.set(9, y, 8, Block::Stone);
            }
        }
        for _ in 0..30 {
            l.entities[0].at = [4.5, 116., 8.5];
            l.entities[1].at = [4.5 + range, 116., 8.5];
            l.tick(&mut w, &[WATCHER]);
            assert!(l.brains[&id].bow.is_none());
            assert!(l.brains[&id].release.is_none());
        }
    }
}
