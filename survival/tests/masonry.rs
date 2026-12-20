//! Follow every full masonry block through player actions, independent of saves' numeric IDs.
use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, Stack, creative, harvest, item, labels,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World, machines::Instrument};

fn stack(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}

#[test]
fn real_player_places_picks_reloads_and_mines_each_finish() {
    const SITE: [i32; 3] = [0, 116, -2];
    let place = Aim {
        slot: 0,
        feet: [0.5, 116., 0.5],
        direction: [0., -0.65, -0.76],
        hit: Some(([0, 115, -2], SITE)),
        can_place: true,
    };
    let hit = Aim {
        hit: Some((SITE, [0, 117, -2])),
        ..place
    };
    let cases = [
        (1, 0, 150),
        (4, 0, 201),
        (48, 0, 201),
        (98, 0, 150),
        (98, 1, 150),
        (98, 2, 150),
        (45, 0, 201),
        (24, 0, 80),
        (112, 0, 201),
        (121, 0, 300),
        (128, 0, 150),
        (129, 0, 201),
        (130, 0, 80),
        (131, 0, 201),
        (132, 0, 80),
        (133, 0, 300),
        (134, 0, 201),
        (135, 0, 201),
    ];
    for (id, meta, bare_ticks) in cases {
        let stack = stack(id, meta);
        let block = placement::block(stack).unwrap();
        assert_eq!(placement::pick(block), Some(stack));
        assert_eq!(Block::from_state_id(block.state_id()), Some(block));
        assert_eq!(Instrument::above(block), Instrument::Drum);
        assert!(!block.is_waterlogged() && block.is_solid());
        assert_eq!(item(id).unwrap().limit, 64);
        let label = labels::name(Some(stack));
        let (slot, full, _) = creative::search(&label)
            .find(|(_, s, _)| s.id == id && s.meta == meta)
            .unwrap();
        assert_eq!(full.count, 64);
        if id >= 128 {
            assert_eq!(block.state_id(), 636 + id - 128);
            for meta in [1, 15, 16, u64::MAX] {
                assert!(Block::from_item(id, meta).is_none());
            }
        }
        let (mut w, mut life, mut actor) = (World::new(33), Life::default(), Explorer::default());
        w.set(0, 115, -2, Block::Stone);
        w.set(0, 115, 0, Block::Stone);
        actor.mode = Mode::Creative;
        for cmd in [
            Command::Inventory,
            Command::CreativeSlot(slot),
            Command::Close,
            Command::Use,
        ] {
            life.act(&mut w, &mut actor, place, false, Some(cmd));
        }
        assert_eq!(w.get(0, 116, -2), block, "{label}");
        assert_eq!(actor.pack.items.belt[0], Some(full));
        actor.pack.items.belt[0] = None;
        life.act(&mut w, &mut actor, hit, false, Some(Command::PickBlock));
        assert_eq!(actor.pack.items.belt[0], Some(stack));
        life.change(&mut w, SITE, Block::Air);
        actor.mode = Mode::Survival;
        life.act(&mut w, &mut actor, place, false, Some(Command::Use));
        assert!(actor.pack.items.belt[0].is_none());
        let mut save = Vec::new();
        w.snapshot().write_to(&mut save).unwrap();
        let mut w = World::from_bytes(&save).unwrap();
        assert_eq!(w.get(0, 116, -2), block);
        let bare = harvest(id, 0, false, true).unwrap();
        assert_eq!(bare.ticks, bare_ticks, "{label}");
        assert_eq!(bare.drop, None);
        actor.pack.items.belt[0] = Some(Stack::one(270));
        for _ in 0..harvest(id, 270, false, true).unwrap().ticks {
            life.act(&mut w, &mut actor, hit, true, None);
        }
        assert_eq!(w.get(0, 116, -2), Block::Air, "{label}");
        let drops: Vec<_> = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect();
        assert_eq!(
            drops,
            [if id == 1 { Stack::one(4) } else { stack }],
            "{label}"
        );
    }
}

fn craft(items: &[(usize, Stack)], table: bool, output: Option<Stack>) {
    let mut grid = CraftGrid::default();
    for &(slot, s) in items {
        grid.slots[slot] = Some(s);
    }
    let before = grid.slots;
    let mut pack = Inventory::default();
    assert_eq!(grid.result(table), output, "{before:?}");
    assert_eq!(grid.collect(table, &mut pack), output, "{before:?}");
    assert_eq!(pack.belt[0], output);
    assert_eq!(
        grid.slots,
        if output.is_some() { [None; 9] } else { before }
    );
}

#[test]
fn masonry_uses_exact_inputs_in_personal_grids_and_the_table() {
    let one = Stack::one;
    for (id, out, n) in [
        (1, 98, 4),
        (12, 24, 1),
        (336, 45, 1),
        (405, 112, 1),
        (24, 130, 4),
        (121, 133, 4),
    ] {
        craft(
            &[0, 1, 3, 4].map(|s| (s, one(id))),
            false,
            Some(Stack {
                count: n,
                ..one(out)
            }),
        );
    }
    for (meta, output) in [(5, 128), (1, 132)] {
        let slab = stack(44, meta);
        craft(&[(1, slab), (4, slab)], false, Some(one(output)));
        craft(&[(1, slab), (4, stack(44, 0))], false, None);
    }
    for (a, b) in [(372, 405), (405, 372)] {
        craft(
            &[(0, one(a)), (1, one(b)), (3, one(b)), (4, one(a))],
            false,
            Some(one(134)),
        );
        craft(
            &[(0, one(a)), (1, one(b)), (3, one(a)), (4, one(b))],
            false,
            None,
        );
    }
    for (src, out) in [(4, one(48)), (98, stack(98, 1))] {
        for (a, b) in [(src, 106), (106, src)] {
            craft(&[(1, one(a)), (3, one(b))], false, Some(out));
        }
    }
    for meta in [1, 2] {
        let other = stack(98, meta);
        craft(&[(0, other), (1, one(106))], false, None);
        craft(&[(0, one(98)), (1, other), (2, one(98))], true, None);
        let stairs = (meta == 1).then_some(Stack {
            count: 4,
            ..stack(140, 2)
        });
        let mut shape = [0, 3, 4, 6, 7, 8].map(|s| (s, other));
        craft(&shape, true, stairs);
        shape[0].1 = one(98);
        craft(&shape, true, None);
    }
    let fence = [112, 405, 112, 112, 405, 112];
    for test in [
        fence,
        [112; 6],
        [405; 6],
        [112, 405, 112, 112, 112, 112],
        [112, 405, 112, 112, 336, 112],
    ] {
        let cells = [0, 1, 2, 3, 4, 5].map(|s| (s, one(test[s])));
        craft(&cells, false, None);
        let output = if test == fence {
            Some(one(113))
        } else if test == [112; 6] {
            Some(stack(150, 5)) // Nether Brick Wall
        } else {
            None
        };
        craft(&cells, true, output.map(|s| Stack { count: 6, ..s }));
    }
    assert_eq!(placement::block(one(405)), None);
    assert_eq!(labels::name(Some(one(405))), "Nether Brick");
    assert_eq!(labels::name(Some(one(112))), "Nether Bricks");
}

#[test]
fn firing_checks_the_exact_input_and_can_resume_at_tick_199() {
    for (id, out) in [
        (87, Stack::one(405)),
        (1, Stack::one(129)),
        (24, Stack::one(131)),
        (98, stack(98, 2)),
        (112, Stack::one(135)),
    ] {
        for meta in [1, 2, 16, u64::MAX] {
            assert_eq!(Furnace::result_for(stack(id, meta)), None);
        }
        let mut f = Furnace {
            input: Some(Stack::one(id)),
            fuel: Some(Stack::one(263)),
            output: Some(Stack { count: 64, ..out }),
            ..Default::default()
        };
        f.tick();
        assert_eq!(f.burn_left, 0);
        f.output = None;
        for _ in 0..199 {
            f.tick();
        }
        assert_eq!(f.output, None);
        let mut f: Furnace = serde_json::from_slice(&serde_json::to_vec(&f).unwrap()).unwrap();
        f.tick();
        assert_eq!(f.output, Some(out));
        assert_eq!(f.input, None);
    }
}
