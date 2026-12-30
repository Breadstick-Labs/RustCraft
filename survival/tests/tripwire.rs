use rustcraft_survival::{
    Stack,
    life::{Aim, Command, Explorer, Life},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World, machines::Cell, shape};

fn aim(hit: Cell, at: Cell) -> Aim {
    Aim {
        feet: [0.5, 110., 2.5],
        direction: [0., -0.5, -0.866],
        slot: 0,
        hit: Some((hit, at)),
        can_place: true,
    }
}

#[test]
fn tripwire_placement_uses_hooks_and_string_in_both_modes() {
    for mode in [Mode::Survival, Mode::Creative] {
        for (id, launch, face) in [(642, 247, [0, 0, -1]), (287, 248, [0, -1, 0])] {
            let mut world = World::new(64);
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.mode = mode;
            let stack = Stack::one(id);
            actor.pack.items.belt[0] = Some(stack);
            let at = [0, 110, 0];
            let [x, y, z] = face;
            let anchor = [x, 110 + y, z];
            world.set(x, 110 + y, z, Block::Stone);
            let target = aim(anchor, at);
            assert_eq!(
                life.act(&mut world, &mut actor, target, false, Some(Command::Use))
                    .changed,
                Some(at),
                "{id} {mode:?}"
            );
            assert_eq!(
                actor.pack.items.belt[0],
                (mode == Mode::Creative).then_some(stack)
            );
            let placed = world.get(0, 110, 0);
            assert_eq!(placed.launch_id(), launch);
            assert_eq!(placed.support(), (id == 642).then_some(face));
            assert_eq!(placement::pick(placed), Some(stack));
            assert!(shape::at(placed, [Block::Air; 4], true).parts().is_empty());
            assert!(shape::at(placed, [Block::Air; 4], false).bounds().is_some());
            assert!(placement::block(Stack { meta: 1, ..stack }).is_none());
        }
    }
}

const fn row(x: i32) -> Cell {
    [x, 110, 0]
}

fn place(life: &mut Life, world: &mut World, at: Cell, support: Cell, id: u16) {
    let [x, y, z] = support;
    world.set(x, y, z, Block::Stone);
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(id));
    assert_eq!(
        life.act(
            world,
            &mut actor,
            aim(support, at),
            false,
            Some(Command::Use)
        )
        .changed,
        Some(at),
        "{id} {at:?}"
    );
}

fn line(count: i32) -> (Life, World) {
    let mut w = World::new(64);
    let mut life = Life::default();
    place(&mut life, &mut w, row(15), row(14), 642);
    place(&mut life, &mut w, row(16 + count), row(17 + count), 642);
    // Close the gap last, with hooks and wire in different chunks.
    for x in (16..16 + count).rev() {
        place(&mut life, &mut w, row(x), [x, 109, 0], 287);
    }
    (life, w)
}

fn reload(life: &mut Life, w: &mut World) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

#[test]
fn only_hooks_sound_once_per_published_edge_even_across_reload() {
    use rustcraft_voxel::machines::DeviceSound::{self, *};
    let heard = |life: &Life| {
        let mut sounds: Vec<_> = life
            .machines
            .audible_devices(life.time, [16.5, 110., 0.5])
            .filter(|e| e.tick == life.time)
            .map(|e| (e.at, e.sound))
            .collect();
        sounds.sort_by_key(|s| s.0);
        sounds
    };
    let both = |sound: DeviceSound| [(row(15), sound), (row(17), sound)];
    let (mut life, mut world) = line(1);
    life.tick(&mut world, &[]);
    assert_eq!(heard(&life), both(TripwireAttach));
    life.tick(&mut world, &[[16.5, 110., 0.5]]);
    assert_eq!(heard(&life), both(TripwireClick(true)));
    reload(&mut life, &mut world);
    for _ in 1..10 {
        life.tick(&mut world, &[]);
        assert!(heard(&life).is_empty());
    }
    life.tick(&mut world, &[]);
    assert_eq!(heard(&life), both(TripwireClick(false)));
    mine(&mut life, &mut world, row(15), false);
    life.tick(&mut world, &[]);
    assert_eq!(heard(&life), [(row(17), TripwireDetach)]);
    life.tick(&mut world, &[[16.5, 110., 0.5]]);
    assert!(heard(&life).is_empty());

    for shears in [true, false] {
        let (mut life, mut world) = line(1);
        life.tick(&mut world, &[]);
        mine(&mut life, &mut world, row(16), shears);
        for elapsed in 0..=11 {
            life.tick(&mut world, &[]);
            match (elapsed, shears) {
                (0, true) => assert_eq!(heard(&life), both(TripwireDetach)),
                (0, false) => assert_eq!(heard(&life), both(TripwireClick(true))),
                (10, false) => assert_eq!(heard(&life), both(TripwireClick(false))),
                _ => assert!(heard(&life).is_empty()),
            }
        }
    }
}

#[test]
fn only_one_to_forty_continuous_strings_between_opposing_hooks_attach() {
    for count in [0, 1, 40, 41] {
        let (mut life, mut w) = line(count);
        life.tick(&mut w, &[]);
        let valid = (1..=40).contains(&count);
        for x in 15..=16 + count {
            assert_eq!(w.get(x, 110, 0).tripwire_attached(), valid, "{count} {x}");
        }
        life.tick(&mut w, &[[16.5, 110., 0.5]]);
        for x in [15, 16 + count] {
            assert_eq!(life.machines.signal(row(x)), if valid { 15 } else { 0 });
        }
    }
    let (mut life, mut w) = line(1);
    let hook = Block::TripwireHook;
    w.set(17, 110, -1, Block::Stone);
    w.set(17, 110, 0, hook);
    life.machines
        .edit(&mut w, row(17), [1., 0., 0.], [0, 0, -1]);
    life.tick(&mut w, &[[16.5, 110., 0.5]]);
    for x in 15..=17 {
        assert!(!w.get(x, 110, 0).tripwire_attached());
        assert_eq!(life.machines.signal(row(x)), 0);
    }
    assert!(w.get(16, 110, 0).tripwire_powered());
}

#[test]
fn contact_is_sampled_on_the_tenth_tick_and_only_hooks_and_their_mounts_power_loads() {
    let (mut life, mut w) = line(40);
    for p in [row(13), [15, 109, 0], [15, 111, 0], [20, 110, 1], row(58)] {
        let [x, y, z] = p;
        let b = if x == 15 && y == 109 {
            Block::RedstoneWire
        } else {
            Block::Tideglass
        };
        if b == Block::RedstoneWire {
            w.set(x, y - 1, z, Block::Stone);
        }
        w.set(x, y, z, b);
        life.machines.edit(&mut w, p, [0.; 3], [0, -1, 0]);
    }
    let contact = [20.5, 110., 0.5];
    // Hook contact and touching the top of taut wire are insufficient.
    life.tick(&mut w, &[[15.5, 110., 0.5], [20.5, 110. + 5. / 32., 0.5]]);
    assert_eq!(life.machines.signal(row(15)), 0);
    life.tick(&mut w, &[contact]);
    for elapsed in 0..=20 {
        if elapsed == 5 {
            reload(&mut life, &mut w);
        }
        if elapsed != 0 {
            life.tick(
                &mut w,
                if elapsed == 10 {
                    std::slice::from_ref(&contact)
                } else {
                    &[]
                },
            );
        }
        let on = elapsed < 20;
        for p in [
            row(15),
            row(56),
            row(13),
            [15, 109, 0],
            [15, 111, 0],
            row(58),
        ] {
            assert_eq!(
                life.machines.signal(p),
                if on { 15 } else { 0 },
                "{p:?} {elapsed}"
            );
        }
        for x in [15, 20, 56] {
            assert_eq!(w.get(x, 110, 0).tripwire_powered(), on);
        }
        assert_eq!(life.machines.signal(row(20)), 0);
        assert_eq!(life.machines.signal([20, 110, 1]), 0);
    }
}

fn mine(life: &mut Life, w: &mut World, p: Cell, shears: bool) {
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = shears.then_some(Stack::one(359));
    let result = life.act(
        w,
        &mut actor,
        aim(p, [p[0], 111, p[2]]),
        true,
        Some(Command::Attack),
    );
    assert_eq!(result.changed, Some(p));
}

fn drops(life: &Life) -> Vec<Stack> {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            rustcraft_survival::life::Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect()
}

#[test]
fn breaking_wire_pulses_both_ends_across_a_save_unless_sheared() {
    for shears in [false, true] {
        let (mut life, mut w) = line(5);
        // Both repeaters face south. Only one has the hook at its input.
        for z in [-1, 1] {
            w.set(15, 109, z, Block::Stone);
            w.set(15, 110, z, Block::Repeater);
            life.machines
                .edit(&mut w, [15, 110, z], [0., 0., 1.], [0, -1, 0]);
        }
        life.tick(&mut w, &[]);
        mine(&mut life, &mut w, row(18), shears);
        assert_eq!(drops(&life), [Stack::one(287)]);
        reload(&mut life, &mut w);
        for elapsed in 0..=12 {
            if elapsed == 4 {
                reload(&mut life, &mut w);
            }
            life.tick(&mut w, &[]);
            assert_eq!(life.machines.signal([15, 110, -1]), 0);
            assert_eq!(
                life.machines.signal([15, 110, 1]),
                if !shears && (2..12).contains(&elapsed) {
                    15
                } else {
                    0
                }
            );
            for x in [15, 21] {
                let on = !shears && elapsed < 10;
                assert_eq!(
                    life.machines.signal(row(x)),
                    if on { 15 } else { 0 },
                    "{shears} {elapsed}"
                );
                assert_eq!(w.get(x, 110, 0).tripwire_powered(), on);
            }
            for x in [16, 17, 19, 20] {
                assert_eq!(
                    w.get(x, 110, 0).tripwire_attached(),
                    !shears && elapsed < 10
                );
            }
        }
    }
}

#[test]
fn previously_saved_break_without_a_span_still_releases_both_hooks() {
    let (mut life, mut w) = line(1);
    life.tick(&mut w, &[]);
    mine(&mut life, &mut w, row(16), false);
    life.tick(&mut w, &[]);
    let mut saved = serde_json::to_value(&life.machines).unwrap();
    for entry in saved["nodes"].as_array_mut().unwrap() {
        if entry[1]["id"] == 247 {
            entry[1]["setting"] = 0.into();
        }
    }
    life.machines = serde_json::from_value(saved).unwrap();
    for elapsed in 1..=10 {
        life.tick(&mut w, &[]);
        for x in [15, 17] {
            assert_eq!(
                life.machines.signal(row(x)),
                if elapsed < 10 { 15 } else { 0 }
            );
        }
    }
}

#[test]
fn reconnecting_the_gap_or_removing_a_hook_rechecks_the_saved_break_early() {
    for reconnect in [false, true] {
        let (mut life, mut w) = line(5);
        life.tick(&mut w, &[]);
        assert!(life.change(&mut w, row(18), Block::Air));
        life.tick(&mut w, &[]);
        assert_eq!(life.machines.signal(row(21)), 15);
        reload(&mut life, &mut w);
        if reconnect {
            place(&mut life, &mut w, row(18), [18, 109, 0], 287);
        } else {
            mine(&mut life, &mut w, row(15), false);
        }
        for _ in 0..=10 {
            life.tick(&mut w, &[]);
            for x in [15, 21] {
                assert_eq!(life.machines.signal(row(x)), 0);
            }
            for x in 15..=21 {
                assert_eq!(w.get(x, 110, 0).tripwire_attached(), reconnect, "x={x}");
            }
        }
        if reconnect {
            life.tick(&mut w, &[[18.5, 110., 0.5]]);
            assert_eq!(life.machines.signal(row(15)), 15);
            assert_eq!(life.machines.signal(row(21)), 15);
        }
    }
}

#[test]
fn expired_cut_slackens_just_one_axis_and_preserves_the_replacement() {
    let (mut life, mut w) = line(3);
    for z in [-1, 1] {
        place(&mut life, &mut w, [17, 110, z], [17, 109, z], 287);
        place(&mut life, &mut w, [17, 110, z * 2], [17, 110, z * 3], 642);
    }
    life.tick(&mut w, &[]);
    assert!(life.change(&mut w, row(16), Block::Stone));
    for elapsed in 0..=10 {
        life.tick(&mut w, &[]);
        assert_eq!(w.get(16, 110, 0), Block::Stone);
        assert_eq!(w.get(18, 110, 0).tripwire_attached(), elapsed < 10);
        for z in -2..=2 {
            assert!(w.get(17, 110, z).tripwire_attached());
        }
    }
}

#[test]
fn replacing_string_without_a_drop_still_tells_both_hooks() {
    let (mut life, mut w) = line(40);
    life.tick(&mut w, &[]);
    assert!(life.change(&mut w, row(40), Block::Stone));
    for elapsed in 0..=10 {
        life.tick(&mut w, &[]);
        for x in [15, 56] {
            assert_eq!(
                life.machines.signal(row(x)),
                if elapsed < 10 { 15 } else { 0 }
            );
        }
    }
    assert!(drops(&life).is_empty());
}

#[test]
fn a_lost_mount_or_hook_never_pulses_and_string_needs_no_floor() {
    for support in [true, false] {
        let (mut life, mut w) = line(1);
        life.tick(&mut w, &[]);
        assert!(life.change(&mut w, [16, 109, 0], Block::Air));
        life.tick(&mut w, &[]);
        assert_eq!(w.get(16, 110, 0), Block::AttachedTripwire);
        if support {
            assert!(life.change(&mut w, row(14), Block::Air));
        } else {
            mine(&mut life, &mut w, row(15), false);
        }
        life.tick(&mut w, &[]);
        assert_eq!(w.get(15, 110, 0), Block::Air);
        assert_eq!(drops(&life), [Stack::one(642)]);
        assert_eq!(w.get(16, 110, 0), Block::Tripwire);
        assert_eq!(life.machines.signal(row(17)), 0);
        assert!(!w.get(17, 110, 0).tripwire_attached());
    }
}

#[test]
fn crossed_lines_sample_items_and_mobs_and_retain_independent_attachment() {
    use rustcraft_survival::life::{Body, Creature};
    for body in [Body::Drop(Stack::one(4)), Body::Creature(Creature::Chicken)] {
        let (mut life, mut w) = line(3);
        for z in [-1, 1] {
            place(&mut life, &mut w, [17, 110, z], [17, 109, z], 287);
            place(&mut life, &mut w, [17, 110, z * 2], [17, 110, z * 3], 642);
        }
        life.entity([17.5, 110., 0.5], body, 1);
        life.tick(&mut w, &[]);
        for p in [row(15), row(19), [17, 110, -2], [17, 110, 2]] {
            assert_eq!(life.machines.signal(p), 15, "{p:?} {body:?}");
        }
        mine(&mut life, &mut w, row(16), true);
        life.tick(&mut w, &[]);
        for x in [15, 19] {
            assert_eq!(life.machines.signal(row(x)), 0);
        }
        assert!(w.get(17, 110, 0).tripwire_attached());
        assert!(!w.get(18, 110, 0).tripwire_attached());
        for z in [-2, 2] {
            assert_eq!(life.machines.signal([17, 110, z]), 15);
        }
    }
}

#[test]
fn hook_mounts_require_a_full_side_and_pick_the_same_item_in_all_poses() {
    for (face, block, ok) in [
        ([0, -1, 0], Block::Stone, false),
        ([0, 1, 0], Block::Stone, false),
        ([1, 0, 0], Block::Air, false),
        ([1, 0, 0], Block::OakSlab, false),
        ([1, 0, 0], Block::Stone, true),
        ([-1, 0, 0], Block::Stone, true),
        ([0, 0, 1], Block::Stone, true),
        ([0, 0, -1], Block::Stone, true),
    ] {
        let [x, y, z] = face;
        let mut life = Life::default();
        let mut w = World::new(64);
        let mut actor = Explorer::default();
        let item = Stack::one(642);
        actor.pack.items.belt[0] = Some(item);
        w.set(x, 110 + y, z, block);
        let action = life.act(
            &mut w,
            &mut actor,
            aim([x, 110 + y, z], row(0)),
            false,
            Some(Command::Use),
        );
        assert_eq!(action.changed, ok.then_some(row(0)));
        assert_eq!(actor.pack.items.belt[0], (!ok).then_some(item));
        if ok {
            let hook = w.get(0, 110, 0);
            for (attached, powered) in [(false, false), (true, false), (true, true)] {
                let pose = hook.with_tripwire_state(attached, powered);
                assert_eq!(pose.support(), Some(face));
                assert_eq!(placement::pick(pose), Some(item));
                let bounds = shape::at(pose, [Block::Air; 4], false).bounds().unwrap();
                let axis = if x != 0 { 0 } else { 2 };
                if face[axis] > 0 {
                    assert_eq!(bounds.max[axis], 16)
                } else {
                    assert_eq!(bounds.min[axis], 0)
                }
            }
        }
    }
}

#[test]
fn water_and_pistons_recover_parts_but_lava_consumes_them() {
    for x in [15, 16] {
        let id = if x == 15 { 642 } else { 287 };
        for source in [Block::Water, Block::Lava, Block::Piston] {
            let (mut life, mut w) = line(1);
            life.tick(&mut w, &[]);
            if source == Block::Piston {
                let lever = [x, 110, -2];
                w.set(x, 109, -2, Block::Stone);
                for (p, b) in [([x, 110, -1], source), (lever, Block::Lever)] {
                    w.set(p[0], p[1], p[2], b);
                    life.machines.edit(&mut w, p, [0., 0., 1.], [0, -1, 0]);
                }
                assert!(life.machines.interact(&mut w, lever, life.time));
            } else {
                assert!(life.change(&mut w, row(x), source));
            }
            life.tick(&mut w, &[]);
            assert_eq!(
                drops(&life),
                if source == Block::Lava {
                    vec![]
                } else {
                    vec![Stack::one(id)]
                },
                "{source:?} {x}"
            );
            assert_eq!(
                life.machines.signal(row(17)),
                if x == 16 { 15 } else { 0 },
                "{source:?} {x}"
            );
        }
    }
}

#[test]
fn hook_crafting_and_trapped_chest_still_use_the_same_stack() {
    use rustcraft_survival::CraftGrid;
    let mut grid = CraftGrid::default();
    for (slot, id) in [(0, 265), (3, 280), (6, 5)] {
        grid.slots[slot] = Some(Stack::one(id));
    }
    assert_eq!(
        grid.result(true),
        Some(Stack {
            count: 2,
            ..Stack::one(642)
        })
    );
    let mut grid = CraftGrid::default();
    grid.slots[0] = Some(Stack::one(642));
    grid.slots[1] = Some(Stack::one(54));
    assert_eq!(grid.result(false), Some(Stack::one(239)));
}

#[test]
fn tripwire_ignores_items_clipped_into_a_wall_but_accepts_flush_contact() {
    use rustcraft_survival::life::Body;
    for (z, signal) in [(1.0625, 0), (0.9375, 0), (0.875, 15)] {
        let (mut life, mut w) = line(1);
        w.set(16, 110, 1, Block::Stone);
        life.entity([16.5, 110., z], Body::Drop(Stack::one(4)), 1);
        life.tick(&mut w, &[]);
        assert_eq!(life.machines.signal(row(15)), signal, "z={z}");
        assert_eq!(life.machines.signal(row(17)), signal, "z={z}");
    }
}

#[test]
fn cutting_a_crossing_pulses_both_axes_even_if_one_is_already_live() {
    let (mut life, mut w) = line(3);
    for z in [-1, 1] {
        place(&mut life, &mut w, [17, 110, z], [17, 109, z], 287);
        place(&mut life, &mut w, [17, 110, z * 2], [17, 110, z * 3], 642);
    }
    life.tick(&mut w, &[[16.5, 110., 0.5]]);
    for x in [15, 19] {
        assert_eq!(life.machines.signal(row(x)), 15);
    }
    for z in [-2, 2] {
        assert_eq!(life.machines.signal([17, 110, z]), 0);
    }
    mine(&mut life, &mut w, row(17), false);
    reload(&mut life, &mut w);
    for elapsed in 0..=10 {
        life.tick(&mut w, &[]);
        for p in [row(15), row(19), [17, 110, -2], [17, 110, 2]] {
            assert_eq!(life.machines.signal(p), if elapsed < 10 { 15 } else { 0 });
        }
        for [x, y, z] in [row(16), row(18), [17, 110, -1], [17, 110, 1]] {
            assert_eq!(w.get(x, y, z).tripwire_attached(), elapsed < 10);
        }
    }
}

#[test]
fn unloaded_tripwire_edges_publish_without_regenerating_distant_builds() {
    use rustcraft_voxel::{ChunkPos, machines::PressureBody};
    let (mut life, mut w) = line(40);
    for _ in 0..5 {
        life.tick(&mut w, &[]);
        life.take_changes();
    }
    w.set(56, 116, 1, Block::Glass);
    reload(&mut life, &mut w);
    let before = w.snapshot();
    assert_eq!(w.loaded_count(), 0);
    life.machines
        .press(&w, [32.5, 110., 0.5], PressureBody::Player, life.time + 1);
    for elapsed in 0..=11 {
        life.tick(&mut w, &[]);
        let changed = life.take_changes();
        if matches!(elapsed, 0 | 10) {
            assert_eq!(changed, [row(15), row(32), row(56)]);
        } else {
            assert!(changed.is_empty());
        }
        assert_eq!(w.loaded_count(), 0, "elapsed {elapsed}");
        for x in [15, 32, 56] {
            let block = w.edited_block(row(x)).unwrap();
            assert!(block.tripwire_attached());
            assert_eq!(block.tripwire_powered(), elapsed < 10);
        }
        if elapsed == 1 {
            reload(&mut life, &mut w);
        }
    }

    let mut bytes = Vec::new();
    before.write_to(&mut bytes).unwrap();
    let mut control = World::from_bytes(&bytes).unwrap();
    for x in [15, 32, 56] {
        assert!(!control.get(x, 110, 0).tripwire_powered());
        assert_eq!(control.get(x, 110, 0), w.get(x, 110, 0));
        let pos = ChunkPos::at(x, 0);
        assert_eq!(
            control.column(pos).occupied_height(),
            w.column(pos).occupied_height()
        );
    }
    assert_eq!(w.get(56, 116, 1), Block::Glass);
}

#[test]
fn a_sensor_tuned_to_shears_hears_a_disarmed_cut_but_not_a_plain_break() {
    for shears in [false, true] {
        let (mut life, mut w) = line(1);
        life.tick(&mut w, &[]);
        let tuned = [16, 110, -1];
        let source = [16, 110, -2];
        let normal = [16, 110, 1];
        w.set(16, 110, -2, Block::target(6));
        life.machines.edit(&mut w, source, [1., 0., 0.], [0, -1, 0]);
        assert_eq!(life.machines.signal(source), 6);
        w.set(16, 110, -1, Block::CalibratedSculkSensor);
        w.set(16, 110, 1, Block::SculkSensor);
        mine(&mut life, &mut w, row(16), shears);
        assert_eq!(drops(&life), [Stack::one(287)]);
        life.machines.tick(&mut w, life.time + 1);
        assert_eq!(
            life.machines.sculk_frequency(tuned),
            if shears { 6 } else { 0 }
        );
        assert_eq!(life.machines.sculk_frequency(normal), 12);
        assert_eq!(life.machines.signal(row(15)), if shears { 0 } else { 15 });
    }
}
