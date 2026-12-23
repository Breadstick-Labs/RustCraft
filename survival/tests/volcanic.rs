//! Cinnabar and ordinary sulfur share shape rules but never ingredients.
use rustcraft_survival::{
    CraftGrid, Inventory, ItemSet, Stack, creative, item,
    life::{Aim, Body, Explorer, Life},
    placement,
    stonecutting::choices,
};
use rustcraft_voxel::{Block, World, lighting, machines::Instrument, maps::Atlas, shape};

fn pile(id: u16, count: u8) -> Stack {
    Stack { id, count, meta: 0 }
}

#[test]
fn volcanic_blocks_and_items_have_distinct_keys_and_no_portable_pose_bits() {
    use Block::*;
    let blocks = [
        (Cinnabar, "cinnabar"),
        (PolishedCinnabar, "polished_cinnabar"),
        (CinnabarBricks, "cinnabar_bricks"),
        (ChiseledCinnabar, "chiseled_cinnabar"),
        (CinnabarSlab, "cinnabar_slab"),
        (PolishedCinnabarSlab, "polished_cinnabar_slab"),
        (CinnabarBrickSlab, "cinnabar_brick_slab"),
        (CinnabarStairs, "cinnabar_stairs"),
        (PolishedCinnabarStairs, "polished_cinnabar_stairs"),
        (CinnabarBrickStairs, "cinnabar_brick_stairs"),
        (CinnabarWall, "cinnabar_wall"),
        (PolishedCinnabarWall, "polished_cinnabar_wall"),
        (CinnabarBrickWall, "cinnabar_brick_wall"),
        (Sulfur, "sulfur"),
        (PolishedSulfur, "polished_sulfur"),
        (SulfurBricks, "sulfur_bricks"),
        (ChiseledSulfur, "chiseled_sulfur"),
        (SulfurSlab, "sulfur_slab"),
        (PolishedSulfurSlab, "polished_sulfur_slab"),
        (SulfurBrickSlab, "sulfur_brick_slab"),
        (SulfurStairs, "sulfur_stairs"),
        (PolishedSulfurStairs, "polished_sulfur_stairs"),
        (SulfurBrickStairs, "sulfur_brick_stairs"),
        (SulfurWall, "sulfur_wall"),
        (PolishedSulfurWall, "polished_sulfur_wall"),
        (SulfurBrickWall, "sulfur_brick_wall"),
    ];
    for (i, (block, key)) in blocks.into_iter().enumerate() {
        let id = 4122 + i as u16;
        let stack = pile(id, 64);
        let def = item(id).unwrap();
        assert_eq!((def.block_key, def.item_key), (Some(key), Some(key)));
        assert_eq!(placement::block(stack), Some(block));
        let mut entries =
            creative::search(key).filter(|(slot, _, _)| creative::key(*slot as usize) == Some(key));
        let (slot, actual, label) = entries.next().unwrap();
        assert!(entries.next().is_none());
        assert_eq!((actual, label.as_str()), (stack, def.name));
        assert_eq!(ItemSet::Current.palette(slot as usize), Some(stack));
        for old in [ItemSet::Original, ItemSet::Copper, ItemSet::Chest] {
            assert!(!old.allows(stack));
            assert_eq!(old.palette(slot as usize), None);
            assert_eq!(Inventory::default().insert_for(old, stack), Some(stack));
        }
        let data = serde_json::to_value(stack).unwrap();
        assert_eq!(data["meta"], serde_json::json!({"material":0}));
        assert_eq!(serde_json::from_value::<Stack>(data).unwrap(), stack);
        for bad in [Stack { meta: 1, ..stack }, pile(id, 65), pile(id, 0)] {
            assert!(!bad.valid());
            assert_eq!(placement::block(bad), None);
            assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
        }
    }
}

#[test]
fn only_rough_stone_and_rough_slabs_make_chiseled_blocks() {
    for (base, other) in [(4122, 4135), (4135, 4122)] {
        for (input, output, slots, count) in [
            (0, 1, &[0, 1, 3, 4][..], 4),
            (1, 2, &[0, 1, 3, 4], 4),
            (4, 3, &[0, 3], 1),
            (0, 10, &[0, 1, 2, 3, 4, 5], 6),
            (1, 11, &[0, 1, 2, 3, 4, 5], 6),
            (2, 12, &[0, 1, 2, 3, 4, 5], 6),
        ] {
            let mut grid = CraftGrid::default();
            for &slot in slots {
                grid.slots[slot] = Some(Stack::one(base + input));
            }
            let bench = output >= 10;
            grid.slots[0] = Some(Stack::one(other + input));
            assert_eq!(grid.result(bench), None);
            grid.slots[0] = Some(Stack::one(base + input));
            assert_eq!(
                grid.collect(bench, &mut Inventory::default()),
                Some(pile(base + output, count))
            );
            assert_eq!(grid.slots, [None; 9]);
        }
        for invalid in [base + 5, base + 6] {
            let mut grid = CraftGrid::default();
            grid.slots[0] = Some(Stack::one(invalid));
            grid.slots[3] = Some(Stack::one(invalid));
            assert_eq!(grid.result(true), None);
        }
        for (input, outputs) in [
            (0, &[4, 7, 10, 1, 5, 8, 11, 2, 6, 9, 12, 3][..]),
            (1, &[5, 8, 11, 2, 6, 9, 12]),
            (2, &[6, 9, 12]),
        ] {
            let expected = outputs
                .iter()
                .map(|&offset| pile(base + offset, if (4..=6).contains(&offset) { 2 } else { 1 }));
            assert!(choices(Stack::one(base + input)).eq(expected));
        }
        for id in base + 3..=base + 12 {
            assert_eq!(choices(Stack::one(id)).count(), 0);
        }
    }
}

#[test]
fn every_pose_preserves_map_color_and_only_drops_to_pickaxes() {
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
    for (base, ink) in [(4122, 45), (4135, 208)] {
        let mut counts = [0; 13];
        for &b in Block::ALL
            .iter()
            .filter(|b| (base..=base + 12).contains(&b.launch_id()))
        {
            let id = b.launch_id();
            counts[usize::from(id - base)] += 1;
            world.set(4, 116, 4, b);
            let pixels = atlas.survey(&world, &mut map, [4, 4]);
            assert_eq!(pixels[pixels.len() / 2], ink, "{b:?}");
            assert_eq!(Instrument::above(b), Instrument::Drum);
            assert_eq!(b.emission(), 0);
            let full = id < base + 4 || b.is_double_slab();
            if id >= base + 4 {
                let source = b
                    .wall_source()
                    .or_else(|| b.slab().map(|s| s.source))
                    .or_else(|| b.stair().map(|s| s.source()));
                assert_eq!(source, Block::from_launch_id(base + (id - base - 4) % 3));
            }
            assert_eq!(
                shape::supports_trail(b, Block::Rail),
                full || b.is_upper_stair() || b.is_upper_slab()
            );
            assert_eq!(shape::at(b, [Block::Air; 4], true).full(), full);
            assert_eq!(
                lighting::opacity(b),
                if full {
                    15
                } else if b.is_waterlogged() {
                    3
                } else {
                    0
                }
            );
            assert_eq!(placement::pick(b), Some(Stack::one(id)));
            // A diamond axe takes as long as bare hands and yields no masonry.
            for (tool, ticks) in [
                (0, 150),
                (279, 150),
                (270, 23),
                (274, 12),
                (257, 8),
                (278, 6),
                (285, 4),
            ] {
                let mut life = Life::default();
                let mut actor = Explorer::default();
                actor.pack.items.belt[0] = (tool != 0).then(|| Stack::one(tool));
                world.set(4, 116, 4, b);
                for _ in 0..ticks {
                    assert_eq!(world.get(4, 116, 4), b);
                    life.act(&mut world, &mut actor, aim, true, None);
                }
                assert_eq!(
                    world.get(4, 116, 4),
                    if b.is_waterlogged() {
                        Block::Water
                    } else {
                        Block::Air
                    },
                    "{b:?} {tool}"
                );
                let mut drops = life.entities.iter().filter_map(|e| match e.body {
                    Body::Drop(s) => Some(s),
                    _ => None,
                });
                let count = if b.is_double_slab() { 2 } else { 1 };
                let pick = !matches!(tool, 0 | 279);
                assert_eq!(
                    drops.next(),
                    pick.then_some(pile(id, count)),
                    "{b:?} {tool}"
                );
                assert_eq!(drops.next(), None);
            }
        }
        assert_eq!(counts, [1, 1, 1, 1, 5, 5, 5, 16, 16, 16, 2, 2, 2]);
    }
}

#[test]
fn mixed_volcanic_corners_and_wall_heights_follow_neighbors_after_reload() {
    use Block::*;
    let mut w = World::new(8);
    w.set(15, 116, 0, CinnabarBrickWall);
    w.set(16, 116, 0, WetPolishedSulfurWall);
    w.set(17, 116, 0, ChiseledCinnabar);
    w.set(16, 116, 3, WetCinnabarStairsNorth);
    w.set(16, 116, 2, SulfurBrickStairsEast);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    let wall = w.get(16, 116, 0);
    assert_eq!(wall, WetPolishedSulfurWall);
    assert_eq!(wall.wall_source(), Some(PolishedSulfur));
    let bounds = |w: &mut World, collision| {
        shape::resolve(wall, [16, 116, 0], collision, |[x, y, z]| w.get(x, y, z))
            .bounds()
            .unwrap()
            .max
    };
    assert_eq!(bounds(&mut w, false), [16, 14, 11]);
    assert_eq!(bounds(&mut w, true)[1], 24);
    w.set(16, 117, 0, SulfurBricks);
    assert_eq!(bounds(&mut w, false), [16, 16, 11]);
    let stair = w.get(16, 116, 3).stair().unwrap();
    let turn = |w: &mut World| {
        stair.quadrants(shape::horizontal([16, 116, 3], |[x, y, z]| w.get(x, y, z)))
    };
    assert_eq!(turn(&mut w), 0b0010);
    w.set(16, 116, 2, UpperSulfurBrickStairsEast);
    assert_eq!(turn(&mut w), 0b0011);
    w.set(16, 116, 4, PolishedSulfurStairsWest);
    assert_eq!(turn(&mut w), 0b0111);
}
