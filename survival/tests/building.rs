use rustcraft_survival::{
    Stack,
    life::{Aim, Command, Explorer, Life},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World, shape};

fn aim() -> Aim {
    Aim {
        slot: 0,
        feet: [0.5, 116., 0.5],
        direction: [0., 0., -1.],
        hit: Some(([0, 115, -1], [0, 116, -1])),
        can_place: true,
    }
}

#[test]
fn stair_geometry_survives_save_pick_and_reorientation() {
    let mut world = World::new(237);
    let mut life = Life::default();
    let mut player = Explorer::default();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("staircase.rcv");
    for (x, id) in [53, 67, 108, 109, 114].into_iter().enumerate() {
        let x = x as i32;
        for (z, (direction, min, max)) in [
            ([0., -0.2, 1.], [0, 8, 8], [16, 16, 16]),
            ([0., 0., -1.], [0, 8, 0], [16, 16, 8]),
            ([1., -0.5, 0.], [8, 8, 0], [16, 16, 16]),
            ([-1., 0.5, 0.], [0, 8, 0], [8, 16, 16]),
        ]
        .into_iter()
        .enumerate()
        {
            let z = z as i32;
            world.set(x, 115, z, Block::Stone);
            world.set(x, 116, z, Block::Air);
            let target = Aim {
                direction,
                hit: Some(([x, 115, z], [x, 116, z])),
                ..aim()
            };
            player.pack.items.belt[0] = Some(Stack::one(id));
            assert_eq!(
                life.act(&mut world, &mut player, target, false, Some(Command::Use))
                    .changed,
                Some([x, 116, z])
            );
            assert!(player.pack.items.belt[0].is_none());
            let block = world.get(x, 116, z);
            assert_eq!(placement::pick(block), Some(Stack::one(id)));
            for collision in [false, true] {
                let top = shape::at(block, [Block::Air; 4], collision).parts()[1];
                assert_eq!((top.min, top.max), (min, max));
            }
        }
    }
    world.save(&path).unwrap();
    let mut restored = World::load(&path).unwrap();
    for x in 0..5 {
        for z in 0..4 {
            assert_eq!(restored.get(x, 116, z), world.get(x, 116, z));
        }
    }
}

#[test]
fn creative_breaking_the_top_removes_the_entire_door() {
    let mut w = World::new(901);
    let mut life = Life::default();
    let mut a = Explorer::default();
    a.mode = Mode::Creative;
    w.set(0, 115, -1, Block::Stone);
    a.pack.items.belt[0] = Some(Stack::one(324));
    life.act(&mut w, &mut a, aim(), false, Some(Command::Use));
    assert!(w.get(0, 117, -1).is_upper_door());
    let top = Aim {
        hit: Some(([0, 117, -1], [0, 117, 0])),
        ..aim()
    };
    life.act(&mut w, &mut a, top, true, None);
    assert_eq!(w.get(0, 117, -1), Block::Air);
    assert_eq!(w.get(0, 116, -1), Block::Air);
    assert!(life.entities.is_empty());
}

#[test]
fn progress_follows_the_block_variant_and_held_tool() {
    let mut w = World::new(91);
    let mut life = Life::default();
    let mut a = Explorer::default();
    w.set(0, 115, -1, Block::RedWool);
    for _ in 0..4 {
        life.act(&mut w, &mut a, aim(), true, None);
    }
    let previous = a.progress;
    w.set(0, 115, -1, Block::BlueWool);
    life.act(&mut w, &mut a, aim(), true, None);
    assert!(a.progress > 0. && a.progress < previous);
    let first = a.progress;
    life.act(&mut w, &mut a, aim(), true, None);
    a.pack.items.belt[0] = Some(Stack::one(270));
    life.act(&mut w, &mut a, aim(), true, None);
    assert_eq!(a.progress, first);
    life.act(&mut w, &mut a, aim(), false, Some(Command::Inventory));
    assert_eq!(a.progress, 0.);
    assert!(a.mining_cell().is_none());
}

#[test]
fn replacement_and_collision_use_the_actual_destination() {
    let mut w = World::new(912);
    let mut player = rustcraft_voxel::player::Player::new(912);
    player.relocate([0.5, 116., 0.5]);
    player.yaw = 0.;
    player.pitch = 0.;
    let mut life = Life::default();
    let mut explorer = Explorer::default();
    let held = Some(Stack::one(5));
    explorer.pack.items.belt[0] = held;
    w.set(0, 117, -2, Block::Fern);
    let t = placement::target(&mut w, &player, held).unwrap();
    assert_eq!(t.destination, [0, 117, -2]);
    let aim = Aim {
        hit: Some(t.hit),
        can_place: t.clear_of(&player),
        ..aim()
    };
    life.act(&mut w, &mut explorer, aim, false, Some(Command::Use));
    assert_eq!(w.get(0, 117, -2), Block::Planks);
    w.set(0, 117, -2, Block::Stone);
    let door = placement::target(&mut w, &player, Some(Stack::one(324))).unwrap();
    assert!(door.clear_of(&player));
    player.relocate([0.5, 118., -0.5]);
    assert!(!door.clear_of(&player));
}

#[test]
fn attachments_follow_the_clicked_wall_and_drop_once_when_it_goes_away() {
    use rustcraft_survival::life::Body;
    for id in [50, 65] {
        for [x, z] in [[0, -1], [1, 0], [0, 1], [-1, 0]] {
            let mut w = World::new(915);
            let mut life = Life::default();
            let mut a = Explorer::default();
            // Solid ground is independent of the wall, even across a chunk boundary.
            w.set(0, 115, 0, Block::Stone);
            w.set(x, 116, z, Block::Stone);
            let aim = Aim {
                hit: Some(([x, 116, z], [0, 116, 0])),
                ..aim()
            };
            a.pack.items.belt[0] = Some(Stack::one(id));
            assert_eq!(
                life.act(&mut w, &mut a, aim, false, Some(Command::Use))
                    .changed,
                Some([0, 116, 0])
            );
            let b = w.get(0, 116, 0);
            assert_eq!(b.support(), Some([x, 0, z]));
            assert_eq!(b.emission(), if id == 50 { 14 } else { 0 });
            assert_eq!(placement::pick(b), Some(Stack::one(id)));
            let wall = shape::at(b, [Block::Air; 4], false).parts()[0];
            let axis = if x == 0 { 2 } else { 0 };
            if x + z == 1 {
                assert_eq!(wall.max[axis], 16);
            } else {
                assert_eq!(wall.min[axis], 0);
            }
            life.tick(&mut w, &[[2., 116., 2.]]);
            assert_eq!(w.get(0, 116, 0), b);
            life.change(&mut w, [x, 116, z], Block::Air);
            for _ in 0..4 {
                life.tick(&mut w, &[[2., 116., 2.]]);
            }
            assert_eq!(w.get(0, 116, 0), Block::Air);
            assert_eq!(
                life.entities
                    .iter()
                    .filter(|e| matches!(e.body,Body::Drop(s) if s.id==id))
                    .count(),
                1
            );
            assert!(life.nearest_light([0., 116., 0.]).is_none());
        }
    }
}

#[test]
fn invalid_support_keeps_the_stack() {
    for id in [65, 324, 330, 50] {
        let mut w = World::new(915);
        let mut a = Explorer::default();
        let mut life = Life::default();
        a.pack.items.belt[0] = Some(Stack::one(id));
        assert_eq!(
            life.act(&mut w, &mut a, aim(), false, Some(Command::Use))
                .changed,
            None
        );
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(id)));
    }
}

#[test]
fn gates_open_in_both_axes_and_keep_their_item_identity() {
    for (direction, axis) in [([0., 0., 1.], 2), ([1., 0., 0.], 0)] {
        let mut w = World::new(33);
        let mut a = Explorer::default();
        let mut life = Life::default();
        let floor = Aim { direction, ..aim() };
        w.set(0, 115, -1, Block::Stone);
        a.pack.items.belt[0] = Some(Stack::one(107));
        life.act(&mut w, &mut a, floor, false, Some(Command::Use));
        let at = Aim {
            hit: Some(([0, 116, -1], [0, 116, 0])),
            ..floor
        };
        let closed = w.get(0, 116, -1);
        let bounds = shape::at(closed, [Block::Air; 4], true).parts()[0];
        assert_eq!(bounds.min[axis], 6);
        assert_eq!(bounds.max[1], 24);
        for open in [true, false] {
            life.act(&mut w, &mut a, at, false, Some(Command::Use));
            life.tick(&mut w, &[floor.feet]);
            let b = w.get(0, 116, -1);
            assert_eq!(b.is_open_gate(), open);
            assert_eq!(placement::pick(b), Some(Stack::one(107)));
            assert_eq!(shape::at(b, [Block::Air; 4], true).parts().is_empty(), open);
            assert!(!shape::at(b, [Block::Air; 4], false).parts().is_empty());
        }
        assert_eq!(w.get(0, 116, -1), closed);
    }
}

#[test]
fn wooden_doors_keep_their_hinge_through_upper_half_interaction() {
    let mut unique = std::collections::HashSet::new();
    for direction in [[1., 0., 0.], [0., 0., 1.], [-1., 0., 0.], [0., 0., -1.]] {
        let mut w = World::new(49);
        let mut life = Life::default();
        let mut a = Explorer::default();
        w.set(0, 115, -1, Block::Stone);
        a.pack.items.belt[0] = Some(Stack::one(324));
        life.act(
            &mut w,
            &mut a,
            Aim { direction, ..aim() },
            false,
            Some(Command::Use),
        );
        let closed = w.get(0, 116, -1);
        assert!(unique.insert(closed));
        let top = Aim {
            hit: Some(([0, 117, -1], [0, 117, 0])),
            ..aim()
        };
        for open in [true, false] {
            life.act(&mut w, &mut a, top, false, Some(Command::Use));
            life.tick(&mut w, &[top.feet]);
            let lower = w.get(0, 116, -1);
            let upper = w.get(0, 117, -1);
            assert_eq!(lower.is_open_door(), open);
            assert_eq!(upper.is_open_door(), open);
            assert!(upper.is_upper_door());
            assert_eq!(
                shape::at(lower, [Block::Air; 4], true).parts(),
                shape::at(upper, [Block::Air; 4], true).parts()
            );
            assert_eq!(placement::pick(upper), Some(Stack::one(324)));
        }
        assert_eq!(w.get(0, 116, -1), closed);
    }
}
