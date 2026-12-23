//! Keep stored resin distinct from the kiln product and its masonry.
use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, ItemSet, Stack, creative, item,
    life::{Aim, Body, Explorer, Life},
    placement,
    stonecutting::choices,
};
use rustcraft_voxel::{
    Block::{self, *},
    World, lighting,
    machines::Instrument,
    maps::{Atlas, ink},
    shape,
};

fn stack(id: u16, count: u8) -> Stack {
    Stack { id, count, meta: 0 }
}

#[test]
fn resin_stacks_keep_distinct_keys_and_reject_technical_metadata() {
    for (id, key, block) in [
        (653, "resin_clump", None),
        (654, "resin_brick", None),
        (4217, "chiseled_resin_bricks", Some(ChiseledResinBricks)),
        (4218, "resin_block", Some(ResinBlock)),
        (4219, "resin_brick_slab", Some(ResinBrickSlab)),
        (4220, "resin_brick_stairs", Some(ResinBrickStairs)),
        (4221, "resin_brick_wall", Some(ResinBrickWall)),
        (4222, "resin_bricks", Some(ResinBricks)),
    ] {
        let full = stack(id, 64);
        let def = item(id).unwrap();
        assert_eq!(def.item_key, Some(key));
        assert_eq!(def.block_key, block.map(|_| key));
        assert!(creative::search(key).any(|(_, s, _)| s == full));
        assert!(full.valid() && ItemSet::Current.allows(full));
        assert!(!ItemSet::Chest.allows(full));
        // The portable clump predates its multi-face block states.
        assert_eq!(
            placement::block(full),
            if id == 653 { Some(ResinClump) } else { block }
        );
        assert_eq!(full.fuel_ticks(), 0);
        for invalid in [Stack { meta: 1, ..full }, stack(id, 65)] {
            assert!(!invalid.valid());
            assert_eq!(placement::block(invalid), None);
            assert!(
                serde_json::from_value::<Stack>(serde_json::to_value(invalid).unwrap()).is_err()
            );
        }
    }
}

#[test]
fn nine_clumps_pack_and_unpack_but_only_fired_bricks_make_masonry() {
    let mut kiln = Furnace {
        input: Some(Stack::one(653)),
        fuel: Some(Stack::one(263)),
        ..Default::default()
    };
    for _ in 0..199 {
        kiln.tick();
    }
    assert_eq!(kiln.output, None);
    kiln.tick();
    assert_eq!((kiln.input, kiln.output), (None, Some(Stack::one(654))));

    for (input, slots, table, result) in [
        (
            653,
            &[0, 1, 2, 3, 4, 5, 6, 7, 8][..],
            true,
            Stack::one(4218),
        ),
        (4218, &[4], false, stack(653, 9)),
        (654, &[0, 1, 3, 4], false, Stack::one(4222)),
        (4222, &[0, 1, 2], true, stack(4219, 6)),
        (4222, &[0, 3, 4, 6, 7, 8], true, stack(4220, 4)),
        (4222, &[0, 1, 2, 3, 4, 5], true, stack(4221, 6)),
        (4219, &[0, 3], false, Stack::one(4217)),
    ] {
        let mut grid = CraftGrid::default();
        for &slot in slots {
            grid.slots[slot] = Some(Stack::one(input));
        }
        if table {
            assert_eq!(grid.result(false), None);
        }
        grid.slots[slots[0]] = Some(Stack::one(if input == 653 { 654 } else { 653 }));
        assert_eq!(grid.result(table), None);
        grid.slots[slots[0]] = Some(Stack::one(input));
        assert_eq!(grid.collect(table, &mut Inventory::default()), Some(result));
        assert_eq!(grid.slots, [None; 9]);
    }
    let mut grid = CraftGrid::default();
    grid.slots[..2].fill(Some(Stack::one(4219)));
    assert_eq!(grid.result(false), None);
    assert!(choices(Stack::one(4222)).eq([
        stack(4219, 2),
        Stack::one(4220),
        Stack::one(4221),
        Stack::one(4217),
    ]));
    for id in [653, 654, 4217, 4218, 4219, 4220, 4221] {
        assert_eq!(choices(Stack::one(id)).next(), None);
    }
}

#[test]
fn storage_breaks_immediately_but_each_brick_pose_requires_a_pick() {
    let mut world = World::new(7);
    let aim = Aim {
        feet: [4.5, 114., 6.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([4, 114, 4], [4, 114, 5])),
        can_place: true,
    };
    let mut counts = [0; 6];
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4217..=4222))
    {
        let id = b.launch_id();
        counts[usize::from(id - 4217)] += 1;
        assert_eq!(placement::pick(b), Some(Stack::one(id)));
        assert_eq!(Instrument::above(b), Instrument::Drum);
        let opacity = match id {
            _ if b.is_waterlogged() => 3,
            4219..=4221 if !b.is_double_slab() => 0,
            _ => 15,
        };
        assert_eq!((lighting::opacity(b), b.emission()), (opacity, 0));
        world.set(4, 114, 4, b);
        let page = Atlas::default().survey(&world, &mut 0, [4, 4]);
        assert_eq!(ink(page[page.len() / 2]), Some([167, 87, 40]), "{b:?}");
        for tool in [0, 270, 271] {
            let pick = tool == 270;
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = (tool != 0).then(|| Stack::one(tool));
            let mut life = Life::default();
            world.set(4, 114, 4, b);
            let ticks = if b == ResinBlock {
                1
            } else if pick {
                23
            } else {
                150
            };
            for _ in 0..ticks {
                assert_eq!(world.get(4, 114, 4), b, "{b:?} {tool}");
                life.act(&mut world, &mut actor, aim, true, None);
            }
            assert_eq!(
                world.get(4, 114, 4),
                if b.is_waterlogged() { Water } else { Air },
                "{b:?} {tool}"
            );
            let drops = life.entities.iter().filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            });
            let expected = (b == ResinBlock || pick)
                .then_some(stack(id, if b.is_double_slab() { 2 } else { 1 }));
            assert!(drops.eq(expected), "{b:?} {tool}");
        }
    }
    assert_eq!(counts, [1, 1, 5, 16, 2, 1]);
}

#[test]
fn resin_wall_recomputes_arms_and_post_beneath_a_slab() {
    for wall in [ResinBrickWall, WetResinBrickWall] {
        assert_eq!(wall.wall_source(), Some(ResinBricks));
        let resolve = |cover, collision| {
            shape::resolve(wall, [0, 0, 0], collision, |p| match p {
                [0, 0, 0] => wall,
                [-1, 0, 0] => BrickWall,
                [1, 0, 0] => ResinBricks,
                [0, 1, 0] => cover,
                _ => Air,
            })
        };
        for (cover, height) in [(Air, 14), (ResinBrickSlab, 16), (UpperResinBrickSlab, 14)] {
            let visual = resolve(cover, false);
            assert_eq!(visual.bounds().unwrap().max, [16, height, 11]);
            assert_eq!(resolve(cover, true).bounds().unwrap().max, [16, 24, 11]);
        }
    }
}
