use rustcraft_voxel::{Block, ChunkPos, Generator, HEIGHT, WIDTH, World, millwater};

#[test]
fn reopening_old_terrain_never_upgrades_even_unvisited_chunks() {
    for generator in [
        Generator::Preview,
        Generator::Launch,
        Generator::LaunchWilderness,
        Generator::Millwater,
    ] {
        let mut world = World::with_generator(64, generator);
        world.set(-5, 110, 7, Block::Tideglass15);
        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        let mut reopened = World::from_bytes(&bytes).unwrap();
        assert_eq!(reopened.generator(), generator);
        assert_eq!(reopened.get(-5, 110, 7), Block::Tideglass15);
        for x in [0, 1, 2, 4, 70] {
            let pos = ChunkPos { x, z: 0 };
            let a = world.column(pos);
            let b = reopened.column(pos);
            for y in 0..HEIGHT {
                for z in 0..WIDTH {
                    for x in 0..WIDTH {
                        assert_eq!(a.get(x, y, z), b.get(x, y, z), "{generator:?} {pos:?}");
                    }
                }
            }
        }
        if generator != Generator::Millwater {
            assert_eq!(
                reopened.surface(36, 0).biome,
                rustcraft_voxel::climate::surface(64, 36, 0).biome
            );
            assert_ne!(reopened.get(42, millwater::deck(64), 0), Block::Water);
        }
    }
}

#[test]
fn a_highland_start_has_a_walkable_grade_all_the_way_to_the_wharf() {
    let seed = (0..10_000)
        .find(|&seed| Generator::Millwater.spawn(seed)[1] == 119)
        .unwrap();
    let mut world = World::new(seed);
    let mut last = 118;
    for x in 0..=32 {
        let h = world.surface(x, 0).height;
        assert!((h - last).abs() <= 1);
        assert!(world.get(x, h, 0).is_solid());
        assert_eq!(world.get(x, h + 1, 0), Block::Air);
        assert_eq!(world.get(x, h + 2, 0), Block::Air);
        last = h;
    }
    assert_eq!(last, millwater::deck(seed));
}
