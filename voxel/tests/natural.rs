use rustcraft_voxel::{
    Block, ChunkPos, Generator, HEIGHT, WIDTH, World,
    structures::{Kind, sites_in},
};

#[test]
fn fresh_terrain_has_no_fixed_route_in_either_load_order() {
    // Cover the entire old terrain override and a border on each side.
    let positions: Vec<_> = (-3..=2)
        .flat_map(|z| (-1..=6).map(move |x| ChunkPos { x, z }))
        .collect();
    for (seed, counter, spawner) in [
        (64, Block::Dirt, [63, 41, 0]),
        (3905553, Block::SnowLayer, [72, 18, -7]),
    ] {
        let terrain = World::with_generator(seed, Generator::ApiariesWilderness);
        for (version, generator, structures) in [
            (31, Generator::Natural, true),
            (35, Generator::Cages, true),
            (37, Generator::Tall, true),
            (32, Generator::NaturalWilderness, false),
            (41, Generator::CopperVeins, true),
            (46, Generator::Trials, true),
            (42, Generator::CopperVeinsWilderness, false),
            (38, Generator::TallWilderness, false),
        ] {
            assert_eq!(Generator::from_version(version), Some(generator));
            assert_eq!(generator.structures(), structures);
            assert!(!generator.has_millwater());
            let mut forward = World::with_generator(seed, generator);
            let mut reverse = World::with_generator(seed, generator);
            for &pos in &positions {
                forward.column(pos);
            }
            for &pos in positions.iter().rev() {
                let a = forward.loaded(pos).unwrap();
                let b = reverse.column(pos);
                for z in 0..WIDTH {
                    for x in 0..WIDTH {
                        let wx = pos.x * 16 + x as i32;
                        let wz = pos.z * 16 + z as i32;
                        // Wilderness already had the unmodified landform.
                        assert_eq!(
                            forward.surface(wx, wz).height,
                            terrain.surface(wx, wz).height
                        );
                        for y in 0..HEIGHT {
                            let block = a.get(x, y, z);
                            assert_eq!(block, b.get(x, y, z), "{seed} {generator:?} {wx},{y},{wz}");
                            assert!(
                                !(123..=127).contains(&block.launch_id()),
                                "{block:?} at {wx},{y},{wz}"
                            );
                            assert!(
                                !(243..=265).contains(&block.state_id()),
                                "{block:?} at {wx},{y},{wz}"
                            );
                        }
                    }
                }
            }
            let [x, y, z] = generator.spawn(seed);
            assert_eq!(forward.get(x, y - 1, z), Block::Grass);
            assert_eq!(forward.get(x, y, z), Block::Air);
            assert_eq!(forward.get(x, y + 1, z), Block::Air);
            assert_eq!([x, y, z], [0, 66, 0]);
            let [a, b, c] = spawner;
            let cage = forward.get(a, b, c);
            assert_eq!(cage.launch_id() == Block::Spawner.launch_id(), structures);
            assert_eq!(cage.configured_spawner(), generator.has_configured_cages());
            let mut bytes = Vec::new();
            forward.snapshot().write_to(&mut bytes).unwrap();
            let mut restored = World::from_bytes(&bytes).unwrap();
            assert_eq!(restored.generator(), generator);
            for (x, z, block) in [
                (26, -2, counter),
                (72, 0, Block::Stone),
                (74, 0, Block::Stone),
            ] {
                assert_eq!(forward.get(x, y, z), block);
                assert_eq!(restored.get(x, y, z), block);
            }
        }
    }
}

#[test]
fn villages_can_use_the_former_reserve() {
    let seed = 235;
    let [x, y, z] = [40, 68, 56];
    let pos = ChunkPos::at(x, z);
    for generator in [
        Generator::Landmarks,
        Generator::Natural,
        Generator::NaturalWilderness,
        Generator::Trials,
        Generator::CopperVeinsWilderness,
    ] {
        let village = sites_in(generator, seed, pos)
            .iter()
            .any(|site| site.kind == Kind::TaigaVillage && site.origin == [x, y, z]);
        assert_eq!(
            village,
            matches!(generator, Generator::Natural | Generator::Trials)
        );
        let mut world = World::with_generator(seed, generator);
        assert_eq!(world.get(x, y + 1, z) == Block::Water, village);
        assert_eq!(world.get(x, y, z) == Block::Water, village);
    }
}
