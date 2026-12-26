use rustcraft_voxel::{ChunkPos, Generator, HEIGHT, WIDTH};
use sha2::{Digest, Sha256};

#[test]
fn pre_woodland_worlds_retain_their_exact_columns() {
    // Recorded before introducing the new forests. Include village and river
    // crossings, negative coordinates, launch spawn and remote terrain.
    let mut digest = Sha256::new();
    for version in 1..=13 {
        let g = Generator::from_version(version).unwrap();
        assert_eq!(g as u16, version);
        for (seed, x, z) in [
            (15, 130, 92),
            (6, -1548, -1856),
            (32, -279, 0),
            (1, 0, 0),
            (41, 62, -13),
            (100, 700, 312),
            (99, -1234, -768),
            (1, 0, 124),
            (73, 510, -2000),
        ] {
            let column = g.column(seed, ChunkPos::at(x, z));
            for y in 0..HEIGHT {
                for z in 0..WIDTH {
                    for x in 0..WIDTH {
                        digest.update(column.get(x, y, z).state_id().to_le_bytes());
                    }
                }
            }
        }
    }
    assert_eq!(
        format!("{:x}", digest.finalize()),
        "ec4498830244b20f7deb39599ae617d5c4e7e956ff2b84f87c5ef31bec8987fc"
    );
}

#[test]
fn woodland_and_grove_columns_keep_their_saved_ids() {
    // Include the original pale oak and mangrove habitats, the spawn
    // plateau, distant Nether regions and negative chunk coordinates.
    let mut digest = Sha256::new();
    for version in 14..=16 {
        let g = Generator::from_version(version).unwrap();
        assert_eq!(g as u16, version);
        for (seed, x, z) in [
            (64, -1020, -880),
            (64, -1017, -529),
            (64, -993, -568),
            (9472, 0, 0),
            (9472, 256, 0),
            (1, -320, -256),
            (871, -96, 80),
            (445, 240, -144),
            (99, -1234, -768),
        ] {
            let column = g.column(seed, ChunkPos::at(x, z));
            for y in 0..HEIGHT {
                for z in 0..WIDTH {
                    for x in 0..WIDTH {
                        digest.update(column.get(x, y, z).state_id().to_le_bytes());
                    }
                }
            }
        }
    }
    assert_eq!(
        format!("{:x}", digest.finalize()),
        "f676eb8e5d107d312d82306dc08d631508f48aebcd1def0cd2717cdb385774ad"
    );
}

#[test]
fn new_worlds_have_reproducible_woodland_versions() {
    assert_eq!(Generator::Woodlands as u16, 14);
    assert_eq!(Generator::WoodlandsWilderness as u16, 15);
    assert_eq!(Generator::Quarry as u16, 17);
    assert_eq!(Generator::QuarryWilderness as u16, 18);
    assert_eq!(Generator::NetherQuarry as u16, 19);
    assert_eq!(Generator::Bamboo as u16, 20);
    assert_eq!(Generator::BambooWilderness as u16, 21);
    assert_eq!(Generator::LushCaves as u16, 22);
    assert_eq!(Generator::LushCavesWilderness as u16, 23);
    assert_eq!(Generator::Reefs as u16, 24);
    assert_eq!(Generator::ReefsWilderness as u16, 25);
    assert_eq!(Generator::Apiaries as u16, 26);
    assert_eq!(Generator::ApiariesWilderness as u16, 27);
    assert_eq!(Generator::Watersheds as u16, 47);
    assert_eq!(Generator::WatershedsWilderness as u16, 48);
    assert_eq!(Generator::Fields as u16, 54);
    assert_eq!(Generator::FieldsWilderness as u16, 55);
    assert_eq!(Generator::CURRENT, Generator::Fields);
    assert_eq!(Generator::WILDERNESS, Generator::FieldsWilderness);
    for g in [
        Generator::Quarry,
        Generator::QuarryWilderness,
        Generator::Bamboo,
        Generator::BambooWilderness,
        Generator::LushCaves,
        Generator::LushCavesWilderness,
        Generator::Reefs,
        Generator::ReefsWilderness,
        Generator::Apiaries,
        Generator::ApiariesWilderness,
        Generator::Landmarks,
        Generator::Natural,
        Generator::NaturalWilderness,
        Generator::CopperVeins,
        Generator::Trials,
        Generator::CopperVeinsWilderness,
        Generator::Watersheds,
        Generator::WatershedsWilderness,
        Generator::CURRENT,
        Generator::WILDERNESS,
    ] {
        assert!(g.has_woodlands() && g.has_quarry());
        assert_eq!(
            g.has_apiaries(),
            matches!(
                g,
                Generator::Apiaries
                    | Generator::ApiariesWilderness
                    | Generator::Landmarks
                    | Generator::Natural
                    | Generator::Cages
                    | Generator::Tall
                    | Generator::TallWilderness
                    | Generator::NaturalWilderness
                    | Generator::CopperVeins
                    | Generator::Trials
                    | Generator::Watersheds
                    | Generator::CopperVeinsWilderness
                    | Generator::WatershedsWilderness
                    | Generator::Fields
                    | Generator::FieldsWilderness
            )
        );
        assert_eq!(
            g.has_reefs(),
            matches!(
                g,
                Generator::Reefs
                    | Generator::ReefsWilderness
                    | Generator::Apiaries
                    | Generator::ApiariesWilderness
                    | Generator::Landmarks
                    | Generator::Natural
                    | Generator::Cages
                    | Generator::Tall
                    | Generator::TallWilderness
                    | Generator::NaturalWilderness
                    | Generator::CopperVeins
                    | Generator::Trials
                    | Generator::Watersheds
                    | Generator::CopperVeinsWilderness
                    | Generator::WatershedsWilderness
                    | Generator::Fields
                    | Generator::FieldsWilderness
            )
        );
        assert_eq!(
            g.has_gardens(),
            matches!(
                g,
                Generator::LushCaves
                    | Generator::LushCavesWilderness
                    | Generator::Reefs
                    | Generator::ReefsWilderness
                    | Generator::Apiaries
                    | Generator::ApiariesWilderness
                    | Generator::Landmarks
                    | Generator::Natural
                    | Generator::Cages
                    | Generator::Tall
                    | Generator::TallWilderness
                    | Generator::NaturalWilderness
                    | Generator::CopperVeins
                    | Generator::Trials
                    | Generator::Watersheds
                    | Generator::CopperVeinsWilderness
                    | Generator::WatershedsWilderness
                    | Generator::Fields
                    | Generator::FieldsWilderness
            )
        );
        assert_eq!(
            g.has_bamboo(),
            matches!(
                g,
                Generator::Bamboo
                    | Generator::BambooWilderness
                    | Generator::LushCaves
                    | Generator::LushCavesWilderness
                    | Generator::Reefs
                    | Generator::ReefsWilderness
                    | Generator::Apiaries
                    | Generator::ApiariesWilderness
                    | Generator::Landmarks
                    | Generator::Natural
                    | Generator::Cages
                    | Generator::Tall
                    | Generator::TallWilderness
                    | Generator::NaturalWilderness
                    | Generator::CopperVeins
                    | Generator::Trials
                    | Generator::Watersheds
                    | Generator::CopperVeinsWilderness
                    | Generator::WatershedsWilderness
                    | Generator::Fields
                    | Generator::FieldsWilderness
            )
        );
        assert_eq!(Generator::from_version(g as u16), Some(g));
        assert_eq!(
            g.structures(),
            matches!(
                g,
                Generator::Quarry
                    | Generator::Bamboo
                    | Generator::LushCaves
                    | Generator::Reefs
                    | Generator::Apiaries
                    | Generator::Landmarks
                    | Generator::Natural
                    | Generator::CopperVeins
                    | Generator::Trials
                    | Generator::Watersheds
                    | Generator::Fields
            )
        );
        assert_eq!(g.has_mason_houses(), g.structures());
        assert!(g.has_emeralds());
    }
}
use rustcraft_voxel::{Block, World, climate::Biome};

#[test]
fn hills_and_forests_keep_the_same_heights_and_only_specialize_suitable_ground() {
    use Biome::*;
    let mut habitats = std::collections::HashSet::new();
    let land = World::with_generator(64, Generator::Woodlands);
    let old = World::with_generator(64, Generator::MasonVillages);
    for x in (-1024..=1024_i32).step_by(8) {
        for z in (-1024..=1024_i32).step_by(8) {
            let a = land.surface(x, z);
            let b = old.surface(x, z);
            assert_eq!(a.height, b.height);
            habitats.insert(a.biome);
            if x.abs().max(z.abs()) < 104 || a.biome == b.biome {
                assert_eq!(a.biome, b.biome);
            } else {
                match a.biome {
                    MangroveSwamp => assert_eq!(b.biome, Swamp),
                    Savanna => assert_eq!(b.biome, Plains),
                    PaleGarden | DarkForest | DappledForest | Jungle | CherryGrove => {
                        assert!(matches!(b.biome, Forest | BirchGrove))
                    }
                    other => panic!("unexpected replacement {other:?}"),
                }
            }
        }
    }
    assert_eq!(habitats.len(), 22, "{habitats:?}");
}

#[test]
fn seven_new_tree_species_survive_chunk_borders_reordered_reads_and_save_reload() {
    use Block::*;
    // Every landfall is on a column boundary, well outside Millwater.
    let samples = [
        (-1020, 67, -880, PaleOakLog),
        (-1024, 76, -571, YellowPoplarLeaves),
        (-1024, 73, -569, PoplarLog),
        (-1009, 75, -544, JungleLog),
        (-1017, 61, -529, MuddyMangroveRoots),
        (-1017, 62, -529, WetMangroveRoots),
        (-1024, 69, -804, DarkOakLog),
        // A neighboring clearing must not be filled by another broad crown.
        (-1024, 72, -369, Air),
        (-1024, 69, -263, AcaciaLog),
        (-995, 81, -576, RedPoplarLeaves),
        (-993, 79, -568, CherryLog),
        (-1008, 68, -532, HangingPropagule4),
        (-1008, 66, -530, MangroveLog),
        (-977, 85, -574, OrangePoplarLeaves),
    ];
    for generator in [Generator::Woodlands, Generator::WoodlandsWilderness] {
        let mut world = World::with_generator(64, generator);
        for (x, y, z, b) in samples {
            assert_eq!(world.get(x, y, z), b, "{generator:?} at {x},{y},{z}");
            if b == HangingPropagule4 {
                assert_eq!(world.get(x, y + 1, z), MangroveLeaves);
            }
            if matches!(b, PaleOakLog | DarkOakLog) {
                assert!([-1, 1].into_iter().any(|d| world.get(x + d, y, z) == b));
                assert!([-1, 1].into_iter().any(|d| world.get(x, y, z + d) == b));
            }
        }
        world.set(-1024, 69, -263, Air);
        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        let mut reloaded = World::from_bytes(&bytes).unwrap();
        assert_eq!(reloaded.generator(), generator);
        for (x, y, z, b) in samples.into_iter().rev() {
            assert_eq!(reloaded.get(x, y, z), if b == AcaciaLog { Air } else { b });
            for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                for dy in -1..=8 {
                    assert_eq!(
                        reloaded.get(x + dx, y + dy, z + dz),
                        world.get(x + dx, y + dy, z + dz)
                    );
                }
            }
        }
    }
}
