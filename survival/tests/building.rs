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
                feet: [x as f32 + 0.5, 116., z as f32 - 1.5],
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
    for id in [50, 65, 96] {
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
            let wall = if id == 96 {
                assert_eq!(shape::at(b, [Block::Air; 4], true).parts()[0].max[1], 3);
                let toggle = Aim {
                    hit: Some(([0, 116, 0], [0, 117, 0])),
                    ..aim
                };
                life.act(&mut w, &mut a, toggle, false, Some(Command::Use));
                life.tick(&mut w, &[aim.feet]);
                let open = w.get(0, 116, 0);
                assert!(open.is_open_trapdoor());
                assert_eq!(open.support(), b.support());
                assert_eq!(placement::pick(open), Some(Stack::one(96)));
                life.act(&mut w, &mut a, toggle, false, Some(Command::Use));
                shape::at(open, [Block::Air; 4], true).parts()[0]
            } else {
                shape::at(b, [Block::Air; 4], false).parts()[0]
            };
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
    for id in [65, 324, 330, 50, 96, 355] {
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

#[test]
fn beds_require_two_clear_supported_cells_and_drop_once_from_either_end() {
    use rustcraft_survival::life::Body;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("beds.rcv");
    for [x, z] in [[0, -1], [1, 0], [0, 1], [-1, 0]] {
        let foot = [0, 116, 0];
        let head = [x, 116, z];
        let place = Aim {
            hit: Some(([0, 115, 0], foot)),
            direction: [x as f32, -0.6, z as f32],
            ..aim()
        };
        for (destroy, meta) in [foot, head]
            .into_iter()
            .flat_map(|p| (0..16).map(move |meta| (p, meta)))
        {
            let item = Stack {
                meta,
                ..Stack::one(355)
            };
            let mut life = Life::default();
            let mut a = Explorer::default();
            let mut w = World::new(33);
            w.set(0, 115, 0, Block::Planks);
            w.set(x, 115, z, Block::Air);
            a.pack.items.belt[0] = Some(item);
            for blocked in [false, true] {
                if blocked {
                    w.set(x, 115, z, Block::Planks);
                    w.set(x, 116, z, Block::Bricks);
                }
                assert!(
                    life.act(&mut w, &mut a, place, false, Some(Command::Use))
                        .changed
                        .is_none()
                );
                assert_eq!(w.get(0, 116, 0), Block::Air);
                assert_eq!(a.pack.items.belt[0], Some(item));
            }
            w.set(x, 116, z, Block::Air);
            assert_eq!(
                life.act(&mut w, &mut a, place, false, Some(Command::Use))
                    .changed,
                Some(foot)
            );
            assert!(a.pack.items.belt[0].is_none());
            w.save(&path).unwrap();
            let mut w = World::load(&path).unwrap();
            let base = w.get(0, 116, 0);
            let pillow = w.get(x, 116, z);
            assert!(pillow.is_bed_head());
            assert_eq!(base.bed_partner(foot), Some((head, pillow)));
            assert_eq!(pillow.bed_partner(head), Some((foot, base)));
            assert_eq!(placement::pick(base), Some(item));
            assert_eq!(placement::pick(pillow), Some(item));
            let changes = life.take_changes();
            assert!(changes.contains(&foot) && changes.contains(&head));
            life.set_world_time(15_000);
            let at = Aim {
                hit: Some((destroy, [destroy[0], 117, destroy[2]])),
                ..place
            };
            let mut picker = Explorer::default();
            picker.mode = Mode::Creative;
            life.act(&mut w, &mut picker, at, false, Some(Command::PickBlock));
            assert_eq!(picker.pack.items.belt[0], Some(item));
            life.act(&mut w, &mut a, at, false, Some(Command::Use));
            assert!(a.interaction.resting());
            assert!(life.night());
            for _ in 0..101 {
                life.time += 1;
                life.act(&mut w, &mut a, at, false, None);
            }
            assert_eq!(a.bed, Some(head));
            assert!(!life.night());
            for _ in 0..12 {
                life.act(&mut w, &mut a, at, true, None);
            }
            assert_eq!(w.get(0, 116, 0), Block::Air);
            assert_eq!(w.get(x, 116, z), Block::Air);
            assert_eq!(
                life.entities
                    .iter()
                    .filter_map(|e| match e.body {
                        Body::Drop(s) => Some(s),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
                [item]
            );
        }
    }
}
#[test]
fn paired_beds_survive_a_column_boundary_and_losing_support_preserves_neighbors() {
    use rustcraft_survival::life::Body;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bunks.rcv");
    let mut w = World::new(33);
    for x in -1..=2 {
        w.set(x, 115, 0, Block::Stone);
    }
    w.set(0, 116, 0, Block::BedFootWest);
    w.set(-1, 116, 0, Block::BedHeadWest);
    w.set(1, 116, 0, Block::Bed);
    w.set(2, 116, 0, Block::OpenTrapdoor);
    w.save(&path).unwrap();
    let mut w = World::load(&path).unwrap();
    assert_eq!(w.get(-1, 116, 0), Block::BedHeadWest);
    let mut life = Life::default();
    life.change(&mut w, [-1, 115, 0], Block::Air);
    for _ in 0..5 {
        life.tick(&mut w, &[aim().feet]);
    }
    assert_eq!(w.get(-1, 116, 0), Block::Air);
    assert_eq!(w.get(0, 116, 0), Block::Air);
    assert_eq!(
        life.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s.id == 355))
            .count(),
        1
    );
    assert_eq!(w.get(1, 116, 0), Block::Bed);
    assert_eq!(w.get(2, 116, 0), Block::OpenTrapdoor);
    w.set(0, 116, 0, Block::BedFootEast);
    life.change(&mut w, [0, 116, 0], Block::Air);
    assert_eq!(w.get(1, 116, 0), Block::Bed);
}
#[test]
fn cracks_follow_the_selected_door_half() {
    let mut w = World::new(33);
    let mut life = Life::default();
    let mut a = Explorer::default();
    w.set(0, 115, -1, Block::Stone);
    a.pack.items.belt[0] = Some(Stack::one(324));
    life.act(&mut w, &mut a, aim(), false, Some(Command::Use));
    for y in [117, 116, 117] {
        let hit = [0, y, -1];
        let at = Aim {
            hit: Some((hit, [0, y, 0])),
            ..aim()
        };
        life.act(&mut w, &mut a, at, true, None);
        assert_eq!(a.mining_cell(), Some(hit));
        assert!(a.progress > 0.);
    }
}

#[test]
fn heating_and_cooling_keep_the_furnace_facing_and_leave_its_slots_accessible() {
    use rustcraft_survival::{
        Slot,
        life::{Body, Station},
    };
    for [x, z] in [[0, -1], [1, 0], [0, 1], [-1, 0]] {
        let mut w = World::new(33);
        let mut life = Life::default();
        let mut a = Explorer::default();
        w.set(0, 115, -1, Block::Stone);
        let p = [0, 116, -1];
        let place = Aim {
            direction: [x as f32, -0.1, z as f32],
            ..aim()
        };
        a.pack.items.belt[0] = Some(Stack::one(61));
        life.act(&mut w, &mut a, place, false, Some(Command::Use));
        let cold = w.get(0, 116, -1);
        assert_eq!(cold.furnace_front(), Some([-x, 0, -z]));
        let interact = Aim {
            hit: Some((p, [0, 117, -1])),
            ..place
        };
        life.act(&mut w, &mut a, interact, false, Some(Command::Use));
        for (id, slot) in [(17, Slot::SmeltInput), (5, Slot::Fuel)] {
            a.pack.cursor = Some(Stack::one(id));
            life.act(
                &mut w,
                &mut a,
                interact,
                false,
                Some(Command::Click(slot, false)),
            );
            assert!(a.pack.cursor.is_none());
        }
        life.take_changes();
        life.tick(&mut w, &[]);
        let lit = w.get(0, 116, -1);
        assert_eq!(lit.emission(), 13);
        assert_eq!(lit, cold.furnace_state(true));
        assert!(life.take_changes().contains(&p));
        assert_eq!(placement::pick(lit), Some(Stack::one(61)));
        life.act(&mut w, &mut a, interact, false, Some(Command::Close));
        life.act(&mut w, &mut a, interact, false, Some(Command::Use));
        assert!(matches!(a.station, Station::Furnace(at) if at == p));
        // One build is dismantled while cooking. No inventory may linger at the old site.
        if x == 1 {
            assert!(life.change(&mut w, p, Block::Air));
            assert!(life.furnace_at(p).is_none());
            assert!(
                life.entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Drop(s) if s.id == 17))
            );
        } else {
            let left = life.furnace_at(p).unwrap().burn_left;
            for _ in 0..left {
                life.tick(&mut w, &[]);
            }
            assert_eq!(w.get(0, 116, -1), cold);
            assert_eq!(life.furnace_at(p).unwrap().output.unwrap().id, 263);
            assert!(life.take_changes().contains(&p));
        }
    }
}
