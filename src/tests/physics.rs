//! Structural stability, buoyancy, and heat regressions.
use crate::geology::{BASALT, CLAY, EMPTY, GLASS, GRAVEL, ICE, LAVA, RIGHT, ROCK, WATER};
use crate::replay::Lab;
use crate::thermal::HOT;
use crate::world::{H, W, World};

fn blank() -> World {
    let mut w = World::island();
    w.cells.fill(EMPTY);
    w.initialize_physics();
    w
}

fn rect(w: &mut World, x: usize, y: usize, width: usize, height: usize, k: u8) {
    for row in y..y + height {
        for col in x..x + width {
            w.replace_material(row * W + col, k);
        }
    }
}

fn count(w: &World, k: u8) -> usize {
    w.cells.iter().filter(|&&c| c == k).count()
}

fn iceberg() -> World {
    let mut w = blank();
    rect(&mut w, 0, 160, W, H - 160, WATER);
    rect(&mut w, 210, 150, 40, 10, ICE);
    w
}

fn top_y(w: &World, k: u8) -> usize {
    w.cells.iter().position(|&c| c == k).unwrap() / W
}

#[test]
fn each_structural_material_falls_as_a_shape_even_at_a_side_wall() {
    let mut w = blank();
    for (i, k) in [ROCK, CLAY, BASALT, GLASS, ICE].into_iter().enumerate() {
        rect(&mut w, i * 10, 25, 5, 3, k);
    }
    w.resolve_structure();
    for (i, k) in [ROCK, CLAY, BASALT, GLASS, ICE].into_iter().enumerate() {
        assert_eq!(w.cells[25 * W + i * 10], EMPTY);
        for y in 26..29 {
            for x in i * 10..i * 10 + 5 {
                assert_eq!(w.cells[y * W + x], k);
            }
        }
    }
}

#[test]
fn pillars_and_overhangs_have_finite_capacity() {
    let mut w = blank();
    rect(&mut w, 51, 245, 3, 11, ROCK);
    rect(&mut w, 51, 244, 18, 1, ROCK);
    let stable = w.cells.clone();
    w.resolve_structure();
    assert_eq!(w.cells, stable);
    rect(&mut w, 51, 245, 3, 1, EMPTY);
    w.resolve_structure();
    assert_eq!(w.cells[245 * W + 68], ROCK);
    // One thin glass joint cannot carry a long unsupported span.
    rect(&mut w, 260, 230, 3, H - 230, ROCK);
    rect(&mut w, 263, 230, 30, 1, GLASS);
    w.resolve_structure();
    assert_eq!(w.cells[231 * W + 292], GLASS);
    // An ice foot extrudes under a heavy rock column, but two feet share the load.
    for (x, width) in [(100, 1), (160, 2)] {
        rect(&mut w, x, H - 1, width, 1, ICE);
        rect(&mut w, x, H - 5, 2, 4, ROCK);
    }
    w.resolve_structure();
    assert_ne!(w.cells[(H - 1) * W + 100], ICE);
    assert_eq!(w.cells[(H - 1) * W + 160], ICE);
}

#[test]
fn cold_raft_settles_deeper_under_cargo_and_conserves_water() {
    let mut w = iceberg();
    let water = count(&w, WATER);
    for _ in 0..14 {
        w.resolve_structure();
    }
    let height = top_y(&w, ICE);
    assert!((155..160).contains(&height), "raft top {height}");
    rect(&mut w, 210, height - 1, 40, 1, GRAVEL);
    for _ in 0..10 {
        w.resolve_structure();
    }
    assert!(top_y(&w, ICE) > height);
    assert_eq!(top_y(&w, GRAVEL) + 1, top_y(&w, ICE));
    assert_eq!(count(&w, WATER), water);
    assert_eq!(count(&w, ICE), 400);
}

#[test]
fn unloading_a_sunken_raft_releases_the_bed_contact() {
    let mut w = blank();
    rect(&mut w, 0, 105, W, H - 105, WATER);
    rect(&mut w, 103, H - 5, 10, 5, ICE);
    rect(&mut w, 103, H - 9, 10, 4, GRAVEL);
    w.resolve_structure();
    assert_eq!(top_y(&w, ICE), H - 5);
    rect(&mut w, 103, H - 9, 10, 4, WATER);
    w.resolve_structure();
    assert_eq!(top_y(&w, ICE), H - 6);
}

#[test]
fn fully_submerged_ice_rises() {
    let mut w = blank();
    rect(&mut w, 0, 100, W, 156, WATER);
    rect(&mut w, 20, 145, 5, 5, ICE);
    w.resolve_structure();
    assert_eq!(top_y(&w, ICE), 144);
}

#[test]
fn unevenly_loaded_ice_fractures_before_melting_and_replays() {
    let mut w = iceberg();
    // Already immersed, with deep water on both sides.
    rect(&mut w, 0, 150, 210, 10, WATER);
    rect(&mut w, 250, 150, W - 250, 10, WATER);
    rect(&mut w, 210, 137, 4, 13, GRAVEL);
    let before = w.bonds.clone();
    let mut cold = w.clone();
    cold.resolve_structure();
    assert_ne!(cold.bonds, before);
    assert_eq!(count(&cold, ICE), 400);
    let fractured = (210..249)
        .find(|&x| cold.bonds[155 * W + x] & RIGHT == 0)
        .unwrap();
    // Heat only the left edge. The distant overloaded seam must still break.
    for y in 150..160 {
        w.heat[y * W + 210] = HOT;
    }
    let mut lab = Lab::from_world(w);
    lab.step();
    assert_eq!(lab.world.bonds[155 * W + fractured] & RIGHT, 0);
    assert!(count(&lab.world, ICE) < 400);
    for _ in 0..18 {
        lab.step();
    }
    let after = lab.world.clone();
    lab.seek(0);
    for _ in 0..19 {
        lab.step();
    }
    assert_eq!(lab.world, after);
}

#[test]
fn warm_stone_continues_to_melt_ice_after_lava_is_covered() {
    let mut w = blank();
    rect(&mut w, 20, 100, 5, 5, LAVA);
    for _ in 0..25 {
        w.diffuse_heat();
    }
    rect(&mut w, 20, 100, 5, 5, ROCK);
    rect(&mut w, 25, 100, 1, 5, ICE);
    for _ in 0..12 {
        w.diffuse_heat();
    }
    assert!(count(&w, WATER) > 0);
}

#[test]
fn nighttime_freeze_depends_on_exposure_and_local_heat() {
    let mut w = blank();
    // Three pools at the same height: exposed, sheltered, and warmed from below.
    for x in [60, 110, 160] {
        rect(&mut w, x, 95, 12, 3, WATER);
    }
    rect(&mut w, 105, 75, 22, 4, ROCK);
    rect(&mut w, 157, 98, 18, 1, ROCK);
    rect(&mut w, 157, 99, 18, 3, LAVA);
    rect(&mut w, 200, 55, 1, 1, WATER);
    let water = count(&w, WATER);
    for tick in 3040..3340 {
        w.tick = tick;
        w.diffuse_heat();
    }
    assert!((61..71).any(|x| w.cells[95 * W + x] == ICE));
    for x in (111..121).chain(161..171) {
        assert_eq!(w.cells[95 * W + x], WATER);
    }
    assert_eq!(w.cells[55 * W + 200], WATER);
    assert_eq!(count(&w, WATER) + count(&w, ICE), water);
    // Opening the roof exposes the sheltered pool to the same predawn air.
    rect(&mut w, 105, 75, 22, 4, EMPTY);
    for tick in 3040..3340 {
        w.tick = tick;
        w.diffuse_heat();
    }
    assert!((111..121).any(|x| w.cells[95 * W + x] == ICE));
    let frozen = count(&w, ICE);
    for tick in 1000..1350 {
        w.tick = tick;
        w.diffuse_heat();
    }
    assert!(count(&w, ICE) < frozen);
    assert_eq!(count(&w, WATER) + count(&w, ICE), water);
}

#[test]
fn rewind_across_a_predawn_freeze_repeats_the_thermal_state() {
    let mut world = blank();
    rect(&mut world, 100, H - 4, 24, 4, WATER);
    rect(&mut world, 99, H - 5, 1, 5, ROCK);
    rect(&mut world, 124, H - 5, 1, 5, ROCK);
    let start = 3150;
    world.tick = start;
    let mut lab = Lab::from_world(world);
    for _ in 0..100 {
        lab.step();
    }
    assert!(lab.world.cells.contains(&ICE));
    let after = lab.world.clone();
    lab.seek(start);
    assert!(!lab.world.cells.contains(&ICE));
    for _ in 0..100 {
        lab.step();
    }
    assert!(lab.world == after);
}

#[test]
fn original_chambers_hold_under_their_starting_load() {
    let mut w = World::island();
    let original = w.bonds.clone();
    for _ in 0..8 {
        w.resolve_structure();
    }
    assert_eq!(
        original
            .iter()
            .zip(&w.bonds)
            .filter(|(a, b)| a != b)
            .count(),
        0
    );
}
