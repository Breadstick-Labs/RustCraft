//! The finish matters. Only raw ice slides and needs Silk Touch.
use rustcraft_survival::{
    CraftGrid, Inventory, ItemSet, Stack, creative, enchant, item,
    life::{Aim, Body, Explorer, Life},
    placement,
    stonecutting::choices,
};
use rustcraft_voxel::{
    Block::{self, *},
    World,
    machines::Instrument,
    maps::Atlas,
    shape,
};

fn pile(id: u16, count: u8) -> Stack {
    Stack { id, count, meta: 0 }
}

#[test]
fn frost_blocks_have_unique_portable_keys_and_no_pose_metadata() {
    for (id, block, key) in [
        (4154, ChiseledPackedIce, "chiseled_packed_ice"),
        (4155, PackedIceBricks, "packed_ice_bricks"),
        (4156, PackedIceBrickSlab, "packed_ice_brick_slab"),
        (4157, PackedIceBrickStairs, "packed_ice_brick_stairs"),
        (4158, PackedIceBrickWall, "packed_ice_brick_wall"),
        (4159, SnowBricks, "snow_bricks"),
        (4160, SnowBrickSlab, "snow_brick_slab"),
        (4161, SnowBrickStairs, "snow_brick_stairs"),
        (4162, SnowBrickWall, "snow_brick_wall"),
        (4171, PackedIce, "packed_ice"),
        (4172, BlueIce, "blue_ice"),
    ] {
        let def = item(id).unwrap();
        assert_eq!((def.block_key, def.item_key), (Some(key), Some(key)));
        let stack = pile(id, 64);
        assert_eq!(placement::block(stack), Some(block));
        assert_eq!(stack.fuel_ticks(), 0);
        let mut slots =
            creative::search(key).filter(|(i, _, _)| creative::key(*i as usize) == Some(key));
        let (slot, found, _) = slots.next().unwrap();
        assert_eq!(found, stack);
        assert!(slots.next().is_none());
        assert_eq!(ItemSet::Current.palette(slot as usize), Some(stack));
        assert!(!ItemSet::Chest.allows(stack));
        assert_eq!(ItemSet::Chest.palette(slot as usize), None);
        for meta in [1, 16, u64::MAX] {
            let bad = Stack { meta, ..stack };
            assert!(!bad.valid());
            assert_eq!(placement::block(bad), None);
            assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
        }
    }
}

#[test]
fn frost_recipes_compress_one_way_and_cut_only_packed_ice() {
    for (src, slots, out, count, bench) in [
        (79, &[0, 1, 2, 3, 4, 5, 6, 7, 8][..], 4171, 1, true),
        (4171, &[0, 1, 2, 3, 4, 5, 6, 7, 8], 4172, 1, true),
        (4171, &[0, 1, 3, 4], 4155, 4, false),
        (80, &[0, 1, 3, 4], 4159, 4, false),
        (4156, &[0, 3], 4154, 1, false),
        (4155, &[0, 1, 2, 3, 4, 5], 4158, 6, true),
        (4159, &[0, 1, 2, 3, 4, 5], 4162, 6, true),
    ] {
        let mut grid = CraftGrid::default();
        for &slot in slots {
            grid.slots[slot] = Some(Stack::one(src));
        }
        if bench {
            assert_eq!(grid.result(false), None);
        }
        grid.slots[0] = Some(Stack::one(4172));
        assert_eq!(grid.result(bench), None);
        grid.slots[0] = Some(Stack::one(src));
        assert_eq!(
            grid.collect(bench, &mut Inventory::default()),
            Some(pile(out, count))
        );
        assert_eq!(grid.slots, [None; 9]);
    }
    for id in [79, 80, 4154, 4156, 4157, 4158, 4159, 4160, 4161, 4162, 4172] {
        assert!(choices(Stack::one(id)).next().is_none());
    }
    for id in [4171, 4155] {
        let mut cuts = vec![
            Stack::one(4157),
            pile(4156, 2),
            Stack::one(4158),
            Stack::one(4154),
        ];
        if id == 4171 {
            cuts.insert(0, Stack::one(4155));
        }
        assert!(choices(Stack::one(id)).eq(cuts));
    }
    for id in [4171, 4172] {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(Stack::one(id));
        assert_eq!(grid.result(true), None);
    }
}

fn silk(id: u16) -> Stack {
    let mut tool = Stack::one(id);
    let spells = enchant::Enchantments(1 << 42);
    assert_eq!(spells.names().collect::<Vec<_>>(), [("Silk Touch", 1)]);
    tool.enchant(spells);
    tool
}

#[test]
fn frost_mining_checks_the_tool_and_preserves_only_intentional_water() {
    let mut world = World::new(71);
    let mut atlas = Atlas::default();
    let mut map = 0;
    let aim = Aim {
        feet: [4.5, 116., 6.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([4, 116, 4], [4, 116, 5])),
        can_place: true,
    };
    world.set(4, 115, 4, Stone);
    let mut poses = 0;
    let axe = silk(279);
    let pick = silk(278);
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4154..=4162 | 4171 | 4172))
    {
        poses += 1;
        let id = b.launch_id();
        let snow = matches!(id, 4159..=4162);
        let raw = matches!(b, PackedIce | BlueIce);
        assert_eq!(placement::pick(b), Some(Stack::one(id)));
        assert_eq!(b.emission(), 0);
        world.set(4, 116, 4, b);
        let pixels = atlas.survey(&world, &mut map, [4, 4]);
        assert_eq!(pixels[pixels.len() / 2], if snow { 229 } else { 228 });
        assert_eq!(
            Instrument::above(b),
            if snow || b == BlueIce {
                Instrument::Harp
            } else {
                Instrument::Chime
            }
        );
        let (slow, fast) = match b {
            BlueIce => (84, 11),
            PackedIce => (15, 2),
            _ if snow => (61, 3),
            _ => (51, 2),
        };
        for (tool, ticks, collect) in [
            (None, slow, false),
            (Some(axe), slow, raw),
            (Some(Stack::one(if snow { 277 } else { 278 })), fast, !raw),
            (Some(pick), if snow { slow } else { fast }, !snow),
        ] {
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = tool;
            world.set(4, 116, 4, b);
            for _ in 0..ticks {
                assert_eq!(world.get(4, 116, 4), b, "{tool:?}");
                life.act(&mut world, &mut actor, aim, true, None);
            }
            assert_eq!(
                world.get(4, 116, 4),
                if b.is_waterlogged() { Water } else { Air },
                "{b:?} {tool:?}"
            );
            let drops = life.entities.iter().filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            });
            assert!(
                drops.eq(collect.then_some(pile(id, if b.is_double_slab() { 2 } else { 1 }))),
                "{b:?} {tool:?}"
            );
        }
    }
    assert_eq!(poses, 51);
}

#[test]
fn frost_walls_and_stairs_recompute_mixed_joins() {
    for (wall, other, stair, corner) in [
        (
            PackedIceBrickWall,
            SnowBrickWall,
            WetPackedIceBrickStairsNorth,
            SnowBrickStairsEast,
        ),
        (
            SnowBrickWall,
            PackedIceBrickWall,
            WetSnowBrickStairsNorth,
            PackedIceBrickStairsEast,
        ),
    ] {
        let profile = stair.stair().unwrap();
        assert_eq!(profile.quadrants([Air; 4]), 3);
        assert_eq!(profile.quadrants([Air, Air, corner, Air]), 2);
        assert_eq!(profile.quadrants([Air, Air, Air, corner]), 11);
        for wet in [false, true] {
            let placed = wall.with_waterlogged(wet);
            let mut neighbors = [other, other, Air, Air];
            assert_eq!(
                shape::at(placed, neighbors, false).bounds().unwrap().max,
                [16, 14, 11]
            );
            neighbors[1] = Air;
            assert_eq!(
                shape::at(placed, neighbors, false).bounds().unwrap().max,
                [12, 16, 12]
            );
            assert_eq!(
                shape::at(placed, neighbors, true).bounds().unwrap().max[1],
                24
            );
        }
    }
}
