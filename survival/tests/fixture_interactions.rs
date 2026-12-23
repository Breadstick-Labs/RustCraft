//! Exercise the player and save paths together, including dimensions that
//! can retain a saved wet pose but will evaporate newly poured water.
use rustcraft_survival::{
    ItemSet, Stack,
    life::{Aim, Body, Command, Explorer, Life},
};
use rustcraft_voxel::{Block, ChunkPos, Column, Generator, World};

type Cell = [i32; 3];

fn aim([x, y, z]: Cell, adjacent: Cell) -> Aim {
    Aim {
        feet: [x as f32 + 0.5, y as f32 - 1., z as f32 + 3.5],
        direction: [0., -0.2, -1.],
        slot: 0,
        hit: Some(([x, y, z], adjacent)),
        can_place: true,
    }
}

fn fixtures() -> impl Iterator<Item = Block> {
    Block::ALL
        .iter()
        .copied()
        .filter(|b| matches!(b.launch_id(), 4174..=4177 | 4179..=4186))
}

fn load_room(world: &mut World) {
    for x in -1..=1 {
        for z in -1..=1 {
            world.install(ChunkPos { x, z }, Column::empty());
        }
    }
}

#[test]
fn replacing_supports_after_reload_detaches_each_mount_once_but_leaves_rods() {
    let current = Generator::CURRENT;
    for generator in [
        current,
        Generator::WILDERNESS,
        current.nether(),
        current.end(),
    ] {
        let mut world = World::with_generator(68, generator);
        load_room(&mut world);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let mut sites = Vec::new();
        for (index, block) in fixtures().enumerate() {
            // Six blocks apart so even the brightest neighbor cannot mask a dim source.
            let i = index as i32;
            let site = [1 + i % 3 * 6, 20 + i / 9 * 6, 1 + i / 3 % 3 * 6];
            let offset = block
                .support()
                .unwrap_or_else(|| block.end_rod_facing().unwrap().map(|v| -v));
            let anchor: Cell = std::array::from_fn(|k| site[k] + offset[k]);
            let base = if block.lantern_hanging() == Some(true) {
                Block::IronChain
            } else {
                Block::Stone
            };
            world.set(anchor[0], anchor[1], anchor[2], base);
            let medium = if block.is_waterlogged() {
                Block::Water
            } else {
                Block::Air
            };
            world.set(site[0], site[1], site[2], medium);
            let stack = Stack::one(block.launch_id());
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = Some(stack);
            for set in [ItemSet::Chest, ItemSet::Current] {
                actor.item_set = set;
                let placed = set == ItemSet::Current;
                let out = life.act(
                    &mut world,
                    &mut actor,
                    aim(anchor, site),
                    false,
                    Some(Command::Use),
                );
                assert_eq!(
                    out.changed,
                    placed.then_some(site),
                    "{generator:?} {block:?}"
                );
                assert_eq!(actor.pack.items.belt[0], (!placed).then_some(stack));
                assert_eq!(
                    world.loaded_block(site),
                    Some(if placed { block } else { medium })
                );
            }
            sites.push((site, anchor, block));
        }
        assert_eq!(sites.len(), 51);
        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        let mut world = World::from_bytes(&bytes).unwrap();
        load_room(&mut world);
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert_eq!(world.generator(), generator);
        for &(site, _, block) in &sites {
            assert_eq!(world.loaded_block(site), Some(block));
            assert_eq!(world.light_at(site, 0), block.emission(), "{block:?}");
        }
        assert!(life.nearest_light([7.5, 24., 7.5]).is_some());
        // Swap directly to a solid but unsuitable support, without an air update.
        for &(_, anchor, _) in &sites {
            assert!(life.change(&mut world, anchor, Block::IronChainX));
        }
        // Placement and replacement wake more cells than fit in one tick.
        for _ in 0..9 {
            life.tick(&mut world, &[[7.5, 35., 7.5]]);
        }
        assert_eq!(life.nearest_light([7.5, 24., 7.5]), None);
        let mut drops = life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect::<Vec<_>>();
        for (site, _, block) in sites {
            if block.end_rod_facing().is_some() {
                assert_eq!(world.loaded_block(site), Some(block));
            } else {
                let expected = if block.is_waterlogged() {
                    Block::Water
                } else {
                    Block::Air
                };
                assert_eq!(
                    world.loaded_block(site),
                    Some(expected),
                    "{generator:?} {block:?}"
                );
                assert!(
                    world.light_at(site, 0) < block.emission(),
                    "stale light at {site:?}"
                );
                let item = Stack::one(block.launch_id());
                let index = drops
                    .iter()
                    .position(|&s| s == item)
                    .unwrap_or_else(|| panic!("missing {block:?}"));
                drops.swap_remove(index);
            }
        }
        assert!(drops.is_empty());
    }
}

#[test]
fn pouring_and_draining_preserve_lantern_finish_and_mount() {
    let site = [15, 116, 1];
    let adjacent = [16, 116, 1];
    for generator in [Generator::CURRENT, Generator::CURRENT.nether()] {
        let mut world = World::with_generator(98, generator);
        load_room(&mut world);
        for dry in fixtures().filter(|b| b.lantern_hanging().is_some() && !b.is_waterlogged()) {
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = Some(Stack::one(326));
            world.set(15, 116 + dry.support().unwrap()[1], 1, Block::Stone);
            world.set(15, 116, 1, dry);
            for fill in [true, false] {
                let out = life.act(
                    &mut world,
                    &mut actor,
                    aim(site, adjacent),
                    false,
                    Some(Command::Use),
                );
                let wet = fill && !generator.is_nether();
                let bucket = if fill || generator.is_nether() {
                    325
                } else {
                    326
                };
                assert_eq!(
                    out.changed,
                    (fill || !generator.is_nether()).then_some(site)
                );
                assert_eq!(world.loaded_block(site), Some(dry.with_waterlogged(wet)));
                assert_eq!(world.loaded_block(adjacent), Some(Block::Air));
                assert_eq!(actor.pack.items.belt[0], Some(Stack::one(bucket)));
                assert!(life.entities.is_empty());
            }
        }
    }
}
