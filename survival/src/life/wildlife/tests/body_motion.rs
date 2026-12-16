use super::*;
use Body::{Creature as Adult, Young};
use Creature::*;

pub(super) fn moved(w: &mut World, body: Body, from: Point, to: Point, terminal: bool) -> bool {
    let mut life = Life::default();
    life.entity(from, body, 10);
    let e = &mut life.entities[0];
    e.displace(w, to, terminal);
    assert!(e.at == from || e.at == to);
    e.at == to
}

#[test]
fn displacement_checks_width_and_full_path_in_both_directions() {
    let (_, mut w) = arena();
    let a = point(0, 0);
    let b = point(2, 0);
    for wall in [Block::Air, Block::Stone, Block::Fence] {
        w.set(1, Y, 0, wall);
        for body in [
            Young(Slime),
            Adult(Chicken),
            Adult(Cow),
            Adult(Spider),
            Adult(Slime),
            Adult(Enderman),
        ] {
            for (from, to) in [(a, b), (b, a)] {
                assert_eq!(moved(&mut w, body, from, to, false), wall == Block::Air);
            }
        }
    }
    w.set(1, Y, 0, Block::Air);
    w.set(2, Y, 0, Block::Stone);
    let edge = [1.7, Y as f32, 0.5];
    for (body, clear) in [
        (Adult(Ghast), false),
        (Adult(Spider), false),
        (Adult(Cow), true),
        (Young(Slime), true),
    ] {
        assert_eq!(moved(&mut w, body, a, edge, false), clear);
    }
}

#[test]
fn shelter_height_and_tall_fences_apply_even_when_the_foot_cell_is_empty() {
    let (_, mut w) = arena();
    for (body, clearance) in [
        (Young(Slime), 1),
        (Adult(Spider), 1),
        (Adult(Cow), 2),
        (Adult(Ghast), 2),
        (Adult(Enderman), 3),
    ] {
        for height in [1, 2] {
            w.set(1, Y + height, 0, Block::Stone);
            let start = [0., Y as f32, 0.5];
            assert_eq!(
                moved(&mut w, body, start, point(1, 0), false),
                clearance <= height
            );
            w.set(1, Y + height, 0, Block::Air);
        }
    }
    w.set(1, Y - 1, 0, Block::Fence);
    assert!(!moved(&mut w, Adult(Cow), point(0, 0), point(2, 0), false));
}

#[test]
fn partial_support_and_open_ledges_do_not_block_horizontal_travel() {
    let (_, mut w) = arena();
    for (floor, h) in [
        (Block::Slab, 0.5),
        (Block::Farmland, 0.9375),
        (Block::SoulSand, 0.875),
        (Block::SnowLayer, 0.0625),
    ] {
        for x in 0..3 {
            w.set(x, Y, 0, floor);
        }
        let from = above(point(0, 0), h);
        let to = above(point(2, 0), h);
        assert!(moved(&mut w, Adult(Cow), from, to, false));
        assert_eq!(
            terrain::floor_here(&mut w, Mob::unowned(Cow, to, false)),
            Some(to[1])
        );
        w.set(1, Y, 0, Block::Stone);
        assert!(!moved(&mut w, Adult(Cow), from, to, false));
    }
    for x in 0..3 {
        w.set(x, Y, 0, Block::Air);
    }
    w.set(2, Y - 1, 0, Block::Air);
    assert!(moved(&mut w, Adult(Cow), point(0, 0), point(2, 0), false));
}

#[test]
fn diagonal_corner_clipping_is_distinct_from_sliding() {
    let (_, mut w) = arena();
    w.set(1, Y, 1, Block::Stone);
    // Radius .2 expands this corner to (.8, .8). The two diagonals
    // have x + z = 1.59 and 1.61. Twelve uniform samples miss the clip.
    for (sum, clear) in [(1.59, true), (1.61, false)] {
        let a = [0.05, Y as f32, sum - 0.05];
        let b = [1.65, Y as f32, sum - 1.65];
        for (from, to) in [(a, b), (b, a)] {
            assert_eq!(moved(&mut w, Adult(Chicken), from, to, false), clear);
        }
    }
    let a = [0.8, Y as f32, 0.5];
    let b = [0.8, Y as f32, 2.5];
    assert!(moved(&mut w, Adult(Chicken), a, b, false));
}

#[test]
fn split_hazards_stay_separate_from_physical_terrain() {
    let (_, mut w) = arena();
    for hazard in [Block::Fire, Block::Lava] {
        w.set(1, Y, 0, hazard);
        let a = point(0, 0);
        let b = point(2, 0);
        assert!(moved(&mut w, Adult(Slime), a, b, false));
        assert!(!moved(&mut w, Adult(Slime), a, b, true));
        assert!(moved(&mut w, Adult(MagmaCube), a, b, true));
    }
}

#[test]
fn connected_fence_arms_and_open_gates_use_their_collision_shapes() {
    let (_, mut w) = arena();
    let a = [0., Y as f32, -0.5];
    let b = [0., Y as f32, 1.5];
    w.set(0, Y, 0, Block::Fence);
    assert!(moved(&mut w, Adult(Chicken), a, b, false));
    w.set(-1, Y, 0, Block::Fence);
    assert!(!moved(&mut w, Adult(Chicken), a, b, false));
    for (gate, clear) in [(Block::FenceGate, false), (Block::OpenGate, true)] {
        w.set(0, Y, 0, gate);
        assert_eq!(
            moved(&mut w, Adult(Cow), point(0, -1), point(0, 1), false),
            clear
        );
    }
}

#[test]
fn malformed_displacements_never_request_a_distant_terrain_scan() {
    let (_, mut w) = arena();
    for x in [f32::NAN, f32::INFINITY, -100000.] {
        assert!(!moved(
            &mut w,
            Adult(Cow),
            point(0, 0),
            [x, Y as f32, 0.5],
            false
        ));
    }
}
