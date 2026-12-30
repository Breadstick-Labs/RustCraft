use super::*;
use crate::progress::Mode;
use rustcraft_voxel::ChunkPos;

mod containers;
mod freight;
mod gestures;
mod validation;

const P: Cell = [-1, 111, 3];
const DOWN: Cell = [-1, 110, 3];
const UP: Cell = [-1, 112, 3];
const EAST: Cell = [0, 111, 3];

fn stack(id: u16, n: u8) -> Option<Stack> {
    Some(Stack {
        count: n,
        ..Stack::one(id)
    })
}

fn put(l: &mut Life, w: &mut World, p: Cell, b: Block) {
    assert!(l.change(w, p, b));
    l.machines.edit(w, p, [1., 0., 0.], [0, -1, 0]);
}

fn scene() -> (Life, World) {
    let mut l = Life::default();
    let mut w = World::new(79);
    put(&mut l, &mut w, P, Block::Hopper);
    (l, w)
}

fn step(l: &mut Life, w: &mut World, ticks: usize) {
    for _ in 0..ticks {
        l.time += 1;
        l.tick_playlists(w);
        l.machines.tick(w, l.time);
        l.tick_hoppers(w, &[center(P)]);
    }
}

fn reload(l: &mut Life, w: &mut World) {
    let mut terrain = Vec::new();
    w.snapshot().write_to(&mut terrain).unwrap();
    *w = World::from_bytes(&terrain).unwrap();
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}

fn slots(l: &mut Life, p: Cell) -> &mut Slots {
    &mut l.hoppers.cells.get_mut(&p).unwrap().slots
}

fn delay(l: &Life, p: Cell) -> u8 {
    l.hoppers.cells[&p].cooldown
}

#[test]
fn pulls_after_pushing_and_counts_only_resident_ticks_across_checkpoint() {
    let (mut l, mut w) = scene();
    for pos in [UP, DOWN] {
        put(&mut l, &mut w, pos, Block::Chest);
        l.prepare_storage(&mut w, pos);
    }
    *l.storage_slot(UP, 0).unwrap() = stack(4, 3);
    step(&mut l, &mut w, 1);
    assert_eq!(l.hopper(P).unwrap()[0], stack(4, 1));
    assert_eq!(l.chest(DOWN).unwrap()[0], None);
    step(&mut l, &mut w, 3);
    assert_eq!(delay(&l, P), 5);
    reload(&mut l, &mut w);
    w.unload(ChunkPos::at(P[0], P[2]));
    let before = w.loaded_count();
    step(&mut l, &mut w, 40);
    assert_eq!(w.loaded_count(), before);
    assert_eq!(delay(&l, P), 5);
    assert_eq!(at(&mut w, P), Block::Hopper);
    step(&mut l, &mut w, 4);
    assert_eq!(l.chest(DOWN).unwrap()[0], None);
    step(&mut l, &mut w, 1);
    assert_eq!(l.chest(DOWN).unwrap()[0], stack(4, 1));
    assert_eq!(l.hopper(P).unwrap()[0], stack(4, 1));
    assert_eq!(l.chest(UP).unwrap()[0], stack(4, 1));
    step(&mut l, &mut w, 16);
    assert_eq!(l.chest(DOWN).unwrap()[0], stack(4, 3));
    assert_eq!(l.hopper(P).unwrap(), &[None; 5]);
    assert_eq!(l.chest(UP).unwrap()[0], None);
}

#[test]
fn cooldown_on_direct_delivery_is_independent_of_sorted_tick_order() {
    for dx in [1, -1] {
        let (mut l, mut w) = scene();
        let q = offset(P, [dx, 0, 0]);
        put(&mut l, &mut w, P, Block::hopper([dx, 0, 0], true));
        put(&mut l, &mut w, q, Block::Hopper);
        let out = offset(q, [0, -1, 0]);
        put(&mut l, &mut w, out, Block::Chest);
        slots(&mut l, P)[0] = stack(264, 5);
        step(&mut l, &mut w, 1);
        assert_eq!((delay(&l, P), delay(&l, q)), (8, 7));
        step(&mut l, &mut w, 6);
        assert_eq!(delay(&l, q), 1);
        assert!(l.chest(out).is_none_or(|v| v[0].is_none()));
        step(&mut l, &mut w, 1);
        assert_eq!(l.chest(out).unwrap()[0], stack(264, 1));
        slots(&mut l, q)[0] = stack(4, 1);
        step(&mut l, &mut w, 1);
        assert_eq!(delay(&l, q), 7);
        assert_eq!(l.hopper(q).unwrap()[1], stack(264, 1));
    }
}

#[test]
fn loaded_chest_across_a_column_edge_is_not_forced_by_an_idle_outlet() {
    let (mut l, mut w) = scene();
    put(&mut l, &mut w, P, Block::HopperEast);
    put(&mut l, &mut w, EAST, Block::Chest);
    slots(&mut l, P)[0] = stack(4, 8);
    step(&mut l, &mut w, 1);
    w.unload(ChunkPos::at(0, 3));
    step(&mut l, &mut w, 30);
    assert!(w.loaded_block(EAST).is_none());
    assert_eq!(l.chest(EAST).unwrap()[0], stack(4, 1));
    assert_eq!(delay(&l, P), 0);
    assert_eq!(at(&mut w, EAST), Block::Chest);
    step(&mut l, &mut w, 1);
    assert_eq!(l.chest(EAST).unwrap()[0], stack(4, 2));
    put(&mut l, &mut w, EAST, Block::Air);
    assert_eq!(at(&mut w, P), Block::HopperEast);
}

#[test]
fn cover_stops_loose_stacks_above_but_not_inside_and_partial_merges_conserve() {
    let (mut l, mut w) = scene();
    put(&mut l, &mut w, UP, Block::Stone);
    l.drop_stack([-0.5, 112.2, 3.5], Stack::one(4));
    l.drop_stack([-0.5, 111.7, 3.5], stack(265, 16).unwrap());
    step(&mut l, &mut w, 1);
    assert_eq!(l.hopper(P).unwrap()[0], stack(265, 16));
    assert_eq!(l.entities.len(), 1);
    step(&mut l, &mut w, 8);
    assert_eq!(l.entities.len(), 1);
    put(&mut l, &mut w, UP, Block::SoulSand);
    l.entities[0].at[1] = 112.875;
    l.entities[0].body = Body::Drop(stack(4, 16).unwrap());
    slots(&mut l, P).fill(stack(1, 64));
    slots(&mut l, P)[3] = stack(4, 59);
    step(&mut l, &mut w, 1);
    assert_eq!(l.hopper(P).unwrap()[3], stack(4, 64));
    assert!(matches!(l.entities[0].body,Body::Drop(s) if Some(s)==stack(4,11)));
    assert_eq!(delay(&l, P), 8);
    slots(&mut l, P)[0] = None;
    step(&mut l, &mut w, 8);
    assert_eq!(l.hopper(P).unwrap()[0], stack(4, 11));
    assert!(l.entities.is_empty());
}

#[test]
fn a_passing_wire_does_not_lock_the_hopper_but_a_powered_neighbor_still_does() {
    let (mut l, mut w) = scene();
    let branch = offset(EAST, [0, 0, 1]);
    let support = offset(P, [-1, 0, 0]);
    let lever = offset(support, [0, 1, 0]);
    put(&mut l, &mut w, UP, Block::Chest);
    l.prepare_storage(&mut w, UP);
    *l.storage_slot(UP, 0).unwrap() = stack(4, 3);
    for p in [EAST, branch] {
        put(&mut l, &mut w, offset(p, [0, -1, 0]), Block::Stone);
        put(&mut l, &mut w, p, Block::RedstoneWire);
    }
    put(
        &mut l,
        &mut w,
        offset(EAST, [0, 1, 0]),
        Block::RedstoneBlock,
    );
    put(&mut l, &mut w, support, Block::Stone);
    put(&mut l, &mut w, lever, Block::Lever);
    assert!(l.machines.interact(&mut w, lever, 0));
    step(&mut l, &mut w, 1);
    assert_eq!(l.machines.signal(EAST), 15);
    assert_eq!(at(&mut w, P), Block::DisabledHopper);
    assert_eq!(l.hopper(P).unwrap()[0], None);
    assert_eq!(l.chest(UP).unwrap()[0], stack(4, 3));

    assert!(l.machines.interact(&mut w, lever, l.time));
    step(&mut l, &mut w, 1);
    assert_eq!(at(&mut w, P), Block::Hopper);
    assert_eq!(l.hopper(P).unwrap()[0], stack(4, 1));
    put(&mut l, &mut w, branch, Block::Air);
    step(&mut l, &mut w, 8);
    assert_eq!(l.machines.signal(EAST), 15);
    assert_eq!(at(&mut w, P), Block::DisabledHopper);
    assert_eq!(l.hopper(P).unwrap()[0], stack(4, 1));
    assert_eq!(l.chest(UP).unwrap()[0], stack(4, 2));
    put(&mut l, &mut w, branch, Block::RedstoneWire);
    step(&mut l, &mut w, 1);
    assert_eq!(l.hopper(P).unwrap()[0], stack(4, 2));
    assert_eq!(l.chest(UP).unwrap()[0], stack(4, 1));
}

#[test]
fn chunk_entry_order_survives_a_restart_and_differs_from_landing_order() {
    let (mut l, mut w) = scene();
    let lever = [-2, 111, 3];
    put(&mut l, &mut w, [-2, 110, 3], Block::Stone);
    put(&mut l, &mut w, lever, Block::Lever);
    assert!(l.machines.interact(&mut w, lever, l.time));
    l.drop_stack([1.5, 112., 3.5], Stack::one(1));
    l.drop_stack([-5.5, 112., 3.5], Stack::one(3));
    step(&mut l, &mut w, 1);
    assert_eq!(at(&mut w, P), Block::DisabledHopper);
    l.entities[0].at[0] = -0.5;
    step(&mut l, &mut w, 1);
    l.entities[1].at[0] = -0.5;
    step(&mut l, &mut w, 1);
    reload(&mut l, &mut w);
    assert_eq!(at(&mut w, P), Block::DisabledHopper);
    assert_eq!(l.hopper(P).unwrap(), &[None; 5]);
    assert!(l.machines.interact(&mut w, lever, l.time));
    step(&mut l, &mut w, 1);
    assert_eq!(l.hopper(P).unwrap()[0], stack(3, 1));
    assert_eq!(at(&mut w, P), Block::Hopper);
    assert_eq!(l.entities.len(), 1);
}

#[test]
fn bad_counts_coordinates_duplicates_and_cooldown_reject_the_whole_load() {
    let (mut l, _) = scene();
    slots(&mut l, P)[0] = stack(210, 1);
    let good = serde_json::to_value(l).unwrap();
    let path = &good["hoppers"]["cells"][0];
    assert!(path[1]["slots"][0]["meta"].get("material").is_some());
    for y in [-64, -1, 128, 319] {
        let mut saved = good.clone();
        saved["hoppers"]["cells"][0][0][1] = serde_json::json!(y);
        let mut restored = serde_json::from_value::<Life>(saved).unwrap();
        assert_eq!(slots(&mut restored, [P[0], y, P[2]])[0], stack(210, 1));
    }
    for (selector, new) in [
        ("/0/1", serde_json::json!(-65)),
        ("/0/1", serde_json::json!(320)),
        ("/1/cooldown", serde_json::json!(9)),
        ("/1/slots/0/count", serde_json::json!(0)),
        ("/1/slots/0/count", serde_json::json!(65)),
        ("/1/slots/0/meta/material", serde_json::json!(1)),
    ] {
        let mut bad = good.clone();
        *bad["hoppers"]["cells"][0].pointer_mut(selector).unwrap() = new;
        assert!(serde_json::from_value::<Life>(bad).is_err(), "{selector}");
    }
    let mut dup = good.clone();
    dup["hoppers"]["cells"]
        .as_array_mut()
        .unwrap()
        .push(path.clone());
    assert!(serde_json::from_value::<Life>(dup).is_err());
    let old = serde_json::to_value(Life::default()).unwrap();
    assert!(old.get("hoppers").is_none());
    assert!(
        serde_json::from_value::<Life>(old)
            .unwrap()
            .hoppers
            .is_empty()
    );
}

#[test]
fn hopper_drains_the_last_barrel_slot_into_another_barrel() {
    let (mut l, mut w) = scene();
    put(&mut l, &mut w, UP, Block::BarrelWest);
    put(&mut l, &mut w, DOWN, Block::BarrelDown);
    l.prepare_storage(&mut w, UP);
    *l.storage_slot(UP, 26).unwrap() = stack(4, 2);
    step(&mut l, &mut w, 1);
    assert_eq!(l.hopper(P).unwrap()[0], stack(4, 1));
    assert_eq!(l.chest(UP).unwrap()[26], stack(4, 1));
    step(&mut l, &mut w, 16);
    assert_eq!(l.hopper(P).unwrap(), &[None; 5]);
    assert_eq!(l.chest(UP).unwrap(), &[None; 27]);
    assert_eq!(l.chest(DOWN).unwrap()[0], stack(4, 2));
}

#[test]
fn village_composter_accepts_only_top_feed_and_drains_when_ready() {
    let (mut l, mut w) = scene();
    put(&mut l, &mut w, DOWN, Block::Composter);
    slots(&mut l, P)[0] = stack(354, 1);
    step(&mut l, &mut w, 1);
    assert_eq!(at(&mut w, DOWN), Block::composter(1));
    assert_eq!(slots(&mut l, P)[0], None);
    put(&mut l, &mut w, EAST, Block::Composter);
    assert!(!l.send_one(&mut w, Port::Composter(EAST), Stack::one(354), false));
    put(&mut l, &mut w, UP, Block::composter(7));
    let mut output = [None; 5];
    assert!(!l.pull_one(&mut w, Port::Composter(UP), &mut output));
    put(&mut l, &mut w, UP, Block::composter(8));
    let mut full = [stack(1, 64); 5];
    assert!(!l.pull_one(&mut w, Port::Composter(UP), &mut full));
    assert!(l.pull_one(&mut w, Port::Composter(UP), &mut output));
    assert_eq!(output[0], Some(BONE_MEAL));
    assert_eq!(at(&mut w, UP), Block::Composter);
    assert!(!l.pull_one(&mut w, Port::Composter(UP), &mut output));
}
