use glam::Vec2;
use rustcraft_voxel::{
    Block, World,
    machines::{DeviceSound, Machines},
    player::Player,
    shape,
};
#[test]
fn opening_and_closing_must_leave_a_way_out() {
    let panels = (0..8).flat_map(|m| {
        let b = Block::from_item(228, m).unwrap();
        [b.with_hinge(false), b.with_hinge(true)]
    });
    for base in [Block::WoodDoor, Block::IronDoor].into_iter().chain(panels) {
        for view in [[0., 0., -1.], [0., 0., 1.], [1., 0., 0.], [-1., 0., 0.]] {
            let (mut w, mut m) = (World::new(44), Machines::default());
            for x in 12..=18 {
                for z in -3..=3 {
                    w.set(x, 115, z, Block::Stone);
                }
            }
            let lower = [15, 116, 0];
            let upper = [15, 117, 0];
            let lever = [16, 116, 0];
            w.set(15, 116, 0, base.facing(view));
            m.edit(&mut w, lower, view, [0, -1, 0]);
            if base == Block::IronDoor {
                w.set(16, 116, 0, Block::Lever);
                m.edit(&mut w, lever, view, [0, -1, 0]);
            }
            for (tick, open) in [(1, true), (2, false)] {
                let mut old = World::new(44);
                for y in [116, 117] {
                    old.set(15, y, 0, w.get(15, y, 0));
                }
                let switch = if base == Block::IronDoor {
                    lever
                } else {
                    upper
                };
                assert!(m.interact(&mut w, switch, tick));
                m.tick(&mut w, tick);
                let block = w.get(15, 116, 0);
                assert_eq!(block.is_open_door(), open);
                assert_eq!(w.get(15, 117, 0).is_open_door(), open);
                let expected = if base.launch_id() == 228 {
                    DeviceSound::CopperHinge { hatch: false, open }
                } else if base == Block::WoodDoor {
                    DeviceSound::WoodDoor(open)
                } else {
                    DeviceSound::IronDoor(open)
                };
                let events: Vec<_> = m
                    .audible_devices(tick, [15.5, 116., 0.5])
                    .filter(|e| e.tick == tick && e.sound == expected)
                    .collect();
                assert_eq!(events.len(), 1);
                assert_eq!(events[0].at, lower);
                let slab = shape::at(block, [Block::Air; 4], true).parts()[0];
                let axis = if slab.max[0] - slab.min[0] == 3 { 0 } else { 2 };
                let sign = if slab.min[axis] == 0 { 1. } else { -1. };
                let center = [15.5, 116., 0.5];
                for side in [-1_f32, 0., 1.] {
                    let mut point = center;
                    // Sample both sides and the exact center of the new slab.
                    let middle = center[axis] - sign * 6.5 / 16.;
                    point[axis] = middle + sign * side / 16.;
                    let mut player = Player::new(44);
                    player.yaw = 0.;
                    player.relocate(point);
                    assert!(!player.obstructed_by_edit(&old), "{block:?} {point:?}");
                    assert!(player.obstructed_by_edit(&w));
                    let inward = if axis == 0 { Vec2::X } else { -Vec2::Y } * sign;
                    let input = if side < 0. { -inward } else { inward };
                    let along = Vec2::new(input.y, -input.x);
                    // Neither sliding along the slab nor crossing to its
                    // opposite side can defeat the closed barrier.
                    for dir in [-input, along, -along, Vec2::ZERO] {
                        let mut blocked = player;
                        for _ in 0..8 {
                            blocked.step(&mut w, dir, false, 1. / 20.);
                        }
                        assert_eq!(blocked.feet, point, "{block:?} {dir:?}");
                    }
                    for _ in 0..20 {
                        player.step(&mut w, input, false, 1. / 60.);
                    }
                    assert!(!player.obstructed_by_edit(&w), "{block:?} {point:?}");
                    // Approach the now stationary panel from a clear position.
                    let own_side = (player.feet[axis] - middle).signum();
                    for _ in 0..15 {
                        player.step(&mut w, -input, false, 1. / 20.);
                    }
                    assert!(!player.obstructed_by_edit(&w));
                    assert_eq!((player.feet[axis] - middle).signum(), own_side);
                }
            }
        }
    }
}

#[test]
fn leaving_a_door_still_checks_floor_ceiling_corner_and_next_wall() {
    let mut w = World::new(7);
    for z in -1..=1 {
        w.set(0, 115, z, Block::Stone);
        w.set(0, 118, z, Block::Stone);
        for y in 116..=117 {
            w.set(1, y, z, Block::Stone);
            w.set(-1, y, z, Block::Stone);
        }
    }
    for y in 116..=117 {
        w.set(0, y, 1, Block::Stone);
    }
    w.set(0, 116, 0, Block::WoodDoor);
    w.set(0, 117, 0, Block::UpperWoodDoor);
    let mut actor = Player::new(7);
    actor.yaw = 0.;
    actor.relocate([0.69, 116., 0.18]);
    assert!(actor.obstructed_by_edit(&w));
    for _ in 0..10 {
        actor.step(&mut w, Vec2::new(1., -1.), true, 1. / 20.);
    }
    assert!(!actor.obstructed_by_edit(&w));
    assert!(actor.feet[0] <= 0.711);
    assert!((116.0..=116.201).contains(&actor.feet[1]));
    assert!((0.477..=0.711).contains(&actor.feet[2]));
    // A low wall or a different obstacle already intersecting the body
    // still blocks a candidate step that would clear only the panel.
    w.set(0, 117, 0, Block::Stone);
    actor.relocate([0.5, 116., 0.18]);
    for _ in 0..10 {
        actor.step(&mut w, -Vec2::Y, false, 1. / 60.);
    }
    assert_eq!(actor.feet, [0.5, 116., 0.18]);
}

#[test]
fn copper_hatch_above_slime_matches_the_same_thin_wooden_cover() {
    use rustcraft_voxel::player::slime_surface;
    let mut w = World::new(7);

    for support in [Block::Stone, Block::SlimeBlock] {
        w.set(-1, 116, 15, support);
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == 229) {
            let oak = b.copper_as_oak().unwrap();
            let mut feet = [
                -0.5,
                if b.is_upper_hatch() || b.is_open_trapdoor() {
                    118.
                } else {
                    117.1875
                },
                15.5,
            ];
            if b.is_open_trapdoor() {
                let [x, _, z] = b.fixture_side().unwrap();
                feet[0] += x as f32 * 0.4;
                feet[2] += z as f32 * 0.4;
            }
            w.set(-1, 117, 15, oak);
            let wooden = slime_surface(&mut w, feet, Some(oak));
            w.set(-1, 117, 15, b);
            assert_eq!(slime_surface(&mut w, feet, Some(b)), wooden, "{b:?}");
            assert_eq!(wooden, support == Block::SlimeBlock);
        }
    }
}
