use super::*;
use rustcraft_voxel::{ChunkPos, Column};

const HERE: Point = [0.5, 116., 0.5];

fn plain() -> World {
    let mut w = World::new(710);
    for x in -4..4 {
        for z in -4..4 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    for x in -53..=53 {
        for z in -53..=53 {
            w.set(x, 115, z, Block::Stone);
        }
    }
    w
}

fn due(day: u64, difficulty: Difficulty) -> Life {
    let mut l = Life::default();
    l.rules.difficulty = difficulty;
    l.rules.spawn_animals = false;
    l.time = 200;
    l.set_world_time(day - 1);
    l
}

fn party(l: &Life) -> Vec<&Entity> {
    l.entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Pillager)))
        .collect()
}

#[test]
fn only_offsite_captains_guide_their_patrol_between_encounters() {
    let mut w = plain();
    let columns = w.loaded_count();
    let mut l = due(126000, Difficulty::Hard);
    l.tick(&mut w, &[HERE]);
    let group: Vec<_> = party(&l).iter().map(|e| e.id).collect();
    let lead = group[0];
    let from = party(&l)[0].at;
    l.spawn_creature([from[0], from[1], from[2] + 3.], Pillager);
    l.entities.last_mut().unwrap().lead_patrol();
    let sentry = l.next_id;
    for _ in 0..3 {
        l.tick(&mut w, &[HERE]);
    }
    for &id in &group {
        assert_eq!(l.brains[&id].plan.goal, Goal::Follow);
    }
    assert_ne!(l.brains[&sentry].plan.goal, Goal::Follow);
    let mut checkpoint: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    for _ in 0..37 {
        l.tick(&mut w, &[HERE]);
        checkpoint.tick(&mut w, &[HERE]);
        let positions = |run: &Life| party(run).iter().map(|e| (e.id, e.at)).collect::<Vec<_>>();
        assert_eq!(positions(&l), positions(&checkpoint));
    }
    assert_eq!(l.brains[&lead].plan.goal, Goal::Follow);
    let moved = dist(from, party(&l)[0].at).sqrt();
    assert!((3.7..3.9).contains(&moved), "{moved}");
    assert_eq!(columns, w.loaded_count());
}

fn pair(offset: f32) -> Life {
    let mut l = due(126000, Difficulty::Hard);
    l.rules.spawn_monsters = false;
    for (at, lead) in [(HERE, true), ([0.5 + offset, 116., 2.5], false)] {
        l.spawn_creature(at, Pillager);
        l.enlist(at, 0, lead);
        l.wild_since.insert(l.next_id, l.time);
        if lead {
            l.entities.last_mut().unwrap().lead_patrol();
            l.rally(l.next_id, [110, 116, 0]);
        }
    }
    l
}

const FAR: Point = [-35.5, 116., 0.5];

#[test]
fn share_only_the_local_leg_at_a_decision_then_keep_walking_until_arrival() {
    let mut w = plain();
    let mut l = pair(-2.);
    let (leader, follower) = (l.entities[0].id, l.entities[1].id);
    l.tick(&mut w, &[FAR]);
    let first = l.brains[&leader].plan;
    assert_eq!(cell(first.destination), [10, 116, 3]);
    assert_eq!(l.brains[&follower].plan.goal, Goal::Rest);
    l.tick(&mut w, &[FAR]);
    let leg = l.brains[&follower].plan;
    assert_eq!(cell(leg.destination), [7, 116, 6]);
    assert!(leg.speed > first.speed);
    for _ in 2..110 {
        l.tick(&mut w, &[FAR]);
    }
    assert!(l.entities[0].at[0] > 10.);
    assert!(l.brains[&leader].plan.destination[0] > 18.);
    assert!(l.entities[1].at[0] > 8.);
    assert_ne!(l.brains[&follower].plan.destination, leg.destination);
    for (offset, active) in [(16.599, true), (16.601, false)] {
        let mut edge = pair(offset);
        edge.tick(&mut w, &[FAR]);
        assert_eq!(edge.brains[&leader].patrol.is_some(), active);
        assert_eq!(edge.brains[&follower].patrol.is_some(), active);
    }
    for (d, reroll) in [(9, true), (10, false)] {
        let mut edge = pair(-2.);
        edge.rally(leader, [d, 116, 0]);
        edge.tick(&mut w, &[FAR]);
        assert_eq!(edge.brains[&leader].plan.goal == Goal::Rest, reroll);
    }
}

#[test]
fn watch_first_then_pursue_an_approach_and_resume_while_visible_to_a_bystander() {
    let mut w = plain();
    let mut l = pair(-2.);
    let lead = l.entities[0].id;
    let watch = [0.5, 116., -9.51];
    let close = [0.5, 116., -9.5];
    for _ in 0..30 {
        l.tick(&mut w, &[watch]);
    }
    assert_eq!(l.entities[0].at, HERE);
    assert_eq!(l.brains[&lead].plan.speed, 0.);
    assert!(l.brains[&lead].plan.focus.is_some());
    l.tick(&mut w, &[close]);
    assert!(l.entities[0].at[2] < HERE[2]);
    l.tick(&mut w, &[[0.5, 116., -15.5]]);
    assert!(l.brains[&lead].plan.speed > 0.);
    l.tick(&mut w, &[FAR]);
    assert_eq!(l.brains[&lead].plan.goal, Goal::Follow);
}

#[test]
fn a_patrols_watch_is_not_time_spent_aiming() {
    let mut l = pair(3.);
    let mut w = plain();
    let lead = l.entities[0].id;
    for _ in 0..10 {
        l.tick(&mut w, &[[0.5, 116., -10.5]]);
        assert_eq!(l.brains[&lead].plan.speed, 0.);
    }
    for t in 1..=5 {
        l.tick(&mut w, &[[0.5, 116., -5.5]]);
        let view = l.visible(HERE);
        let lead = view.iter().find(|e| e.id == lead).unwrap();
        assert_eq!(lead.mob_signal() == MobSignal::Draw(0), t == 5);
    }
}

#[test]
fn a_crossfire_hit_wounds_the_captain_without_turning_the_patrol_on_itself() {
    let mut w = plain();
    let columns = w.loaded_count();
    let mut l = due(126000, Difficulty::Hard);
    let a = Explorer {
        owner: 55,
        ..Default::default()
    };
    let mut b = Explorer {
        owner: 23,
        ..Default::default()
    };
    let (mut p, mut q) = (Player::in_world(&w), Player::in_world(&w));
    p.relocate(HERE);
    q.relocate([1.5, 116., 1.5]);
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    l.rules.spawn_monsters = false;
    let group = party(&l);
    assert_eq!(group.len(), 4);
    let captain = group.iter().find(|e| e.patrol_captain()).unwrap();
    let [x, y, z] = captain.at;
    let (id, health) = (captain.id, captain.health);
    p.relocate([x - 6., y, z]);
    b.mode = crate::progress::Mode::Creative;
    let mut wounded = false;
    let mut resumed = false;
    for _ in 1..=150 {
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        for e in party(&l) {
            let brain = &l.brains[&e.id];
            assert!(brain.defend.is_none());
            assert_eq!(brain.plan.focus, Some(brain::Focus::Player(a.owner)));
        }
        if !wounded && party(&l).iter().any(|e| e.id == id && e.health < health) {
            wounded = true;
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        } else if wounded {
            resumed |= l
                .visible(p.feet)
                .iter()
                .any(|e| e.id == id && e.mob_signal() == MobSignal::Strike(0));
        }
    }
    assert!(wounded && resumed);
    assert_eq!(columns, w.loaded_count());
}

#[test]
fn a_bow_hit_beyond_ten_alerts_only_patrollers_watching_the_attacker() {
    for (hit, split) in [(true, false), (true, true), (false, false)] {
        let mut w = plain();
        let columns = w.loaded_count();
        let mut l = pair(6.);
        let (lead, mate) = (l.entities[0].id, l.entities[1].id);
        let (mut a, b) = (
            Explorer {
                owner: 55,
                ..Default::default()
            },
            Explorer {
                owner: 23,
                ..Default::default()
            },
        );
        let (mut p, mut q) = (Player::in_world(&w), Player::in_world(&w));
        p.relocate([-13.5, 116., 0.5]);
        q.relocate(if split { [17.5, 116., 2.5] } else { FAR });
        a.pack.items.belt[0] = Some(Stack::one(261));
        a.pack.items.belt[1] = Some(Stack::one(262));
        let aim = Aim {
            feet: p.feet,
            slot: 0,
            direction: if hit {
                [0.99955, -0.03, 0.]
            } else {
                [0., -0.03, 0.99955]
            },
            hit: None,
            can_place: false,
        };
        for t in 1..=34 {
            if t == 1 || t == 21 {
                l.act(
                    &mut w,
                    &mut a,
                    aim,
                    false,
                    Some(if t == 1 {
                        Command::Use
                    } else {
                        Command::ReleaseWeapon
                    }),
                );
            }
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            if t == 21 {
                assert_eq!(l.throwers.get(&l.next_id), Some(&a.owner));
                assert_eq!(l.brains[&lead].plan.speed, 0.);
                assert_eq!(l.brains[&mate].plan.speed, 0.);
            }
            if t == 28 {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
        }
        assert_eq!(l.entities[0].health < 24, hit);
        assert_eq!(
            l.brains[&lead].alarm.map(|a| a.owner),
            hit.then_some(a.owner)
        );
        assert_eq!(l.brains[&lead].plan.speed > 0., hit);
        assert!(l.brains[&mate].alarm.is_none());
        assert_eq!(
            l.brains[&mate].plan.focus,
            Some(brain::Focus::Player(if split { b.owner } else { a.owner }))
        );
        assert_eq!(l.brains[&mate].plan.speed > 0., hit && !split);
        assert_eq!(w.loaded_count(), columns);
    }
    let mut l = pair(2.);
    let lead = l.entities[0].id;
    // A sentry can wear the same banner without being in a travelling patrol.
    l.brains.get_mut(&lead).unwrap().patrol = None;
    l.alarm(lead, 55, FAR);
    assert!(l.brains[&lead].alarm.is_none());
}

#[test]
fn share_a_challenge_only_with_close_patrol_members_facing_the_same_target() {
    let mut w = plain();
    for (offset, joined) in [(8., true), (8.01, false)] {
        let mut l = pair(offset);
        let follower = l.entities[1].id;
        l.entities[1].at[2] = HERE[2];
        for _ in 0..2 {
            l.tick(&mut w, &[[0.5, 116., -9.5]]);
        }
        assert_eq!(l.brains[&follower].plan.speed > 0., joined);
    }
    let mut split = pair(8.);
    let follower = split.entities[1].id;
    split.entities[1].at[2] = HERE[2];
    let (a, b) = (
        Explorer {
            owner: 42,
            ..Default::default()
        },
        Explorer {
            owner: 47,
            ..Default::default()
        },
    );
    let (mut p, mut q) = (Player::in_world(&w), Player::in_world(&w));
    p.relocate([0.5, 116., -9.5]);
    q.relocate([8.5, 116., 11.5]);
    for _ in 0..2 {
        split.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    }
    assert_eq!(
        split.brains[&follower].plan.focus,
        Some(brain::Focus::Player(b.owner))
    );
    assert_eq!(split.brains[&follower].plan.speed, 0.);
}

#[test]
fn loaded_legs_retry_without_terrain_growth_and_only_active_patrols_resist_soft_retirement() {
    let mut w = plain();
    let mut l = pair(-2.);
    let lead = l.entities[0].id;
    let q = ChunkPos { x: 1, z: 0 };
    w.unload(q);
    w.unload(ChunkPos { x: -2, z: 0 });
    let before = w.loaded_count();
    // Isolate the wildlife update from weather ticking the edited floor.
    let step = |l: &mut Life, w: &mut World| {
        l.time += 1;
        l.wildlife_step(w, &[Observer::at(FAR)]);
    };
    step(&mut l, &mut w);
    assert_eq!(w.loaded_count(), before);
    assert_eq!(
        l.brains[&lead].plan.goal,
        Goal::Rest,
        "{:?}",
        l.brains[&lead].plan.destination
    );
    w.install(q, Column::empty_for(w.generator()));
    for _ in 1..200 {
        step(&mut l, &mut w);
    }
    assert_eq!(l.brains[&lead].plan.goal, Goal::Rest);
    step(&mut l, &mut w);
    assert_eq!(l.brains[&lead].plan.goal, Goal::Follow);
    l.entities[0].at = HERE;
    l.time = (1000u64..)
        .find(|t| mix(lead ^ t.rotate_left(23)).is_multiple_of(800))
        .unwrap();
    let mut ordinary = l.clone();
    ordinary.brains.get_mut(&lead).unwrap().patrol = None;
    for run in [&mut ordinary, &mut l] {
        run.retire_wildlife(&w, &[Observer::at([-127.5, 116., HERE[2]])]);
    }
    assert!(!ordinary.brains.contains_key(&lead));
    assert!(l.brains.contains_key(&lead));
    l.retire_wildlife(&w, &[Observer::at([-127.6, 116., HERE[2]])]);
    assert!(!l.brains.contains_key(&lead));
}

#[test]
fn the_first_offsite_patrol_needs_five_complete_days_and_one_captain() {
    use Difficulty::*;
    let mut w = plain();
    let n = w.loaded_count();
    for (t, d, count) in [
        (119999, Hard, 0),
        (120000, Hard, 4),
        (126000, Normal, 3),
        (126000, Easy, 2),
        (126000, Peaceful, 0),
        (138000, Hard, 0),
    ] {
        let mut l = due(t, d);
        l.tick(&mut w, &[HERE]);
        let group = party(&l);
        assert_eq!(group.len(), count, "{t} {d:?}");
        for (i, e) in group.iter().enumerate() {
            assert_eq!(e.patrol_captain(), i == 0);
            assert_eq!(e.weapon(), Weapon::Crossbow);
            assert!(l.wild_since.contains_key(&e.id));
            assert_eq!(
                cell(e.at),
                [
                    [-34, 116, -32],
                    [-30, 116, -34],
                    [-28, 116, -32],
                    [-31, 116, -31]
                ][i]
            );
        }
        assert_eq!(w.loaded_count(), n);
    }
}

fn check(life: &mut Life, w: &mut World, players: &[Observer]) {
    life.time += 1;
    life.patrol_step(w, players);
}

#[test]
fn a_paid_attempt_waits_through_reload_and_pauses_only_when_disabled() {
    use Difficulty::*;
    let mut w = plain();
    let players = [Observer::at(HERE)];
    let mut l = due(119_999, Hard);
    check(&mut l, &mut w, &players);
    assert_eq!(l.sentries.patrol, Some(13_128));
    l.rules.spawn_monsters = false;
    check(&mut l, &mut w, &players);
    assert_eq!(l.sentries.patrol, Some(13_128));
    l.rules.spawn_monsters = true;
    for _ in 1..13128 {
        check(&mut l, &mut w, &players);
    }
    assert!(party(&l).is_empty());
    assert_eq!(l.sentries.patrol, Some(1));
    l.set_world_time(125_999);
    let encoded = serde_json::to_vec(&l).unwrap();
    let mut replay: Life = serde_json::from_slice(&encoded).unwrap();
    for run in [&mut l, &mut replay] {
        check(run, &mut w, &players);
        assert_eq!(run.sentries.patrol, Some(12_180));
        assert_eq!(party(run).len(), 4);
        assert_eq!(cell(party(run)[0].at), [-26, 116, 28]);
    }
    assert_eq!(
        serde_json::to_value(&l).unwrap(),
        serde_json::to_value(&replay).unwrap()
    );
    let mut old = serde_json::to_value(&l.sentries).unwrap();
    old.as_object_mut().unwrap().remove("patrol");
    let prior: sentries::Sentries = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(prior.patrol, None);
    for (delay, valid) in [
        (0, false),
        (1, true),
        (13199, true),
        (13200, false),
        (65535, false),
    ] {
        old["patrol"] = serde_json::json!(delay);
        assert_eq!(
            serde_json::from_value::<sentries::Sentries>(old.clone()).is_ok(),
            valid
        );
    }
    let mut missed = due(126000, Hard);
    missed.time = 220;
    check(&mut missed, &mut w, &players);
    assert_eq!(missed.sentries.patrol, Some(12817));
    assert!(party(&missed).is_empty());
}

#[test]
fn brightness_is_outdoor_and_peaceful_spends_the_opportunity() {
    use crate::environment::Weather::*;
    let mut w = plain();
    w.set(0, 120, 0, Block::Stone);
    let players = [Observer::at(HERE)];
    for (weather, dusk, dawn) in [(Clear, 12523, 23478), (Rain, 12002, 23999)] {
        for (hour, expect) in [(dusk - 1, 4), (dusk, 0), (dawn - 1, 0), (dawn, 4)] {
            let mut l = due(5 * DAY + hour, Difficulty::Hard);
            l.environment.weather = weather;
            check(&mut l, &mut w, &players);
            assert_eq!(party(&l).len(), expect, "{hour}");
        }
    }
    let mut l = due(126000, Difficulty::Hard);
    l.environment.weather = Thunder;
    check(&mut l, &mut w, &players);
    assert!(party(&l).is_empty());
    for dimension in [Generator::Nether, Generator::End] {
        let mut other = World::with_generator(710, dimension);
        let mut l = due(126000, Difficulty::Hard);
        check(&mut l, &mut other, &players);
        assert_eq!(l.sentries.patrol, None);
        assert_eq!(other.loaded_count(), 0);
    }
    let mut l = due(126000, Difficulty::Peaceful);
    check(&mut l, &mut w, &players);
    assert_eq!(l.sentries.patrol, Some(13128));
    assert!(party(&l).is_empty());
}

#[test]
fn one_stable_player_draw_checks_current_claims_and_collision_with_everyone() {
    let mut w = plain();
    let mut selected = Observer::at(HERE);
    selected.owner = 55;
    selected.vulnerable = false;
    let mut other = Observer::at([8.5, 116., 2.5]);
    other.owner = 23;
    let run = |w: &mut World, players: &[Observer]| {
        let mut l = due(126000, Difficulty::Hard);
        check(&mut l, w, players);
        party(&l)
            .into_iter()
            .map(|e| (e.id, cell(e.at), e.patrol_captain()))
            .collect::<Vec<_>>()
    };
    let expected = run(&mut w, &[selected]);
    assert_eq!(expected.len(), 4);
    assert_eq!(run(&mut w, &[selected, other]), expected);
    assert_eq!(run(&mut w, &[other, selected]), expected);
    selected.active = false;
    assert!(run(&mut w, &[selected, other]).is_empty());
    selected.active = true;
    let mut witness = Observer::at(center(expected[0].1));
    witness.owner = 23;
    assert!(run(&mut w, &[selected, witness]).is_empty());
    assert!(run(&mut w, &[]).is_empty());
    w.set(0, 116, 0, Block::Bell);
    let mut l = due(126000, Difficulty::Hard);
    l.spawn_creature([1.5, 116., 0.5], Creature::Villager);
    for (x, near) in [(-33, false), (-32, true), (47, true), (48, false)] {
        assert_eq!(horde::near_village(&l, &w, [x, 116, 0]), near);
    }
    check(&mut l, &mut w, &[selected, other]);
    assert!(party(&l).is_empty());
    // Removing a post before a fresh draw removes the veto.
    w.set(0, 116, 0, Block::Air);
    l.sentries.patrol = None;
    l.time = 200;
    check(&mut l, &mut w, &[selected, other]);
    assert_eq!(party(&l).len(), 4);
}

#[test]
fn every_member_checks_the_floor_light_and_loaded_apron_but_only_captain_failure_ends_the_attempt()
{
    let mut w = plain();
    let run = |w: &mut World| {
        let mut l = due(126000, Difficulty::Hard);
        let n = w.loaded_count();
        check(&mut l, w, &[Observer::at(HERE)]);
        assert_eq!(w.loaded_count(), n);
        party(&l)
            .into_iter()
            .map(|e| cell(e.at))
            .collect::<Vec<_>>()
    };
    let [x, y, z] = [-34, 116, -32];
    for (b, count) in [
        (Block::Glass, 0),
        (Block::Leaves, 0),
        (Block::GrassTuft, 4),
        (Block::Stone, 4),
    ] {
        w.set(x, y, z, b);
        let group = run(&mut w);
        assert_eq!(group.len(), count, "{b:?}");
        if count != 0 {
            assert_eq!(group[0][1], y + i32::from(b == Block::Stone));
        }
    }
    w.set(x, y, z, Block::Air);
    w.set(x, y + 2, z, Block::Leaves);
    assert_eq!(run(&mut w)[0], [x, y, z]);
    w.set(x, y + 1, z, Block::Leaves);
    assert!(run(&mut w).is_empty());
    w.set(x, y + 1, z, Block::Air);
    w.set(x, y + 2, z, Block::Air);
    for distance in [6, 7] {
        w.set(x - distance, y, z, Block::Glowstone);
        assert_eq!(w.light_at([x, y, z], 0), 15 - distance as u8);
        assert_eq!(run(&mut w).len(), if distance == 7 { 4 } else { 0 });
        w.set(x - distance, y, z, Block::Air);
    }
    w.set(-30, 115, -34, Block::Glass);
    assert_eq!(run(&mut w), [[x, y, z], [-28, y, -32], [-31, y, -31]]);
    w.unload(ChunkPos { x: -4, z: -3 });
    assert!(run(&mut w).is_empty());
}

#[test]
fn patrols_bypass_the_ambient_monster_quota_but_keep_the_global_limit_and_wild_lifetime() {
    let mut w = plain();
    for (filled, number) in [(70, 4), (255, 1), (256, 0)] {
        let mut l = due(126000, Difficulty::Hard);
        for _ in 0..filled {
            l.spawn_creature([1.5, 116., 0.5], Creature::Zombie);
        }
        check(&mut l, &mut w, &[Observer::at(HERE)]);
        assert_eq!(party(&l).len(), number);
        assert!(l.entities.len() <= 256);
        l.retire_wildlife(&w, &[Observer::at([200., 116., 0.5])]);
        assert!(party(&l).is_empty());
    }
    let mut w = World::new(710);
    let (x, z) = (-5504, -2240);
    let q = ChunkPos::at(x, z);
    for i in -1..=1 {
        for j in -1..=1 {
            w.install(
                ChunkPos {
                    x: q.x + i,
                    z: q.z + j,
                },
                Column::empty_for(w.generator()),
            );
        }
    }
    w.set(x, 115, z, Block::Stone);
    assert_eq!(w.habitat(x, 116, z), Habitat::MushroomFields);
    let mut l = due(126000, Difficulty::Hard);
    check(
        &mut l,
        &mut w,
        &[Observer::at(center([x + 34, 116, z + 32]))],
    );
    assert!(party(&l).is_empty());
    assert_eq!(w.loaded_count(), 9);
}
