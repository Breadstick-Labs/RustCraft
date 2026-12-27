use rustcraft_survival::{
    CraftGrid, Stack, creative,
    environment::{Environment, Weather},
    harvest, item,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, CopperStatue, World, lighting, machines::Instrument, shape};

const CELL: [i32; 3] = [15, 116, 0];
const AIM: Aim = Aim {
    feet: [15.5, 116., 3.5],
    direction: [0., -0.4, -0.9],
    slot: 0,
    hit: Some((CELL, [15, 116, 1])),
    can_place: true,
};

fn stack(finish: u8, pose: u8) -> Stack {
    Stack {
        meta: pose.into(),
        ..Stack::one(4309 + u16::from(finish))
    }
}

fn statue(finish: u8, pose: u8, turn: u8, wet: bool) -> Block {
    CopperStatue {
        finish,
        pose,
        turn,
        wet,
    }
    .block()
    .unwrap()
}

fn drops(life: &Life) -> Vec<Stack> {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect()
}

#[test]
fn every_finish_has_one_creative_slot_and_four_distinct_portable_poses() {
    let mut world = World::new(27);
    let mut states = std::collections::BTreeSet::new();
    for f in 0..8 {
        let stage = ["", "exposed_", "weathered_", "oxidized_"][usize::from(f % 4)];
        let wax = if f < 4 { "" } else { "waxed_" };
        let key = format!("{wax}{stage}copper_golem_statue");
        let id = stack(f, 0).id;
        let def = item(id).unwrap();
        assert_eq!(def.block_key, Some(key.as_str()));
        assert_eq!(def.item_key, def.block_key);
        let mut slots = creative::PALETTE
            .iter()
            .enumerate()
            .filter(|(_, pair)| pair.0 == id);
        let (slot, &(_, meta)) = slots.next().unwrap();
        assert_eq!(meta, 0);
        assert!(slots.next().is_none());
        assert_eq!(creative::key(slot), Some(key.as_str()));
        assert_eq!(
            creative::stack(slot),
            Some(Stack {
                count: 64,
                ..stack(f, 0)
            })
        );
        for meta in [4, 16, u64::MAX] {
            let bad = Stack {
                meta,
                ..Stack::one(id)
            };
            assert_eq!(placement::block(bad), None);
            assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
        }
        for pose in 0..4 {
            let s = stack(f, pose);
            assert!(s.valid());
            assert_eq!(
                serde_json::from_slice::<Stack>(&serde_json::to_vec(&s).unwrap()).unwrap(),
                s
            );
            let base = placement::block(s).unwrap();
            assert_eq!(base, statue(f, pose, 0, false));
            let mut grid = CraftGrid::default();
            grid.slots[0] = Some(s);
            grid.slots[4] = Some(Stack::one(603));
            assert_eq!(grid.result(false), (f < 4).then(|| stack(f + 4, pose)));
            for (turn, look) in [[0., 0., 1.], [-1., 0., 0.], [0., 0., -1.], [1., 0., 0.]]
                .into_iter()
                .enumerate()
            {
                for wet in [false, true] {
                    let b = base.facing(look).with_waterlogged(wet);
                    assert_eq!(b, statue(f, pose, turn as u8, wet));
                    let state = b.copper_statue().unwrap();
                    assert_eq!(state.comparator_output(), pose + 1);
                    assert_eq!(state.can_reanimate(), f == 0);
                    assert_eq!(placement::pick(b), Some(s));
                    assert_eq!(
                        b.patina(),
                        Block::from_item(219, f.into()).unwrap().patina()
                    );
                    assert!(b.can_waterlog() && b.is_solid());
                    assert_eq!(lighting::opacity(b), if wet { 3 } else { 0 });
                    assert_eq!(Instrument::above(b), Instrument::Harp);
                    let parts = shape::at(b, [Block::Air; 4], false);
                    assert_eq!(parts.parts(), shape::at(b, [Block::Air; 4], true).parts());
                    assert_eq!(parts.parts().len(), 9);
                    let nose = parts.parts()[7];
                    assert_eq!(
                        [nose.min[2], 16 - nose.max[0], 16 - nose.max[2], nose.min[0]][turn],
                        3
                    );
                    assert!(states.insert(b.state_id()));
                    world.set(
                        f.into(),
                        -12 + i32::from(pose),
                        2 * turn as i32 + i32::from(wet),
                        b,
                    );
                }
            }
        }
    }
    assert_eq!(states.len(), 256);
    let mut data = vec![];
    world.snapshot().write_to(&mut data).unwrap();
    let mut loaded = World::from_bytes(&data).unwrap();
    for id in states {
        let b = Block::from_state_id(id).unwrap();
        let s = b.copper_statue().unwrap();
        assert_eq!(
            loaded.get(
                s.finish.into(),
                -12 + i32::from(s.pose),
                2 * i32::from(s.turn) + i32::from(s.wet)
            ),
            b
        );
    }
}

#[test]
fn use_cycles_a_wet_statue_and_breaking_recovers_only_the_last_pose() {
    let mut w = World::new(43);
    for f in 0..8 {
        for pose in 0..4 {
            let (mut life, mut a) = (Life::default(), Explorer::default());
            w.set(15, 115, 0, Block::Stone);
            w.set(15, 116, 0, Block::Water);
            a.pack.items.belt[0] = Some(stack(f, pose));
            let place = Aim {
                hit: Some(([15, 115, 0], CELL)),
                ..AIM
            };
            let blocked = Aim {
                feet: [15.5, 116., 0.5],
                ..place
            };
            assert_eq!(
                life.act(&mut w, &mut a, blocked, false, Some(Command::Use))
                    .changed,
                None
            );
            assert_eq!(a.pack.items.belt[0], Some(stack(f, pose)));
            assert_eq!(
                life.act(&mut w, &mut a, place, false, Some(Command::Use))
                    .changed,
                Some(CELL)
            );
            assert_eq!(a.pack.items.belt[0], None);
            assert_eq!(w.get(15, 116, 0), statue(f, pose, 2, true));
            let distant = Aim {
                feet: [15., 116., 9.],
                ..AIM
            };
            assert_eq!(
                life.act(&mut w, &mut a, distant, false, Some(Command::Use))
                    .changed,
                None
            );
            for n in 1..=5 {
                a.pack.items.belt[0] = (n == 2).then_some(Stack::one(1));
                assert_eq!(
                    life.act(&mut w, &mut a, AIM, false, Some(Command::Use))
                        .changed,
                    Some(CELL)
                );
                assert_eq!(a.pack.items.belt[0], (n == 2).then_some(Stack::one(1)));
                assert_eq!(w.get(15, 116, 0), statue(f, (pose + n) % 4, 2, true));
            }
            for tick in 1..=90 {
                assert_eq!(
                    life.act(&mut w, &mut a, AIM, true, None).changed,
                    (tick == 90).then_some(CELL)
                );
            }
            assert_eq!(w.get(15, 116, 0), Block::Water);
            assert_eq!(drops(&life), [stack(f, (pose + 1) % 4)]);
        }
        for (tool, ticks) in [
            (0, 90),
            (270, 45),
            (274, 23),
            (257, 15),
            (278, 12),
            (285, 8),
        ] {
            let h = harvest(stack(f, 0).id, tool, false, true).unwrap();
            assert_eq!((h.ticks, h.drop), (ticks, Some(stack(f, 0))));
        }
    }
}

#[test]
fn weather_lightning_tools_and_buckets_leave_pose_and_facing_alone() {
    let mut struck = World::new(7);
    for f in 0..8 {
        let mut world = World::new(57);
        let b = statue(f, 2, 3, false);
        world.set(15, 114, -1, b);
        Environment::default().tick(&mut world, 4502, &[[15.5, 114., -0.5]]);
        assert_eq!(
            world.get(15, 114, -1),
            statue(if f < 3 { f + 1 } else { f }, 2, 3, false)
        );
        struck.set(0, 120, 0, b);
        struck.set(0, 121, 0, Block::Air);
        let mut storm = Environment::default();
        storm.tick(&mut struck, 0, &[]);
        storm.weather = Weather::Thunder;
        storm.tick(&mut struck, 7, &[[32.5, 121., 32.5]]);
        assert_eq!(storm.lightning.unwrap().at, [0, 121, 0]);
        assert_eq!(
            struck.get(0, 120, 0),
            statue(if f < 4 { 0 } else { f }, 2, 3, false)
        );
        for (tool, next) in [
            (603, f | 4),
            (258, if f >= 4 { f - 4 } else { f.saturating_sub(1) }),
        ] {
            let (mut life, mut a) = (Life::default(), Explorer::default());
            world.set(15, 116, 0, b);
            for (id, after, wet) in [
                (326, Some(Stack::one(325)), true),
                (325, Some(Stack::one(326)), false),
                (326, Some(Stack::one(325)), true),
            ] {
                a.pack.items.belt[0] = Some(Stack::one(id));
                assert_eq!(
                    life.act(&mut world, &mut a, AIM, false, Some(Command::Use))
                        .changed,
                    Some(CELL)
                );
                assert_eq!(world.get(15, 116, 0), statue(f, 2, 3, wet));
                assert_eq!(a.pack.items.belt[0], after);
            }
            a.pack.items.belt[0] = Some(Stack::one(tool));
            if tool == 258 && f == 0 {
                assert_eq!(
                    life.act(&mut world, &mut a, AIM, false, Some(Command::Use))
                        .changed,
                    Some(CELL)
                );
                assert_eq!(world.get(15, 116, 0), Block::Water);
                assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
                assert_eq!(life.entities.len(), 1);
                assert!(matches!(
                    life.entities[0].body,
                    Body::Creature(rustcraft_survival::life::Creature::CopperGolem)
                ));
                assert_eq!(life.entities[0].at, [15.5, 116., 0.5]);
                assert_eq!(life.entities[0].form.coat(), 0);
                continue;
            }
            assert_eq!(
                life.act(&mut world, &mut a, AIM, false, Some(Command::Use))
                    .changed,
                (f != next).then_some(CELL)
            );
            assert_eq!(world.get(15, 116, 0), statue(next, 2, 3, true));
            if tool == 603 {
                assert_eq!(a.pack.items.belt[0], (f == next).then_some(Stack::one(603)));
            } else {
                assert_eq!(a.pack.items.belt[0].unwrap().damage(), u16::from(f != next));
            }
        }
    }
}

#[test]
fn pistons_break_statues_and_never_pull_them_back() {
    for piston in [Block::Piston, Block::StickyPiston] {
        let mut world = World::new(43);
        let mut life = Life::default();
        let lever = [13, 116, 0];
        world.set(13, 115, 0, Block::Stone);
        for (p, b) in [([14, 116, 0], piston), (lever, Block::Lever)] {
            world.set(p[0], p[1], p[2], b);
            life.machines.edit(&mut world, p, [1., 0., 0.], [0, -1, 0]);
        }
        let block = statue(7, 3, 1, false);
        life.change(&mut world, CELL, block);
        assert!(life.machines.interact(&mut world, lever, 0));
        life.tick(&mut world, &[AIM.feet]);
        assert!(world.get(15, 116, 0).is_piston_head());
        assert_eq!(world.get(16, 116, 0), Block::Air);
        assert_eq!(drops(&life), [stack(7, 3)]);
        life.change(&mut world, [16, 116, 0], block);
        assert!(life.machines.interact(&mut world, lever, 0));
        life.tick(&mut world, &[AIM.feet]);
        assert_eq!(world.get(15, 116, 0), Block::Air);
        assert_eq!(world.get(16, 116, 0), block);
        assert_eq!(drops(&life), [stack(7, 3)]);
    }
}
