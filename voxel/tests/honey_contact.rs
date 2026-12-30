use glam::Vec3;
use rustcraft_voxel::{
    Block::{self, Air, Glass, HoneyBlock, SlimeBlock, Stone},
    World, lighting,
    machines::Machines,
    player::{Player, move_pickup, occupied_cells, selection_bounds, standing_on, support},
    shape::{self, Bounds},
};

const CELL: [i32; 3] = [8, 116, 8];
const FULL: Bounds = Bounds {
    min: [0; 3],
    max: [16; 3],
};

#[test]
fn honey_collision_and_seams() {
    let body = shape::resolve(HoneyBlock, CELL, true, |_| HoneyBlock);
    assert_eq!(
        body.parts(),
        &[Bounds {
            min: [1, 0, 1],
            max: [15; 3],
        }]
    );
    // A narrow vertical probe straddles either shared edge, not either body.
    for axis in [0, 2] {
        for direction in [-1., 1.] {
            let mut center = Vec3::splat(0.5);
            center[axis] += direction * 0.5;
            let mut shift = Vec3::ZERO;
            shift[axis] = direction;
            for local in [center, center - shift] {
                let panel = body.parts()[0];
                assert!(!panel.overlaps(local - Vec3::splat(0.06), local + Vec3::splat(0.06)));
                assert!(panel.overlaps(local - Vec3::splat(0.07), local + Vec3::splat(0.07)));
            }
        }
    }
}

#[test]
fn landing_and_footprint() {
    let mut w = World::new(32);
    w.set(8, 116, 8, HoneyBlock);
    for y in 117..=120 {
        w.set(8, y, 8, Air);
    }
    let mut p = Player::new(32);
    p.relocate([8.5, 117.5, 8.5]);
    for _ in 0..16 {
        p.step(&mut w, Default::default(), false, 0.05);
        if p.grounded() {
            break;
        }
    }
    assert!(p.grounded());
    assert_eq!(p.feet, [8.5, 116.9375, 8.5]);
    assert_eq!(standing_on(&mut w, CELL), Some(p.feet));
    assert_eq!(support(&mut w, p.feet), Some(HoneyBlock));
    assert!(occupied_cells(p.feet).any(|q| q == CELL));
    assert!(!p.obstructed_by_edit(&w));
    p.feet[1] -= 0.01;
    assert!(p.obstructed_by_edit(&w));
}

#[test]
fn side_sweeps_stop_at_inset() {
    let mut w = World::new(32);
    w.set(8, 116, 8, HoneyBlock);
    for axis in [0, 2] {
        for sign in [-1., 1.] {
            let mut at = [8.5, 116.25, 8.5];
            let mut velocity = [0.; 3];
            at[axis] += sign;
            velocity[axis] = -sign;
            move_pickup(&mut w, &mut at, &mut velocity);
            // 7/16 half-width plus the item's 2/16 radius.
            assert_eq!(at[axis], 8.5 + sign * 9. / 16.);
            assert_eq!(velocity[axis], 0.);
        }
    }
}

#[test]
fn selection_and_visual_stay_full() {
    let mut w = World::new(32);
    for z in 8..=11 {
        w.set(8, 116, z, Air);
    }
    w.set(8, 116, 8, HoneyBlock);
    assert_eq!(lighting::opacity(HoneyBlock), 1);
    assert!(shape::item(HoneyBlock).full());
    assert!(shape::resolve(HoneyBlock, CELL, false, |_| Air).full());
    assert_eq!(selection_bounds(&mut w, CELL), Some(FULL));
    // This ray is inside the visible left margin, outside the collision body.
    let mut p = Player::new(32);
    p.relocate([8.03125, 115., 11.5]);
    p.yaw = 0.;
    p.pitch = 0.;
    let (hit, local) = p.target_local(&mut w).unwrap();
    assert_eq!(hit.cell.to_array(), CELL);
    assert_eq!(local[0], 0.03125);
    assert_eq!(local[2], 1.);
}

#[test]
fn cube_and_attachment_controls() {
    let mut w = World::new(32);
    for b in [Stone, SlimeBlock, Glass] {
        w.set(8, 116, 8, b);
        assert_eq!(shape::at(b, [Air; 4], true).parts(), &[FULL]);
        assert_eq!(standing_on(&mut w, CELL), Some([8.5, 117., 8.5]));
    }
    for axis in 0..3 {
        for sign in [-1, 1] {
            let mut offset = [0; 3];
            offset[axis] = sign;
            assert!(shape::full_face(HoneyBlock, offset));
        }
    }
    assert!(shape::supports_trail(HoneyBlock, Block::RedstoneWire));
    let wall = |cap| {
        shape::wall_stack(
            CELL,
            |p| match p {
                [8, 117, 8] => cap,
                [7 | 9, 116, 8] => Stone,
                _ => Air,
            },
            |_, _| {},
        )
    };
    assert_ne!(wall(Stone), wall(Air));
    assert_eq!(wall(HoneyBlock), wall(Stone));
}

#[test]
fn repeater_through_passive_block() {
    for (bridge, expected) in [
        (Stone, 15),
        (Glass, 0),
        (SlimeBlock, 15),
        (HoneyBlock, 0),
        (Block::Mud, 15),
        (Block::SoulSand, 15),
        (Block::MangroveRoots, 15),
        (Block::Spawner, 15),
        (Block::TrialSpawner, 15),
        (Block::Vault, 15),
        (Block::TestInstanceBlock, 15),
        (Block::ShulkerBox, 15),
    ] {
        let mut w = World::new(44);
        let mut m = Machines::default();
        for (x, b) in [
            (13, Block::Lever),
            (14, Block::Repeater),
            (15, bridge),
            (16, Block::RedstoneWire),
        ] {
            w.set(x, 115, 8, Stone);
            w.set(x, 116, 8, b);
            m.edit(&mut w, [x, 116, 8], [1., 0., 0.], [0, -1, 0]);
        }
        let receiver = [16, 116, 8];
        m.tick(&mut w, 0);
        assert_eq!(m.adjacent(&mut w, receiver), 0);
        for (start, driver, output) in [(1, 15, expected), (5, 0, 0)] {
            assert!(m.interact(&mut w, [13, 116, 8], start));
            for tick in start..=start + 3 {
                m.tick(&mut w, tick);
            }
            assert_eq!(m.signal([14, 116, 8]), driver, "{bridge:?}");
            assert_eq!(m.adjacent(&mut w, receiver), output, "{bridge:?}");
            assert_eq!(m.signal(receiver), output, "{bridge:?}");
            let wire = if output > 0 {
                Block::LitWire
            } else {
                Block::RedstoneWire
            };
            assert_eq!(w.get(16, 116, 8), wire, "{bridge:?}");
            if bridge.is_shulker_box() && driver > 0 {
                // The stored pose stays unchanged while viewers hold the lid open.
                for (opened, level) in [(true, 0), (true, 0), (false, 0), (false, 15)] {
                    m.shulker_viewer([15, 116, 8], opened);
                    assert_eq!(m.adjacent(&mut w, receiver), level);
                }
            }
        }
    }
}

#[test]
fn honey_slows_walking_and_jumping_through_a_lower_slab_only() {
    for (base, cover, height, slow) in [
        (HoneyBlock, Air, 116.9375, true),
        (HoneyBlock, Block::Slab, 117.5, true),
        (HoneyBlock, Stone, 118., false),
        (Stone, Block::Slab, 117.5, false),
    ] {
        let mut w = World::new(32);
        w.set(8, 116, 8, base);
        w.set(8, 117, 8, cover);
        let mut p = Player::new(32);
        p.relocate([8.5, height, 8.5]);
        p.yaw = 0.;
        p.step(&mut w, glam::Vec2::Y, false, 0.05);
        let speed = (8.5 - p.feet[2]) / 0.05;
        assert!(
            (speed - if slow { 1.7268 } else { 4.317 }).abs() < 0.001,
            "{base:?} {cover:?} {speed}"
        );
        let mut peak = height;
        for i in 0..60 {
            p.step(&mut w, glam::Vec2::ZERO, i == 0, 1. / 60.);
            peak = peak.max(p.feet[1]);
        }
        assert!(
            peak > height && (peak - height < 0.5) == slow,
            "{base:?} {cover:?} {peak}"
        );
    }
}

#[test]
fn honey_slide_catches_a_fast_fall_at_the_inset_face_only() {
    for (x, caught) in [(8.0625 - 0.29, true), (8.9375 + 0.29, true), (9.3, false)] {
        let mut w = World::new(32);
        for y in 112..=117 {
            w.set(8, y, 8, HoneyBlock);
        }
        let mut p = Player::new(32);
        p.relocate([x, 126., 8.5]);
        for _ in 0..20 {
            p.step(&mut w, glam::Vec2::ZERO, false, 0.05);
        }
        let descent = p.take_descent();
        assert_eq!(descent.interrupted, caught);
        assert_eq!(descent.honey_slide, caught);
        assert!(!p.take_descent().honey_slide);
        assert_eq!(p.feet[1] > 117., caught);
    }
}
