//! Player mechanics are checked against a small, reproducible scene on the actual island grid.
use crate::geology::{EMPTY, LAVA, ROCK, WATER};
use crate::player::{BODY_H, BODY_W, FULL_BREATH, FULL_HEALTH, Player, UNIT};
use crate::world::{W, World};

fn floor() -> (World, Player) {
    let mut w = World::generate("Field test");
    w.cells.fill(EMPTY);
    w.cells[80 * W..].fill(ROCK);
    w.initialize_physics();
    let mut p = Player::spawn(&w);
    p.x = 120 * UNIT;
    (w, p)
}

#[test]
fn walk_step_jump_and_land_against_walls_and_ceilings() {
    let (mut w, mut p) = floor();
    assert_eq!(p.y, (80 - BODY_H) * UNIT);
    for _ in 0..9 {
        p.step(&w, 1, 0, false);
    }
    assert!(p.x > 124 * UNIT);
    let x = p.x / UNIT + BODY_W + 3;
    w.replace_material(79 * W + x as usize, ROCK);
    for _ in 0..8 {
        p.step(&w, 1, 0, false);
    }
    assert_eq!(p.y, (79 - BODY_H) * UNIT);
    for y in 58..80 {
        w.replace_material(y * W + (x + 4) as usize, ROCK);
    }
    for _ in 0..20 {
        p.step(&w, 1, 0, false);
    }
    assert_eq!(p.x, (x + 4 - BODY_W) * UNIT);
    p.step(&w, 0, 0, true);
    let takeoff = p.y;
    assert!(p.vy < 0);
    for col in x - 4..x + 5 {
        w.replace_material(69 * W + col as usize, ROCK);
    }
    let mut highest = p.y;
    for _ in 0..50 {
        p.step(&w, 0, 0, false);
        highest = highest.min(p.y);
    }
    assert!(highest < takeoff);
    assert_eq!(highest, 70 * UNIT);
    assert!(p.grounded(&w));
    assert_eq!(p.y, (80 - BODY_H) * UNIT);
}

#[test]
fn bounded_tools_conserve_cells_and_preserve_the_players_body() {
    let (mut w, mut p) = floor();
    let total = |w: &World, p: &Player| {
        w.cells.iter().filter(|&&m| m == ROCK).count() + p.inventory[0] as usize
    };
    let original = total(&w, &p);
    assert_eq!(p.mine(&mut w, 200, 80), 0);
    assert_eq!(p.mine(&mut w, i32::MAX, i32::MIN), 0);
    assert!(!p.place(&mut w, 125, 79));
    assert_eq!(p.mine(&mut w, 125, 81), 9);
    assert_eq!(p.inventory[0], 9);
    assert_eq!(total(&w, &p), original);
    assert!(!p.place(&mut w, 121, 76)); // occupied by the explorer
    assert!(!p.place(&mut w, 128, 80)); // already rock
    assert!(!p.place(&mut w, 190, 75)); // beyond reach
    p.selected = 1;
    assert!(!p.place(&mut w, 125, 79));
    p.selected = 0;
    assert!(p.place(&mut w, 125, 80));
    assert!(!p.place(&mut w, 125, 80));
    assert_eq!(total(&w, &p), original);
    assert_eq!(p.inventory[0], 8);
}

#[test]
fn mining_the_last_support_releases_a_bonded_chunk() {
    let (mut w, mut p) = floor();
    for row in 72..80 {
        w.replace_material(row * W + 125, ROCK);
    }
    for x in 123..128 {
        w.replace_material(71 * W + x, ROCK);
    }
    w.resolve_structure();
    assert_eq!(w.cells[71 * W + 123], ROCK);
    assert_eq!(p.mine(&mut w, 125, 75), 3);
    w.resolve_structure();
    assert_eq!(w.cells[71 * W + 123], EMPTY);
    assert_eq!(w.cells[72 * W + 123], ROCK);
}

#[test]
fn swimming_and_buoyancy_move_the_body_and_resurfacing_restores_air() {
    let (mut w, mut p) = floor();
    for y in 55..80 {
        w.cells[y * W + 100..y * W + 150].fill(WATER);
    }
    p.y = 62 * UNIT;
    for _ in 0..16 {
        p.step(&w, 0, 1, false);
    }
    assert!(p.y > 66 * UNIT);
    let depth = p.y;
    assert_eq!(p.breath, FULL_BREATH - 16);
    for _ in 0..24 {
        p.step(&w, 0, 0, false);
    }
    assert!(p.y < depth);
    let before = p.y;
    for _ in 0..60 {
        p.step(&w, 1, -1, false);
    }
    assert!(p.y < before);
    assert_eq!(p.breath, FULL_BREATH);
}

#[test]
fn drowning_and_lava_kill_and_respawn_on_current_dry_ground_with_the_pack() {
    for hazard in [WATER, LAVA] {
        let (mut w, mut p) = floor();
        let home = w.terrain.spawn;
        // Submerge the old spawn and the explorer in separate pools.
        for y in 50..80 {
            w.cells[y * W + home - 7..y * W + home + 8].fill(WATER);
            w.cells[y * W + 115..y * W + 129].fill(hazard);
        }
        p.inventory[1] = 7;
        p.selected = 1;
        let mut hurt = false;
        for _ in 0..500 {
            p.step(&w, 0, 1, false);
            hurt |= p.health < FULL_HEALTH;
            if p.deaths > 0 {
                break;
            }
        }
        assert!(hurt);
        assert_eq!(p.deaths, 1);
        assert_eq!(p.health, FULL_HEALTH);
        assert_eq!(p.breath, FULL_BREATH);
        assert_eq!(p.inventory[1], 7);
        assert_eq!(p.selected, 1);
        let x = (p.x / UNIT) as usize;
        assert!((x..x + BODY_W as usize).all(|col| w.cells[79 * W + col] == EMPTY));
        assert!(p.grounded(&w));
    }
}

#[test]
fn hostile_legacy_terrain_can_spawn_without_rewriting_a_single_cell() {
    let (mut w, _) = floor();
    w.cells.fill(LAVA);
    let mut p = Player::spawn(&w);
    assert!(p.rescue && p.grounded(&w));
    for _ in 0..90 {
        p.step(&w, 0, 0, false);
    }
    assert_eq!(p.health, FULL_HEALTH);
    assert_eq!(p.deaths, 0);
    assert!(w.cells.iter().all(|&k| k == LAVA));
}

#[test]
fn hot_contact_and_lava_proximity_hurt_until_the_explorer_walks_clear() {
    let (mut w, mut p) = floor();
    w.heat[80 * W + 121] = 200;
    p.step(&w, 0, 0, false);
    assert!(p.health < FULL_HEALTH);
    w.heat[80 * W + 121] = 0;
    w.replace_material(76 * W + 124, LAVA);
    let after_contact = p.health;
    p.step(&w, 0, 0, false);
    assert!(p.health < after_contact);
    for _ in 0..40 {
        p.step(&w, -1, 0, false);
    }
    let out_of_range = p.health;
    for _ in 0..40 {
        p.step(&w, 0, 0, false);
    }
    assert!(p.health > out_of_range || p.health == FULL_HEALTH);
}
