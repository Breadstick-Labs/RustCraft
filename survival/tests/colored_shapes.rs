//! Pigment must survive every operation independently of shape or orientation.
use rustcraft_survival::{
    CraftGrid, Inventory, Stack, harvest,
    life::{Aim, Body, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, World, machines::Instrument};

fn stack(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}

#[test]
fn dye_replaces_exactly_one_other_wool_color_in_either_grid() {
    for id in 145..=148 {
        for from in 0..16 {
            for to in 0..16 {
                for table in [false, true] {
                    let mut grid = CraftGrid::default();
                    let mut inv = Inventory::default();
                    let item = if table { 8 } else { 1 };
                    grid.slots[0] = Some(stack(351, 15 - to));
                    grid.slots[item] = Some(Stack {
                        count: 2,
                        ..stack(id, from)
                    });
                    let before = grid.slots;
                    if id < 147 || from == to {
                        assert_eq!(grid.collect(table, &mut inv), None);
                        assert_eq!(grid.slots, before);
                    } else {
                        assert_eq!(grid.collect(table, &mut inv), Some(stack(id, to)));
                        assert_eq!(grid.slots[0], None);
                        assert_eq!(grid.slots[item], Some(stack(id, from)));
                    }
                }
            }
        }
        for (dye, input) in [(16, 0), (0, 16), (u64::MAX, 0), (0, u64::MAX)] {
            let mut grid = CraftGrid::default();
            grid.slots[0] = Some(stack(id, input));
            grid.slots[1] = Some(stack(351, dye));
            assert_eq!(grid.result(false), None);
        }
    }
}

#[test]
fn mining_and_notes_follow_the_material_through_every_state() {
    for &b in Block::ALL {
        let id = b.launch_id();
        if !(145..=148).contains(&id) {
            continue;
        }
        let s = placement::pick(b).unwrap();
        let source = b
            .slab()
            .map_or_else(|| b.stair().unwrap().source(), |slab| slab.source);
        assert_eq!(u64::from(source.variant()), s.meta);
        let wool = id >= 147;
        assert_eq!(source.launch_id(), if wool { 35 } else { 251 });
        assert_eq!(
            Instrument::above(b),
            if wool {
                Instrument::Guitar
            } else {
                Instrument::Drum
            }
        );
    }
    for id in 145..=148 {
        let hand = harvest(id, 0, false, true).unwrap();
        if id < 147 {
            assert_eq!((hand.ticks, hand.drop), (180, None));
            for (tool, ticks) in [(270, 27), (274, 14), (257, 9), (278, 7), (285, 5)] {
                let mined = harvest(id, tool, false, true).unwrap();
                assert_eq!((mined.ticks, mined.drop), (ticks, Some(stack(id, 0))));
            }
        } else {
            assert_eq!((hand.ticks, hand.drop), (24, Some(stack(id, 0))));
            assert_eq!(harvest(id, 359, false, true).unwrap().ticks, 5);
        }
    }
}

#[test]
fn mining_stacked_halves_returns_both_with_the_same_pigment() {
    let mut world = World::new(73);
    let target = Aim {
        feet: [16.5, 116., 2.5],
        slot: 0,
        can_place: true,
        direction: [0., 0., -1.],
        hit: Some(([16, 116, 0], [16, 116, 1])),
    };
    for id in [145, 147] {
        for meta in 0..16 {
            let mut life = Life::default();
            let mut a = Explorer::default();
            let s = stack(id, meta);
            let slab = placement::block(s).unwrap().slab().unwrap();
            let (tool, ticks) = if id == 145 { (278, 7) } else { (359, 5) };
            a.pack.items.belt[0] = Some(Stack::one(tool));
            world.set(16, 116, 0, slab.double);
            for _ in 0..ticks {
                life.act(&mut world, &mut a, target, true, None);
            }
            assert_eq!(world.get(16, 116, 0), Block::Air);
            let drops = life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(t) => Some(t),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(drops, [Stack { count: 2, ..s }]);
        }
    }
}
