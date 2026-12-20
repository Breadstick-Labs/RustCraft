use rustcraft_voxel::{Block, ChunkPos, Generator, HEIGHT, WIDTH, World, climate::Biome};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

#[test]
fn released_landscapes_keep_their_exact_blocks_in_both_structure_modes() {
    // The first two digests were captured before adding Uplands. Include
    // both sides of the origin, the wharf, signed borders and remote chunks.
    for (generator, expected) in [
        (
            Generator::Riverbanks,
            "cca21b9997ec14c8ae38f573153ef69bb3eeb9dc3d0d7ab7eebcec12edb8df85",
        ),
        (
            Generator::RiverbanksWilderness,
            "cb19c0385fcc1bf74d02ac4cac560a8f9f032073987aefd400506e770351d376",
        ),
        (
            Generator::Uplands,
            "0ea6b0704f3c21137a726052594bb14d4e18f5d541f9edc9bb8d74a1b80dce53",
        ),
        (
            Generator::UplandsWilderness,
            "0e51518424de7983b1ce99ea33ad2abae47af204e8aabbd7a99b73607ca78bdd",
        ),
    ] {
        let mut hash = Sha256::new();
        for seed in [64, 9472, 0, u64::MAX] {
            for (x, z) in [
                (-21, 12),
                (-9, 0),
                (-9, -1),
                (-1, -1),
                (0, 0),
                (1, -1),
                (2, 1),
                (4, 0),
                (10, 1),
                (24, 5),
                (41, -3),
                (42, 17),
                (100, -200),
            ] {
                let column = generator.column(seed, ChunkPos { x, z });
                for y in 0..HEIGHT {
                    for z in 0..WIDTH {
                        for x in 0..WIDTH {
                            hash.update(column.get(x, y, z).state_id().to_le_bytes());
                        }
                    }
                }
            }
        }
        assert_eq!(format!("{:x}", hash.finalize()), expected, "{generator:?}");
    }
}

#[test]
fn uplands_has_connected_slopes_and_all_fifteen_biomes() {
    let w = World::with_generator(64, Generator::Uplands);
    let mut found = HashSet::new();
    let mut range = (128, 0);
    for x in (-1024..=1024i32).step_by(8) {
        for z in (-1024..=1024i32).step_by(8) {
            if x.abs().max(z.abs()) < 100 {
                continue; // Skip the wharf wall and spawn approach.
            }
            let s = w.surface(x, z);
            found.insert(s.biome);
            range = (range.0.min(s.height), range.1.max(s.height));
            // Include the seams between negative and positive chunks.
            for (nx, nz) in [(x - 1, z), (x, z - 1)] {
                let neighbor = w.surface(nx, nz);
                assert!(
                    (s.height - neighbor.height).abs() <= 10,
                    "unexpected cliff at {x},{z} to {nx},{nz}"
                );
            }
            if matches!(s.biome, Biome::River | Biome::FrozenRiver) {
                assert!(s.height < 62);
            }
        }
    }
    assert_eq!(found.len(), 15, "{found:?}");
    assert!(range.0 < 50 && range.1 > 110, "{range:?}");
}

#[test]
fn seed_64_landmarks_and_farm_starts_survive_reload() {
    use Block::*;
    for generator in [
        Generator::Uplands,
        Generator::UplandsWilderness,
        Generator::EmeraldHighlands,
        Generator::EmeraldHighlandsWilderness,
    ] {
        let mut first = World::with_generator(64, generator);
        first.set(-3, 112, 7, Tideglass15);
        let mut bytes = Vec::new();
        first.snapshot().write_to(&mut bytes).unwrap();
        let mut w = World::from_bytes(&bytes).unwrap();
        assert_eq!(w.generator(), generator);
        assert_eq!(w.get(-3, 112, 7), Tideglass15);
        for (x, y, z, biome, material) in [
            (-111, 80, 111, Biome::BirchGrove, BirchLog),
            (-81, 80, -36, Biome::Taiga, SpruceLog),
            (-102, 100, -303, Biome::HighPeaks, Snow),
            (-320, 79, -148, Biome::SandstoneBluffs, Sandstone),
            (-940, 110, -348, Biome::SandstoneBluffs, Clay),
        ] {
            assert_eq!(w.surface(x, z).biome, biome);
            assert_eq!(w.get(x, y, z), material);
        }
        assert_eq!(w.get(-23, 76, 161), Sand);
        for y in [77, 78] {
            assert_eq!(w.get(-23, y, 161), Cactus);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                assert!(!w.get(-23 + dx, y, 161 + dz).is_solid());
            }
        }
        for y in [63, 64] {
            assert_eq!(w.get(53, y, 39), SugarCane);
        }
        assert!(
            [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .any(|(dx, dz)| w.get(53 + dx, 62, 39 + dz).is_water())
        );
        assert_eq!(w.get(33, 66, -13) == SugarCane, generator.has_millwater());
    }
}
