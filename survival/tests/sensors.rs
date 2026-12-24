use rustcraft_survival::{CraftGrid, Stack, creative, harvest, item, placement};
use rustcraft_voxel::{
    Block, Generator, World,
    machines::{Cell, Machines},
};

const P: Cell = [0, 115, 0];
const EAST: Cell = [1, 0, 0];

fn put(w: &mut World, m: &mut Machines, p: Cell, b: Block) {
    w.set(p[0], p[1], p[2], b);
    m.edit(w, p, [1., 0., 0.], [0, -1, 0]);
}
fn tick(w: &mut World, m: &mut Machines, from: u64, to: u64) {
    for t in from..=to {
        m.tick(w, t);
    }
}

#[test]
fn only_portable_forms_craft_pick_and_drop() {
    for (id, inputs, poses) in [
        (4284, [0, 76, 0, 76, 560, 76, 1, 1, 1], 16),
        (4285, [20, 20, 20, 560, 560, 560, 138, 138, 138], 32),
        (4286, [4, 4, 4, 331, 331, 560, 4, 4, 4], 12),
        (4287, [0, 331, 0, 331, 4099, 331, 0, 331, 0], 16),
    ] {
        let mut grid = CraftGrid {
            slots: inputs.map(|i| (i != 0).then(|| Stack::one(i))),
        };
        if id == 4285 {
            grid.slots[7].as_mut().unwrap().meta = 1;
            grid.slots[8].as_mut().unwrap().meta = 2;
        }
        let out = Some(Stack::one(id));
        assert_eq!(grid.result(true), out);
        assert_eq!(grid.result(false), None);
        grid.slots[4] = Some(Stack::one(3));
        assert_eq!(grid.result(true), None);
        assert_eq!(item(id).unwrap().limit, 64);
        let key = ["comparator", "daylight_detector", "observer", "target"][usize::from(id - 4284)];
        let (index, stack, _) = creative::search(key)
            .find(|(_, stack, _)| stack.id == id)
            .unwrap();
        assert_eq!(creative::key(usize::from(index)), Some(key));
        assert_eq!(stack.count, 64);
        assert_eq!(placement::block(stack), Block::from_launch_id(id));
        assert_eq!(Block::from_item(id, 0), Block::from_launch_id(id));
        assert_eq!(Block::from_item(id, 1), None);
        assert!(
            !Stack {
                id,
                meta: 1,
                count: 1
            }
            .valid()
        );
        let forms = Block::ALL.iter().filter(|b| b.launch_id() == id);
        assert_eq!(forms.clone().count(), poses);
        for &b in forms {
            assert_eq!(placement::pick(b), out);
        }
        assert_eq!(harvest(id, 257, false, true).unwrap().drop, out);
        assert_eq!(
            harvest(id, 0, false, true).unwrap().drop,
            if id == 4286 { None } else { out }
        );
    }
}

#[test]
fn a_static_redstone_block_overrides_the_comparator_from_either_side() {
    for z in [-1, 1] {
        let (mut w, mut m) = (World::new(11), Machines::default());
        w.set(0, 115, z, Block::RedstoneBlock);
        put(&mut w, &mut m, [-1, 115, 0], Block::cake(5));
        put(&mut w, &mut m, P, Block::Comparator);
        tick(&mut w, &mut m, 0, 3);
        assert_eq!(m.signal(P), 0);
        put(&mut w, &mut m, [0, 115, z], Block::Air);
        tick(&mut w, &mut m, 4, 7);
        assert_eq!(m.signal(P), 10);
        put(&mut w, &mut m, [0, 115, z], Block::RedstoneBlock);
        tick(&mut w, &mut m, 8, 11);
        assert_eq!(m.signal(P), 0);
    }
}
#[test]
fn a_comparator_reads_two_per_slice_from_plain_and_decorated_cakes() {
    let (mut w, mut m) = (World::new(11), Machines::default());
    put(&mut w, &mut m, P, Block::Comparator);
    let mut now = 0;
    let mut check = |cake, expected| {
        put(&mut w, &mut m, [-1, 115, 0], cake);
        tick(&mut w, &mut m, now, now + 3);
        assert_eq!(m.signal(P), expected, "{cake:?}");
        now += 4;
    };
    for id in 4200..=4216 {
        for lit in [false, true] {
            check(Block::candle_cake(id, lit).unwrap(), 14);
            check(Block::CakeSix, 12);
        }
    }
    for remaining in (0..=7).rev() {
        check(Block::cake(remaining), 2 * remaining);
    }
}

#[test]
fn a_statue_reports_its_pose_across_finishes_and_water() {
    let (mut w, mut m) = (World::new(11), Machines::default());
    put(&mut w, &mut m, P, Block::Comparator);
    let mut now = 0;
    for finish in 0..8 {
        for wet in [false, true] {
            for turn in 0..4 {
                for (pose, expected) in [(0, 1), (1, 2), (2, 3), (3, 4)] {
                    let block = rustcraft_voxel::CopperStatue {
                        finish,
                        pose,
                        turn,
                        wet,
                    }
                    .block()
                    .unwrap();
                    put(&mut w, &mut m, [-1, 115, 0], block);
                    tick(&mut w, &mut m, now, now + 3);
                    assert_eq!(m.signal(P), expected, "{block:?}");
                    now += 4;
                }
            }
        }
    }
    put(&mut w, &mut m, [-1, 115, 0], Block::Air);
    tick(&mut w, &mut m, now, now + 3);
    assert_eq!(m.signal(P), 0);
}

#[test]
fn comparator_uses_maximum_of_either_side_and_two_tick_delay() {
    let (mut w, mut m) = (World::new(11), Machines::default());
    let rear = [-1, 115, 0];
    let front = [1, 115, 0];
    put(&mut w, &mut m, rear, Block::cake(5));
    put(&mut w, &mut m, P, Block::Comparator);
    put(&mut w, &mut m, front, Block::RedstoneWire);
    for (z, frac) in [(2, 0.25), (-2, 0.15)] {
        put(&mut w, &mut m, [0, 115, z / 2], Block::RedstoneWire);
        let p = [0, 115, z];
        put(&mut w, &mut m, p, Block::Target);
        assert!(m.hit_target(&mut w, p, [0., 115.5, z as f32 + frac], true, 0));
    }
    tick(&mut w, &mut m, 0, 1);
    assert_eq!(m.signal(front), 0);
    assert_eq!(m.signal([0, 115, 1]), 8);
    assert_eq!(m.signal([0, 115, -1]), 5);
    m.tick(&mut w, 2);
    assert_eq!(m.signal(front), 10);
    assert!(m.interact(&mut w, P, 3));
    tick(&mut w, &mut m, 3, 4);
    assert_eq!(m.signal(front), 10);
    m.tick(&mut w, 5);
    assert_eq!(m.signal(front), 2);
    assert!(m.interact(&mut w, P, 6));
    put(&mut w, &mut m, rear, Block::cake(4));
    tick(&mut w, &mut m, 6, 8);
    assert_eq!(m.signal(front), 8);
    put(&mut w, &mut m, rear, Block::cauldron(3));
    tick(&mut w, &mut m, 9, 11);
    assert_eq!(m.signal(front), 0);
    assert_eq!(w.get(0, 115, 0), Block::comparator(EAST, false, false));
}

#[test]
fn observer_ignores_side_and_repeated_state_then_pulses_from_saved_deadline() {
    let (mut w, mut m) = (World::new(11), Machines::default());
    let eyes = [1, 115, 0];
    let output = [-1, 115, 0];
    put(&mut w, &mut m, P, Block::Observer);
    put(&mut w, &mut m, output, Block::RedstoneWire);
    put(&mut w, &mut m, [0, 115, 1], Block::Stone);
    tick(&mut w, &mut m, 0, 3);
    assert_eq!(m.signal(output), 0);
    put(&mut w, &mut m, eyes, Block::Stone);
    tick(&mut w, &mut m, 4, 5);
    assert_eq!(m.signal(output), 0);
    let mut m: Machines = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
    for t in 6..=7 {
        m.tick(&mut w, t);
        assert_eq!(w.get(0, 115, 0), Block::observer(EAST, true));
        assert_eq!(m.signal(output), 15);
    }
    m.tick(&mut w, 8);
    assert_eq!(m.signal(output), 0);
    put(&mut w, &mut m, eyes, Block::Stone);
    tick(&mut w, &mut m, 9, 11);
    assert_eq!(m.signal(output), 0);
    put(&mut w, &mut m, eyes, Block::Air);
    m.tick(&mut w, 12);
    put(&mut w, &mut m, P, Block::Stone);
    tick(&mut w, &mut m, 13, 15);
    assert_eq!(w.get(0, 115, 0), Block::Stone);
    assert_eq!(m.signal(output), 0);
}

#[test]
fn daylight_follows_sky_on_twenty_tick_edges_and_toggles_immediately() {
    let (mut w, mut m) = (World::new(11), Machines::default());
    put(&mut w, &mut m, P, Block::DaylightDetector);
    m.set_sun(0, 6000, false, false);
    m.tick(&mut w, 0);
    assert_eq!(m.signal(P), 15);
    m.set_sun(1, 18000, false, false);
    m.tick(&mut w, 19);
    assert_eq!(m.signal(P), 15);
    m.tick(&mut w, 20);
    assert_eq!(m.signal(P), 0);
    assert!(m.interact(&mut w, P, 20));
    assert_eq!(m.signal(P), 11);
    m.set_sun(21, 6000, false, false);
    m.tick(&mut w, 40);
    assert_eq!(m.signal(P), 0);
    w.set(0, 116, 0, Block::Glowstone);
    m.tick(&mut w, 60);
    assert_eq!(m.signal(P), 1);
    let (mut w, mut m) = (
        World::with_generator(11, Generator::TallNether),
        Machines::default(),
    );
    put(&mut w, &mut m, P, Block::DaylightDetector);
    m.tick(&mut w, 0);
    assert_eq!(m.signal(P), 0);
    assert!(m.interact(&mut w, P, 1));
    assert_eq!(m.signal(P), 15);
}

#[test]
fn target_uses_square_rings_on_all_faces_and_keeps_first_hit() {
    let (mut w, mut m) = (World::new(11), Machines::default());
    put(&mut w, &mut m, P, Block::Target);
    let mut time = 0;
    for axis in 0..3 {
        for normal in [0., 1.] {
            for (fraction, level) in [(0.5, 15), (0.25, 8), (0.98, 1)] {
                let mut hit = [fraction; 3];
                hit[axis] = normal;
                hit[1] += 115.;
                assert!(m.hit_target(&mut w, P, hit, false, time));
                assert!(!m.hit_target(&mut w, P, [0., 115.5, 0.5], true, time + 1));
                m.tick(&mut w, time + 7);
                assert_eq!(m.signal(P), level);
                time += 8;
                m.tick(&mut w, time);
                assert_eq!(m.signal(P), 0);
            }
        }
    }
}

#[test]
fn existing_observer_remembers_a_same_tick_edit_and_comparator_reads_through_stone() {
    let (mut w, mut m) = (World::new(11), Machines::default());
    w.set(0, 115, 0, Block::observer(EAST, false));
    let eyes = [1, 115, 0];
    put(&mut w, &mut m, eyes, Block::Stone);
    put(&mut w, &mut m, eyes, Block::Air);
    tick(&mut w, &mut m, 0, 2);
    assert_eq!(m.signal(P), 15);
    tick(&mut w, &mut m, 3, 4);
    assert_eq!(m.signal(P), 0);
    put(&mut w, &mut m, eyes, Block::Stone);
    put(&mut w, &mut m, eyes, Block::Air);
    tick(&mut w, &mut m, 5, 7);
    assert_eq!(m.signal(P), 15);
    put(&mut w, &mut m, P, Block::Comparator);
    put(&mut w, &mut m, [-1, 115, 0], Block::Stone);
    put(&mut w, &mut m, [-2, 115, 0], Block::Cake);
    tick(&mut w, &mut m, 8, 10);
    assert_eq!(m.signal(P), 14);
    put(&mut w, &mut m, [-1, 115, 0], Block::Glass);
    tick(&mut w, &mut m, 11, 13);
    assert_eq!(m.signal(P), 0);
}

#[test]
fn all_sensor_poses_are_distinct_and_encode_the_direction_of_the_active_face() {
    let mut ids = std::collections::BTreeSet::new();
    for face in [
        EAST,
        [-1, 0, 0],
        [0, 0, 1],
        [0, 0, -1],
        [0, 1, 0],
        [0, -1, 0],
    ] {
        for powered in [false, true] {
            let observer = Block::observer(face, powered);
            assert!(ids.insert(observer.state_id()));
            assert_eq!(observer.observer_face(), Some(face));
            assert_eq!(observer.sensor_power() > 0, powered);
            if face[1] != 0 {
                continue;
            }
            for subtract in [false, true] {
                let comparator = Block::comparator(face, subtract, powered);
                assert!(ids.insert(comparator.state_id()));
                assert_eq!(comparator.comparator_output_face(), Some(face));
                assert_eq!(comparator.comparator_subtracts(), subtract);
                assert_eq!(comparator.sensor_power() > 0, powered);
            }
        }
    }
    for power in 0..=15 {
        assert!(ids.insert(Block::target(power).state_id()));
        assert_eq!(Block::target(power).sensor_power(), power);
        for inverted in [false, true] {
            let detector = Block::daylight_detector(inverted, power);
            assert!(ids.insert(detector.state_id()));
            assert_eq!(detector.daylight_inverted(), inverted);
            assert_eq!(detector.sensor_power(), power);
        }
    }
    assert_eq!(ids.len(), 76);
    println!(
        "Sensor state IDs {:?} through {:?}",
        ids.first(),
        ids.last()
    );
}
