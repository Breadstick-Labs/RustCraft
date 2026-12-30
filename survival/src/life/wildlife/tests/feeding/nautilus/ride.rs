use super::*;
use crate::life::{Ride, Station};
use Creature::ZombieNautilus;
use rustcraft_voxel::player::Descent;

fn dive(kind: Creature, saddle: bool) -> (Life, World, Explorer, Player, u64) {
    let (mut life, mut w) = pool();
    for x in -3..=3 {
        for z in -12..=2 {
            for y in Y..=Y + 6 {
                w.set(x, y, z, Block::Water);
            }
        }
    }
    let (mut a, mut p) = keeper(41, 0);
    life.entity(point(0, -2), Body::Creature(kind), 15);
    let id = life.next_id;
    life.environment.owner.insert(id, 17);
    if saddle {
        a.pack.items.belt[0] = Some(Stack::one(329));
        point_use(&mut life, &mut w, &mut a, &p);
    }
    let out = press(&mut life, &mut w, &mut a, &p, Command::Use);
    assert_eq!(a.mount, Some(Ride::Horse(id)));
    p.relocate(out.teleport.unwrap());
    assert!((p.feet[1] - Y as f32 - 1.1375).abs() < 1e-5);
    assert_eq!(life.follow_horse(id, 41), Some(p.feet));
    p.pitch = 0.;
    (life, w, a, p, id)
}

#[test]
fn only_the_saddled_passenger_can_steer_or_dash_in_water() {
    for kind in [Nautilus, ZombieNautilus] {
        for saddle in [false, true] {
            let (mut l, mut w, a, mut p, id) = dive(kind, saddle);
            let (mut b, q) = keeper(17, 0);
            point_use(&mut l, &mut w, &mut b, &q);
            assert_eq!(b.mount, None);
            assert_eq!(l.follow_horse(id, b.owner), None);
            let visible = l.visible(q.feet);
            for (viewer, peer, index) in [(&a, &b, 0), (&b, &a, 1)] {
                let projection = l.horse_view(q.feet, &visible, viewer, [peer]);
                assert!(projection.valid(&visible, viewer, 1));
                assert_eq!(projection.animal(id).unwrap().rider, Some(index));
            }
            p.pitch = 0.5;
            let mut forged = b.clone();
            forged.mount = a.mount;
            let before = mob(&l, id).at;
            for _ in 0..3 {
                l.control_horse(&a, &p, Some(([0., 1.], true)));
                l.control_horse(&forged, &q, None);
            }
            l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            assert_eq!(l.horses[&id].charged(), u8::from(saddle));
            let after = mob(&l, id).at;
            if saddle {
                let speed = if kind == Nautilus { 1. } else { 1.1 };
                assert!((dist(before, after).sqrt() - 0.0325 * speed).abs() < 0.00001);
                assert!(after[1] > before[1] && after[2] < before[2]);
            }
            l.control_horse(&a, &p, Some(([0.; 2], false)));
            l.tick_players(&mut w, [(&a, &p)]);
            let launched = mob(&l, id).at;
            assert_eq!(dist(after, launched) > 0.2, saddle);
            l = reload(&l);
            assert!(l.valid_horses());
            assert_eq!(l.horses[&id].rider(), Some(41));
            assert_eq!(l.horses[&id].charged(), 0);
            assert!(l.follow_horse(id, a.owner).is_some());
            l.control_horse(&a, &p, Some(([0.; 2], true)));
            l.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(l.horses[&id].charged(), 0);
            ticks(&mut l, &mut w, q.feet, 6);
            assert_eq!(l.horses[&id].rider(), None);
        }
    }
}

#[test]
fn water_mounts_check_clearance_at_the_shell_and_at_the_riders_head() {
    for y in [Y, Y + 2] {
        let (mut l, mut w, mut a, mut p, id) = dive(Nautilus, true);
        w.set(0, y, -4, Block::Stone);
        let columns = w.loaded_count();
        for i in 0..24 {
            l.control_horse(&a, &p, Some(([0., 1.], i < 10)));
            l.tick_players(&mut w, [(&a, &p)]);
            p.relocate(l.follow_horse(id, a.owner).unwrap());
            let clearance = if y == Y { 0.4375 } else { 0.29 };
            assert!(p.feet[2] >= -3. + clearance - 0.0001);
        }
        assert!(p.feet[2] < -2.);
        assert_eq!(w.loaded_count(), columns);
        press(&mut l, &mut w, &mut a, &p, Command::Inventory);
        assert_eq!(a.station, Station::Horse(id));
        press(&mut l, &mut w, &mut a, &p, Command::Close);
        let out = press(&mut l, &mut w, &mut a, &p, Command::Dismount);
        assert_eq!(a.mount, None);
        assert_eq!(l.horses[&id].rider(), None);
        assert!(
            w.loaded_block(cell(out.teleport.unwrap()))
                .unwrap()
                .is_water()
        );
    }
}

#[test]
fn breath_preserves_low_air_for_the_actual_rider_then_expires_after_dismount() {
    for kind in [Nautilus, ZombieNautilus] {
        let (mut l, mut w, mut a, p, id) = dive(kind, false);
        let (mut b, _) = keeper(17, 0);
        l.time = 40;
        a.vitals.air = 2;
        b.vitals.air = 2;
        b.mount = a.mount;
        for player in [&mut a, &mut b] {
            l.tick_survival(&mut w, player, p.feet, Descent::default(), false);
        }
        assert_eq!((a.vitals.air, b.vitals.air), (2, 1));
        assert_eq!(l.horses[&id].rider(), Some(a.owner));
        let out = press(&mut l, &mut w, &mut a, &p, Command::Dismount);
        let feet = out.teleport.unwrap();
        assert_eq!(a.mount, None);
        (l, a) = reload(&(l, a));
        for t in 41..=100 {
            l.time = t;
            l.tick_survival(&mut w, &mut a, feet, Descent::default(), false);
            assert_eq!(a.vitals.air, if t < 100 { 2 } else { 1 }, "tick {t}");
        }
    }
}

#[test]
fn a_dash_has_one_launch_then_forty_ticks_of_recovery_across_a_reload() {
    let (mut life, mut w, a, p, id) = dive(Nautilus, true);
    for i in 0..=9 {
        life.control_horse(&a, &p, Some(([0.; 2], i < 9)));
        life.tick_players(&mut w, [(&a, &p)]);
    }
    let start = point(0, -2);
    let launched = mob(&life, id).at;
    assert!((start[2] - launched[2] - 1.2).abs() < 1e-5);
    let mut resumed: Life = reload(&life);
    for t in 1..=40 {
        for state in [&mut life, &mut resumed] {
            state.control_horse(&a, &p, Some(([0.; 2], true)));
            state.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(state.horses[&id].charged(), u8::from(t == 40));
        }
        assert_eq!(mob(&life, id).at, mob(&resumed, id).at);
        if t == 1 {
            assert!((launched[2] - mob(&resumed, id).at[2] - 1.08).abs() < 1e-5);
        }
    }
    life.control_horse(&a, &p, None);
    life.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(life.horses[&id].charged(), 0);
}

#[test]
fn a_stale_saddle_or_an_impossible_swim_state_cannot_grant_control() {
    use serde_json::json;
    let (mut life, mut w, mut a, mut p, id) = dive(ZombieNautilus, true);
    life.control_horse(&a, &p, Some(([0., 1.], false)));
    life.tick_players(&mut w, [(&a, &p)]);
    p.relocate(life.follow_horse(id, a.owner).unwrap());
    let snapshot = serde_json::to_value(&life).unwrap();
    for (field, invalid) in [
        ("recovery", json!(41)),
        ("yaw", json!(8.)),
        ("velocity", json!([0., 0., 5.])),
    ] {
        let mut bad = snapshot.clone();
        bad["horses"][id.to_string()]["motion"]["swim"][field] = invalid;
        let forged: Life = serde_json::from_value(bad).unwrap();
        assert!(!forged.valid_horses());
    }
    life.shell_breath.insert(a.owner, life.time + 61);
    assert!(!life.valid_horses());
    life.shell_breath.clear();
    press(&mut life, &mut w, &mut a, &p, Command::Inventory);
    press(
        &mut life,
        &mut w,
        &mut a,
        &p,
        Command::HorseSlot {
            id,
            slot: crate::life::horses::TackSlot::Saddle,
            expected: Some(Stack::one(329)),
        },
    );
    assert_eq!(a.pack.cursor, Some(Stack::one(329)));
    life = reload(&life);
    assert!(life.valid_horses());
    assert_eq!(life.horses[&id].rider(), Some(a.owner));
    press(&mut life, &mut w, &mut a, &p, Command::Close);
    life.control_horse(&a, &p, Some(([0., 1.], true)));
    life.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(life.horses[&id].charged(), 0);
}

fn ledge(kind: Creature, open: bool) -> (Life, World, Explorer, Player, u64) {
    use rustcraft_voxel::{ChunkPos, Column};
    let (mut l, _, a, mut p, id) = dive(kind, true);
    let mut w = if open {
        World::with_generator(7, Dimension::End.generator())
    } else {
        World::new(7)
    };
    let first = if open { -2 } else { -1 };
    for x in -2..2 {
        for z in first..2 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    for x in -5..=12 {
        for z in -16..=3 {
            w.set(x, Y - 1, z, Block::Stone);
            for y in Y..=Y + 8 {
                w.set(x, y, z, Block::Water);
            }
        }
    }
    l.time = 2;
    l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(3, -5);
    p.relocate(l.follow_horse(id, a.owner).unwrap());
    (l, w, a, p, id)
}

#[test]
fn a_dash_stops_at_unloaded_water_even_on_heat_ticks() {
    for kind in [ZombieNautilus, Nautilus] {
        let (mut l, mut w, mut a, mut p, id) = ledge(kind, false);
        let columns = w.loaded_count();
        for t in 1..=49 {
            l.control_horse(&a, &p, Some(([0., if t >= 20 { 1. } else { 0. }], t <= 9)));
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            p.relocate(l.follow_horse(id, a.owner).unwrap());
            assert_eq!(columns, w.loaded_count(), "{kind:?} at {t} {:?}", p.feet);
            assert!(p.feet[2] >= -16. + 0.4375 - 1e-4);
            if t == 26 {
                l = reload(&l);
                assert!(l.valid_horses());
            }
        }
        assert!(p.feet[2] < -15.45);
    }
}

#[test]
fn a_ridden_shell_on_a_loaded_campfire_still_burns() {
    let (mut l, mut w, a, p, id) = dive(Nautilus, true);
    w.set(0, Y, -2, Block::SoulCampfire);
    l.entities.iter_mut().find(|e| e.id == id).unwrap().at[1] += 0.4375;
    l.time = 9;
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(mob(&l, id).health, 13);
}

#[test]
fn a_dash_over_the_end_void_loses_tack_and_releases_the_rider() {
    for kind in [ZombieNautilus, Nautilus] {
        let (mut l, mut w, mut a, mut p, id) = ledge(kind, true);
        let limit = w.min_y() as f32 - 64.;
        let mut previous = Y as f32;
        for t in 1..=190 {
            l.control_horse(
                &a,
                &p,
                Some((
                    [0., if kind == Nautilus && t >= 20 { 1. } else { 0. }],
                    t <= 9,
                )),
            );
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            let aim = Aim {
                feet: p.feet,
                direction: p.forward().into(),
                slot: 0,
                hit: None,
                can_place: false,
            };
            let out = l.act_from(&mut w, &mut a, aim, false, None, Some(&p));
            if let Some(e) = l.entities.iter().find(|e| e.id == id) {
                assert!(e.at[1] >= limit, "{kind:?} still alive at {t} {:?}", e.at);
                previous = e.at[1];
                p.relocate(out.teleport.unwrap());
            } else {
                assert!(previous < limit + 4.);
                assert_eq!(out.teleport, None);
                break;
            }
        }
        assert_eq!(a.mount, None);
        assert!(!l.horses.contains_key(&id));
        assert!(!l.horse_steps.keys().any(|&(mount, _)| mount == id));
        assert!(!l.entities.iter().any(|e| matches!(e.body, Body::Drop(_))));
        (l, a) = reload(&(l, a));
        assert!(l.valid_horses());
        assert_eq!(l.follow_horse(id, a.owner), None);
        p.relocate(point(0, 0));
        l.entity(point(0, -2), Body::Creature(kind), 15);
        l.environment.owner.insert(l.next_id, 17);
        p.pitch = -0.55;
        point_use(&mut l, &mut w, &mut a, &p);
        assert_eq!(a.mount, Some(Ride::Horse(l.next_id)));
    }
}

#[test]
fn only_a_seated_nautilus_rider_uses_loaded_water_for_survival() {
    for riding in [false, true] {
        let (mut l, mut w, mut a, mut p, id) = ledge(ZombieNautilus, false);
        l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(3, -16);
        p.relocate(l.follow_horse(id, a.owner).unwrap());
        if !riding {
            l.release_ride(Ride::Horse(id), a.owner);
            a.mount = None;
        }
        let columns = w.loaded_count();
        a.vitals.air = 3;
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.vitals.air, if riding { 3 } else { 2 });
        assert_eq!(
            w.loaded_count(),
            columns + usize::from(!riding),
            "riding {riding}"
        );
    }
}

#[test]
fn dolphins_follow_only_the_actual_moving_shell_driver_without_granting_grace() {
    for kind in [Nautilus, ZombieNautilus] {
        let (mut l, mut w, a, mut p, id) = dive(kind, true);
        l.entity(point(2, -2), Body::Creature(Creature::Dolphin), 10);
        let dolphin = l.next_id;
        l.tick_players(&mut w, [(&a, &p)]);
        assert_ne!(l.brains[&dolphin].plan.goal, Goal::Follow);
        l.control_horse(&a, &p, Some(([0., 1.], false)));
        l.tick_players(&mut w, [(&a, &p)]);
        p.relocate(l.follow_horse(id, a.owner).unwrap());
        assert!(l.horses[&id].moving_nautilus(a.owner, l.time));
        let mut peer = keeper(17, 0).0;
        peer.mount = a.mount;
        l.tick_players(&mut w, [(&peer, &p), (&a, &p)]);
        let plan = l.brains[&dolphin].plan;
        assert_eq!(plan.goal, Goal::Follow, "{kind:?}");
        assert_eq!(plan.focus, Some(brain::Focus::Player(a.owner)));
        assert!(l.swimmers_in_tow.is_empty());
        l.tick_players(&mut w, [(&peer, &p)]);
        assert_ne!(l.brains[&dolphin].plan.goal, Goal::Follow);
    }
}
