use rustcraft_voxel::{Block, ChunkPos, Generator, HEIGHT, WIDTH, World, millwater};

#[test]
fn riverbanks_adds_harvestable_cane_without_rewriting_older_shores() {
    for (new, old) in [
        (Generator::Riverbanks, Generator::Millwater),
        (Generator::RiverbanksWilderness, Generator::LaunchWilderness),
    ] {
        let seed = 64;
        let mut w = World::with_generator(seed, new);
        let mut roots = Vec::new();
        for z in -4..=4 {
            for x in -4..=4 {
                let pos = ChunkPos { x, z };
                let before = old.column(seed, pos);
                let after = w.column(pos);
                for y in 0..HEIGHT {
                    for lz in 0..WIDTH {
                        for lx in 0..WIDTH {
                            let old = before.get(lx, y, lz);
                            assert_ne!(old, Block::SugarCane, "old shores must stay unchanged");
                            let b = after.get(lx, y, lz);
                            if b == old {
                                continue;
                            }
                            assert_eq!((old, b), (Block::Air, Block::SugarCane));
                            let substrate = after.get(lx, y - 1, lz);
                            if substrate != Block::SugarCane {
                                assert!(matches!(
                                    substrate,
                                    Block::Grass | Block::Dirt | Block::Sand | Block::Mycelium
                                ));
                                roots.push([16 * x + lx as i32, y as i32, 16 * z + lz as i32]);
                            }
                        }
                    }
                }
            }
        }
        // A repeatable Survival start, including worlds without structures.
        assert!(roots.contains(&[14, 63, -47]));
        assert_eq!(w.get(143, 75, -34), Block::Cactus);
        assert_eq!(w.get(143, 74, -34), Block::Sand);
        if new.has_millwater() {
            assert!(roots.contains(&[33, 66, -13]));
        }
        for [x, y, z] in roots {
            assert!(
                [[1, 0], [-1, 0], [0, 1], [0, -1]]
                    .into_iter()
                    .any(|[dx, dz]| w.get(x + dx, y - 1, z + dz).is_water())
            );
            assert_ne!(w.get(x, y + 3, z), Block::SugarCane);
        }
    }
}

#[test]
fn reopening_old_terrain_never_upgrades_even_unvisited_chunks() {
    for generator in [
        Generator::Preview,
        Generator::Launch,
        Generator::LaunchWilderness,
        Generator::Millwater,
        Generator::Riverbanks,
        Generator::RiverbanksWilderness,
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
        if !generator.has_millwater() {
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
    let mut world = World::with_generator(seed, Generator::Landmarks);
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

#[test]
fn legacy_spawn_columns_match_pre_removal_worlds() {
    use sha2::{Digest, Sha256};
    // Block states from generator versions 27 and 28 before introducing
    // Natural. Cover the old route, neighboring columns and signed borders.
    let mut digest = Sha256::new();
    for generator in [Generator::ApiariesWilderness, Generator::Landmarks] {
        for seed in [64, 3905553] {
            for z in -3..=2 {
                for x in -1..=6 {
                    let c = generator.column(seed, ChunkPos { x, z });
                    for y in 0..HEIGHT {
                        for lz in 0..WIDTH {
                            for lx in 0..WIDTH {
                                digest.update(c.get(lx, y, lz).state_id().to_le_bytes());
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(
        format!("{:x}", digest.finalize()),
        "13f5b9b93db064a387bf2c98d1c168454d33f92a64b0fdd95c1b9dde5b75d72a"
    );
}

#[test]
fn old_landmark_edits_survive_newly_explored_neighbors_and_resave() {
    let mut world = World::with_generator(64, Generator::Landmarks);
    let y = millwater::deck(world.seed()) + 1;
    assert_eq!(world.get(26, y, -2), Block::MillCounter);
    assert!(world.set(26, y, -2, Block::Air));
    assert!(world.set(31, y, -2, Block::Waylamp));
    assert_eq!(world.loaded_count(), 1);
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    let mut reopened = World::from_bytes(&bytes).unwrap();
    assert_eq!(reopened.generator(), Generator::Landmarks);
    assert_eq!(reopened.get(32, y - 1, -2), Block::Planks);
    assert_eq!(reopened.get(31, y, -2), Block::Waylamp);
    assert_eq!(reopened.get(26, y, -2), Block::Air);
    assert_eq!(reopened.get(74, y, 0), Block::HallCoffer);
    let mut again = Vec::new();
    reopened.snapshot().write_to(&mut again).unwrap();
    assert_eq!(bytes, again);
}
