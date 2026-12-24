//! Lay and break track through the same commands used for solo and server play.
use rustcraft_survival::{
    Stack,
    life::{Aim, Command, Explorer, Life},
};
use rustcraft_voxel::{
    Block::{self, *},
    ChunkPos, World,
    machines::Cell,
    vehicles::{RailPath, VehicleKind},
};

fn put(w: &mut World, life: &mut Life, p @ [x, y, z]: Cell, id: u16, look: [f32; 3]) {
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(id));
    let aim = Aim {
        feet: [x as f32 + 0.5, y as f32, z as f32 + 2.5],
        direction: look,
        slot: 0,
        hit: Some(([x, y - 1, z], p)),
        can_place: true,
    };
    assert_eq!(
        life.act(w, &mut actor, aim, false, Some(Command::Use))
            .changed,
        Some(p)
    );
    assert!(actor.pack.items.belt[0].is_none());
    life.machines.tick(w, life.time);
    life.time += 1;
}

fn mine(w: &mut World, life: &mut Life, p @ [x, y, z]: Cell) {
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(278));
    let aim = Aim {
        feet: [x as f32 + 0.5, y as f32, z as f32 + 2.5],
        direction: [0., -0.5, -1.],
        slot: 0,
        hit: Some((p, [x, y + 1, z])),
        can_place: true,
    };
    for _ in 0..30 {
        if life.act(w, &mut actor, aim, true, None).changed == Some(p) {
            life.machines.tick(w, life.time);
            return;
        }
    }
    panic!("did not mine {p:?}");
}

fn saved(w: &World) -> World {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    World::from_bytes(&bytes).unwrap()
}

#[test]
fn narrow_loop_keeps_both_lanes_after_breaks_and_reconnect() {
    let (mut w, mut life) = (World::new(79), Life::default());
    let p = |x, z| [x, 115, 15 + z];
    for x in 11..=20 {
        for z in 15..=16 {
            w.set(x, 114, z, Stone);
        }
    }
    let look = [1., -0.5, 0.];
    for x in 11..=20 {
        put(&mut w, &mut life, p(x, 0), 66, look);
        assert_eq!(w.get(x, 115, 15), RailEastWest);
    }
    life.take_changes();
    for x in (11..=20).rev() {
        put(&mut w, &mut life, p(x, 1), 66, [-1., -0.5, 0.]);
        let changes = life.take_changes();
        if x == 20 {
            assert!(changes.contains(&p(x, 0)) && changes.contains(&p(x, 1)));
            assert_eq!(w.get(x, 115, 15), RailSouthWest);
        }
        for through in 12..20 {
            assert_eq!(w.get(through, 115, 15), RailEastWest);
            if through > x {
                assert_eq!(w.get(through, 115, 16), RailEastWest);
            }
        }
    }
    let expected = |x, z| match (x, z) {
        (11, 0) => RailSouthEast,
        (11, 1) => RailNorthEast,
        (20, 0) => RailSouthWest,
        (20, 1) => RailNorthWest,
        _ => RailEastWest,
    };
    let mut replica = World::new(79);
    for z in [1, 0] {
        for x in [1, 0] {
            let column = ChunkPos { x, z };
            assert!(replica.apply_edits(column, &w.column_edits(column).collect::<Vec<_>>()));
        }
    }
    let mut course = saved(&w);
    for x in 11..=20 {
        for z in 0..2 {
            assert_eq!(replica.get(x, 115, z + 15), expected(x, z));
            assert_eq!(course.get(x, 115, z + 15), expected(x, z));
        }
    }
    let id = life
        .fleet
        .launch(&mut course, VehicleKind::FurnaceCart, p(15, 0), look)
        .unwrap();
    assert!(life.fleet.fuel(id, look));
    let mut visited = std::collections::BTreeSet::new();
    let mut spur = false;
    for time in 1..=160 {
        life.fleet
            .tick(&mut course, &mut life.machines, &[[15., 115., 15.]], time);
        let at = life.fleet.views().next().unwrap().at;
        let here = (at[0].floor() as i32, at[2].floor() as i32 - 15);
        visited.insert(here);
        // A third rail offered towards a full corner must not throw
        // the switch underneath a cart already rounding that corner.
        if !spur && here == (20, 0) {
            course.set(21, 114, 15, Stone);
            put(&mut course, &mut life, [21, 115, 15], 66, look);
            assert_eq!(course.get(20, 115, 15), RailSouthWest);
            spur = true;
        }
    }
    assert!(spur);
    assert_eq!(visited.len(), 20, "{visited:?}");
    assert!(
        visited
            .iter()
            .all(|(x, z)| (11..=20).contains(x) && (0..=1).contains(z))
    );
    life.fleet = Default::default();
    for (x, z) in [(20, 0), (16, 1), (16, 0), (15, 0), (15, 1)] {
        mine(&mut w, &mut life, p(x, z));
        assert_eq!(w.get(x, 115, z + 15), Air);
        w = saved(&w);
        for u in 11..=20 {
            for v in 0..2 {
                let b = w.get(u, 115, v + 15);
                if b != Air {
                    assert_eq!(b, expected(u, v));
                }
            }
        }
    }
}

#[test]
fn three_incoming_arms_are_a_switch_but_parallel_neighbors_are_not() {
    let (mut w, mut life) = (World::new(79), Life::default());
    let p = [16, 115, 16];
    for [x, y, z] in [[15, 115, 16], [17, 115, 16], [16, 115, 17], p] {
        w.set(x, y - 1, z, Stone);
        put(
            &mut w,
            &mut life,
            [x, y, z],
            66,
            if z == 17 {
                [0., -1., 1.]
            } else {
                [1., -1., 0.]
            },
        );
    }
    assert_eq!(w.get(16, 115, 16), RailSouthEast);
    let lever = [16, 115, 15];
    w.set(16, 114, 15, Stone);
    w.set(16, 115, 15, Lever);
    life.machines.edit(&mut w, lever, [1., 0., 0.], [0, -1, 0]);
    for (time, expected) in [(10, RailSouthWest), (12, RailSouthEast)] {
        assert!(life.machines.interact(&mut w, lever, time));
        life.machines.tick(&mut w, time);
        assert_eq!(w.get(16, 115, 16), expected);
        assert!(RailPath::in_world(&mut w, p).unwrap().bend.is_some());
    }
}

#[test]
fn legacy_bend_is_frozen_before_the_old_neighbor_disappears() {
    let (mut w, mut life) = (World::new(79), Life::default());
    for [x, z] in [[15, 0], [16, 0], [16, 1]] {
        w.set(x, 114, z, Stone);
        w.set(x, 115, z, Rail);
    }
    w = saved(&w);
    mine(&mut w, &mut life, [16, 115, 1]);
    assert_eq!(w.get(16, 115, 0), Block::RailSouthWest);
    assert!(life.take_changes().contains(&[16, 115, 0]));
}

#[test]
fn submerged_routes_keep_their_direction_and_release_the_source_on_mining() {
    let (mut w, mut life) = (World::new(79), Life::default());
    for (x, id) in [(12, 66), (14, 27), (16, 28), (18, 211)] {
        let p = [x, 115, 15];
        w.set(x, 114, 15, Stone);
        w.set(x, 115, 15, Water);
        put(&mut w, &mut life, p, id, [1., -0.5, 0.]);
        let b = w.get(x, 115, 15);
        assert_eq!(b.launch_id(), id);
        assert!(b.is_waterlogged());
        assert!(RailPath::in_world(&mut w, p).unwrap().along_x());
        mine(&mut w, &mut life, p);
        assert_eq!(w.get(x, 115, 15), Water);
    }
}

#[test]
fn power_follows_through_tracks_without_leaking_to_the_adjacent_lane() {
    for id in [27, 211] {
        let (mut w, mut life) = (World::new(79), Life::default());
        for (z, span) in [(15, 12..=20), (16, 13..=19)] {
            for x in span {
                w.set(x, 114, z, Stone);
                put(&mut w, &mut life, [x, 115, z], id, [1., -0.5, 0.]);
            }
        }
        let lever = [16, 115, 14];
        w.set(16, 114, 14, Stone);
        w.set(16, 115, 14, Lever);
        life.machines.edit(&mut w, lever, [1., 0., 0.], [0, -1, 0]);
        for (time, on) in [(20, true), (22, false)] {
            assert!(life.machines.interact(&mut w, lever, time));
            life.machines.tick(&mut w, time);
            for z in 15..=16 {
                for x in 13..=19 {
                    let b = w.get(x, 115, z);
                    assert_eq!(b.launch_id(), id);
                    assert_eq!(b.rail_powered(), on && z == 15, "{x} {z} {b:?}");
                    assert!(RailPath::in_world(&mut w, [x, 115, z]).unwrap().along_x());
                }
            }
        }
    }
}

#[test]
fn breaking_an_upper_rail_keeps_the_grade_until_its_support_is_removed() {
    let (mut w, mut life) = (World::new(79), Life::default());
    w.set(15, 114, 15, Stone);
    w.set(16, 115, 15, Stone);
    put(&mut w, &mut life, [15, 115, 15], 66, [1., -0.5, 0.]);
    put(&mut w, &mut life, [16, 116, 15], 66, [1., -0.5, 0.]);
    assert_eq!(w.get(15, 115, 15), RailUpEast);
    mine(&mut w, &mut life, [16, 116, 15]);
    w = saved(&w);
    assert_eq!(w.get(15, 115, 15), RailUpEast);
    life.take_changes();
    assert!(life.change(&mut w, [16, 115, 15], Air));
    assert!(life.take_changes().contains(&[15, 115, 15]));
    assert_eq!(w.get(15, 115, 15), RailEastWest);
}

#[test]
fn filling_a_legacy_curve_preserves_both_ends() {
    let (mut w, mut life) = (World::new(79), Life::default());
    for [x, z] in [[15, 0], [16, 0], [16, 1]] {
        w.set(x, 114, z, Stone);
        w.set(x, 115, z, Rail);
    }
    w = saved(&w);
    assert!(life.change(&mut w, [16, 115, 0], Rail.with_waterlogged(true)));
    assert_eq!(w.get(16, 115, 0), WetRailSouthWest);
}
