//! Regression tests for material interactions and timeline branching.
use crate::geology::{BASALT, CLAY, EMPTY, GLASS, GRAVEL, ICE, LAVA, ROCK, SAND, STEAM, WATER};
use crate::replay::Lab;
use crate::world::{H, Stroke, W, World};

mod island;
mod physics;
mod survival;

#[test]
fn contact_makes_basalt_and_steam() {
    let mut w = World::island();
    w.cells.fill(ROCK);
    w.initialize_physics();
    let p = W * 5 + 10;
    w.cells[p] = WATER;
    w.cells[p + W] = LAVA;
    w.advance(&mut vec![false; W * H]);
    assert_eq!((w.cells[p], w.cells[p + W]), (STEAM, BASALT));
}

#[test]
fn breach_rewind_and_branch() {
    let mut lab = Lab::from_world(World::island());
    for _ in 0..17 {
        lab.step();
    }
    let before = lab.world.clone();
    lab.step();
    lab.paint(Stroke {
        x: 154,
        y: 97,
        radius: 9,
        kind: EMPTY,
    });
    for _ in 0..85 {
        lab.step();
    }
    let after = lab.world.clone();
    assert!(after.cells.contains(&BASALT));
    lab.seek(17);
    assert_eq!(lab.world, before);
    for _ in 0..86 {
        lab.step();
    }
    assert_eq!(lab.world, after);
    lab.seek(17);
    lab.paint(Stroke {
        x: 174,
        y: 97,
        radius: 9,
        kind: EMPTY,
    });
    for _ in 0..86 {
        lab.step();
    }
    assert_ne!(lab.world, after);
    assert!(lab.world.cells.contains(&BASALT));
}

fn chamber() -> World {
    let mut w = World::island();
    w.cells.fill(ROCK);
    w.initialize_physics();
    w.tick = 1;
    w
}

#[test]
fn gravel_needs_a_deeper_drop_and_sinks_in_water() {
    let p = W * 12 + 9;
    for (kind, drop, expected) in [(SAND, 1, p + W + 1), (GRAVEL, 1, p), (GRAVEL, 2, p + W + 1)] {
        let mut w = chamber();
        w.cells[p] = kind;
        w.cells[p + W + 1] = EMPTY;
        if drop == 2 {
            w.cells[p + 2 * W + 1] = EMPTY;
        }
        w.advance(&mut vec![false; W * H]);
        assert_eq!(w.cells[expected], kind);
    }
    let mut w = chamber();
    w.cells[p] = GRAVEL;
    w.cells[p + W] = WATER;
    w.advance(&mut vec![false; W * H]);
    assert_eq!(w.cells[p + W], GRAVEL);
}

#[test]
fn ice_melts_and_sand_vitrifies() {
    let mut w = chamber();
    let p = W * 10 + 8;
    w.cells[p - 1] = ICE;
    w.cells[p] = LAVA;
    w.cells[p + 1] = SAND;
    w.initialize_physics();
    w.advance(&mut vec![false; W * H]);
    assert_eq!((w.cells[p - 1], w.cells[p + 1]), (ICE, GLASS));
    for _ in 0..40 {
        w.advance(&mut vec![false; W * H]);
        if w.cells[p] == BASALT {
            break;
        }
    }
    assert_eq!((w.cells[p - 1], w.cells[p]), (STEAM, BASALT));
}

#[test]
fn clay_records_only_flowing_water_and_replays_erosion() {
    let p = W * 20 + 22;
    let mut world = chamber();
    world.tick = 0;
    world.cells[p] = WATER;
    world.cells[p + 1] = CLAY;
    let mut lab = Lab::from_world(world);
    for _ in 0..12 {
        lab.step();
    }
    assert_eq!(lab.world.erosion[p + 1], 0);
    // Water shuttles along a two-cell trough, wearing down its bank.
    lab.paint(Stroke {
        x: 21,
        y: 20,
        kind: EMPTY,
        radius: 0,
    });
    for _ in 0..10 {
        lab.step();
    }
    let partial = lab.world.clone();
    assert!(partial.erosion[p + 1] > 0);
    for _ in 0..10 {
        lab.step();
    }
    let eroded = lab.world.clone();
    assert_eq!(eroded.cells[p + 1], SAND);
    lab.seek(partial.tick);
    assert_eq!(lab.world, partial);
    for _ in 0..10 {
        lab.step();
    }
    assert_eq!(lab.world, eroded);
    lab.seek(partial.tick);
    lab.paint(Stroke {
        x: 21,
        y: 20,
        kind: ROCK,
        radius: 0,
    });
    for _ in 0..10 {
        lab.step();
    }
    assert_eq!(lab.world.cells[p + 1], CLAY);
}

#[test]
fn history_expires_and_clamps_after_a_branch() {
    let mut lab = Lab::from_world(World::island());
    for _ in 0..325 {
        lab.step();
    }
    lab.seek(0);
    assert_eq!(lab.world.tick, 25);
    lab.paint(Stroke {
        x: 12,
        y: 20,
        radius: 2,
        kind: SAND,
    });
    lab.seek(0);
    assert_eq!(lab.world.tick, 20);
}
