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
fn prismarine_inventory_preserves_each_identity_and_rejects_pose_metadata() {
    use Block::*;
    let blocks = [
        (Prismarine, "prismarine"),
        (PrismarineBricks, "prismarine_bricks"),
        (DarkPrismarine, "dark_prismarine"),
        (SeaLantern, "sea_lantern"),
        (PrismarineSlab, "prismarine_slab"),
        (PrismarineBrickSlab, "prismarine_brick_slab"),
        (DarkPrismarineSlab, "dark_prismarine_slab"),
        (PrismarineStairs, "prismarine_stairs"),
        (PrismarineBrickStairs, "prismarine_brick_stairs"),
        (DarkPrismarineStairs, "dark_prismarine_stairs"),
        (PrismarineWall, "prismarine_wall"),
    ];
    let materials = [
        (648, None, "prismarine_shard"),
        (649, None, "prismarine_crystals"),
    ];
    let mappings = blocks
        .into_iter()
        .enumerate()
        .map(|(i, (b, key))| (4111 + i as u16, Some(b), key));
    for (id, block, key) in mappings.chain(materials) {
        let stack = pile(id, 64);
        let def = item(id).unwrap();
        assert_eq!(
            (def.block_key, def.item_key),
            (block.map(|_| key), Some(key))
        );
        assert_eq!(placement::block(stack), block);
        let mut entries =
            creative::search(key).filter(|(i, _, _)| creative::key(*i as usize) == Some(key));
        let (slot, actual, _) = entries.next().unwrap();
        assert_eq!(actual, stack);
        assert!(entries.next().is_none());
        assert_eq!(ItemSet::Chest.palette(slot as usize), None);
        assert!(!ItemSet::Chest.allows(stack));
        assert_eq!(ItemSet::Current.palette(slot as usize), Some(stack));
        let data = serde_json::to_value(stack).unwrap();
        assert_eq!(data["meta"]["material"], 0);
        assert_eq!(serde_json::from_value::<Stack>(data).unwrap(), stack);
        for meta in [1, 16, u64::MAX] {
            let bad = Stack { meta, ..stack };
            assert!(!bad.valid());
            assert_eq!(placement::block(bad), None);
            assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
        }
    }
}

#[test]
fn shards_take_black_dye_for_dark_prismarine_and_crystals_for_lanterns() {
    for (id, pattern) in [
        (4111, [648, 648, 0, 648, 648, 0, 0, 0, 0]),
        (4112, [648; 9]),
        (4113, [648, 648, 648, 648, 351, 648, 648, 648, 648]),
        (4114, [648, 649, 648, 649, 649, 649, 648, 649, 648]),
        (4121, [4111, 4111, 4111, 4111, 4111, 4111, 0, 0, 0]),
    ] {
        let mut grid = CraftGrid {
            slots: pattern.map(|k| (k != 0).then(|| Stack::one(k))),
        };
        let bench = id != 4111;
        if bench {
            assert_eq!(grid.result(false), None);
        }
        let original = grid.slots[4];
        for wrong in [
            Stack::one(601),
            Stack {
                meta: 15,
                ..Stack::one(351)
            },
            Stack::one(4112),
        ] {
            grid.slots[4] = Some(wrong);
            assert_eq!(grid.result(bench), None);
        }
        grid.slots[4] = original;
        let result = pile(id, if id == 4121 { 6 } else { 1 });
        assert_eq!(grid.collect(bench, &mut Inventory::default()), Some(result));
        assert_eq!(grid.slots, [None; 9]);
    }
    for id in 4111..=4113 {
        let mut results = vec![Stack::one(id + 7), pile(id + 4, 2)];
        if id == 4111 {
            results.push(Stack::one(4121));
        }
        assert!(choices(Stack::one(id)).eq(results));
    }
    assert!(choices(Stack::one(4114)).next().is_none());
}

#[test]
fn mining_all_prismarine_poses_preserves_the_material_and_water() {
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
    let mut counts = [0; 11];
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4111..=4121))
    {
        let id = b.launch_id();
        counts[usize::from(id - 4111)] += 1;
        let source = match id {
            4115 | 4118 | 4121 => Some(Block::Prismarine),
            4116 | 4119 => Some(Block::PrismarineBricks),
            4117 | 4120 => Some(Block::DarkPrismarine),
            _ => None,
        };
        assert_eq!(
            b.slab()
                .map(|s| s.source)
                .or_else(|| b.stair().map(|s| s.source()))
                .or_else(|| b.wall_source()),
            source,
            "{b:?}"
        );
        let lantern = b == Block::SeaLantern;
        world.set(4, 116, 4, b);
        let pixels = atlas.survey(&world, &mut map, [4, 4]);
        let ink = match id {
            4111 | 4115 | 4118 | 4121 => 137,
            4114 => 171,
            _ => 226,
        };
        assert_eq!(pixels[pixels.len() / 2], ink, "{b:?}");
        assert_eq!(
            Instrument::above(b),
            if lantern {
                Instrument::Hat
            } else {
                Instrument::Drum
            }
        );
        assert_eq!(placement::pick(b), Some(Stack::one(id)));
        let times = if lantern { [9, 9, 9] } else { [150, 23, 6] };
        for (tool, ticks) in [0, 270, 278].into_iter().zip(times) {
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
            if lantern {
                assert!(matches!(
                    drops.next(),
                    Some(Stack {
                        id: 649,
                        meta: 0,
                        count: 2..=3
                    })
                ));
            } else {
                let count = if b.is_double_slab() { 2 } else { 1 };
                assert_eq!(drops.next(), (tool != 0).then_some(pile(id, count)));
            }
            assert_eq!(drops.next(), None);
        }
    }
    assert_eq!(counts, [1, 1, 1, 1, 5, 5, 5, 16, 16, 16, 2]);
}

#[test]
fn old_clients_cannot_mine_projected_masonry_or_place_stale_stacks() {
    use rustcraft_survival::life::Command;
    let mut w = World::new(9);
    let aim = Aim {
        feet: [4.5, 116., 6.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([4, 116, 4], [4, 116, 5])),
        can_place: true,
    };
    for set in [ItemSet::Original, ItemSet::Copper, ItemSet::Chest] {
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4111..=4121))
        {
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.item_set = set;
            actor.pack.items.belt[0] = Some(Stack::one(278));
            w.set(4, 116, 4, b);
            for _ in 0..16 {
                assert_eq!(life.act(&mut w, &mut actor, aim, true, None).changed, None);
            }
            assert_eq!(w.get(4, 116, 4), b);
            assert!(life.entities.is_empty());
            let stack = Stack::one(b.launch_id());
            actor.pack.items.belt[0] = Some(stack);
            w.set(4, 116, 4, Block::Stone);
            w.set(4, 116, 5, Block::Air);
            assert_eq!(
                life.act(&mut w, &mut actor, aim, false, Some(Command::Use))
                    .changed,
                None
            );
            assert_eq!(w.get(4, 116, 5), Block::Air);
            assert_eq!(actor.pack.items.belt[0], Some(stack));
        }
    }
}

#[test]
fn submerged_prismarine_wall_rejoins_after_reload_and_lantern_lights_water() {
    use Block::*;
    let mut w = World::new(8);
    w.set(15, 116, 0, BrickWall);
    w.set(16, 116, 0, WetPrismarineWall);
    w.set(17, 116, 0, DarkPrismarine);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    let wall = w.get(16, 116, 0);
    assert_eq!(wall, WetPrismarineWall);
    assert_eq!(wall.wall_source(), Some(Prismarine));
    assert_eq!(lighting::opacity(wall), 3);
    assert_eq!(lighting::opacity(PrismarineWall), 0);
    let bounds = |w: &mut World, collision| {
        shape::resolve(wall, [16, 116, 0], collision, |[x, y, z]| w.get(x, y, z))
            .bounds()
            .unwrap()
            .max
    };
    assert_eq!(bounds(&mut w, false), [16, 14, 11]);
    assert_eq!(bounds(&mut w, true)[1], 24);
    w.set(16, 117, 0, PrismarineBricks);
    assert_eq!(bounds(&mut w, false), [16, 16, 11]);
    w.set(16, 117, 0, Water);
    w.set(17, 116, 0, DarkPrismarineSlab);
    assert_eq!(bounds(&mut w, false), [12, 16, 12]);
    assert_eq!(lighting::opacity(SeaLantern), 15);
    assert_eq!(SeaLantern.emission(), 15);
    w.set(15, 117, 0, SeaLantern);
    assert_eq!(w.light_at([16, 117, 0], 0), 12);
    w.set(15, 117, 0, Prismarine);
    assert_eq!(w.light_at([16, 117, 0], 0), 0);
}
