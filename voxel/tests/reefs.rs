//! Archived home versions must remain reproducible. These signed routes
//! include attachments crossing positive and negative column boundaries.
use rustcraft_voxel::{Block, ChunkPos, Generator, HEIGHT, WIDTH, World, climate::Biome};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn reef_planting_checks_both_signed_habitats_without_loading_or_promoting_any_save() {
    let mut established = [false; 2];
    for version in 1..=25 {
        let home = Generator::from_version(version).unwrap();
        for (seed, x, z) in [
            (79, 152, 8),
            (17, -445, -312),
            (0, 125, -97),
            (79, -16, 0),
            (79, 0, 0),
        ] {
            let mut bytes = Vec::new();
            World::with_generator(seed, home)
                .snapshot()
                .write_to(&mut bytes)
                .unwrap();
            let w = World::from_bytes(&bytes).unwrap();
            assert_eq!(w.generator(), home);
            let future = World::with_generator(
                seed,
                if home.structures() {
                    Generator::Reefs
                } else {
                    Generator::ReefsWilderness
                },
            );
            let expected = home.is_overworld()
                && matches!(w.surface(x, z).biome, Biome::Ocean | Biome::WarmOcean)
                && rustcraft_voxel::climate::ocean_zone(seed, x.into(), z.into()) == 3
                && future.surface(x, z).biome == Biome::WarmOcean;
            assert_eq!(w.warm_ocean(x, z), expected, "{seed} {home:?} {x} {z}");
            if matches!(version, 22 | 23) && matches!(seed, 79 | 17) && x.abs() >= 104 {
                assert!(expected);
                established[usize::from(x < 0)] = true;
            }
            assert_eq!(w.loaded_count(), 0);
            let mut again = Vec::new();
            w.snapshot().write_to(&mut again).unwrap();
            assert_eq!(again, bytes);
        }
    }
    assert_eq!(established, [true; 2]);
}

type Route = (u64, &'static [(i32, i32)]);
const ROUTES: [Route; 4] = [
    (
        0,
        &[
            (7, -7),
            (7, -6),
            (7, 4),
            (7, 5),
            (8, -7),
            (8, -6),
            (8, 1),
            (9, 0),
        ],
    ),
    (
        17,
        &[
            (12, -25),
            (13, -25),
            (14, -25),
            (15, -25),
            (12, -26),
            (13, -26),
            (15, -26),
            (-28, -20),
            (-28, -29),
        ],
    ),
    (
        79,
        &[
            (10, 0),
            (11, 0),
            (12, -2),
            (12, -1),
            (13, -3),
            (13, 0),
            (14, -3),
            (16, -1),
        ],
    ),
    (
        431,
        &[
            (24, -12),
            (24, -11),
            (24, -10),
            (24, -9),
            (25, -11),
            (26, -11),
            (27, -11),
        ],
    ),
];
const PAIRS: [(Generator, Generator); 2] = [
    (Generator::LushCaves, Generator::Reefs),
    (Generator::LushCavesWilderness, Generator::ReefsWilderness),
];
const OFFSETS: [[i32; 3]; 6] = [
    [0, 1, 0],
    [0, -1, 0],
    [1, 0, 0],
    [-1, 0, 0],
    [0, 0, 1],
    [0, 0, -1],
];
fn same_water(colony: Block, before: Block) {
    assert_eq!(before, Block::Water, "{colony:?}");
    assert!(colony.variant() < 5);
    assert_eq!(colony.is_waterlogged(), colony.launch_id() != 216);
}

#[test]
fn reef_fresh_trips_find_every_live_species_and_heading_in_both_worlds() {
    let mut crossings = 0;
    for (prior, current) in PAIRS {
        for (seed, coords) in ROUTES {
            let mut w = World::with_generator(seed, current);
            let old = World::with_generator(seed, prior);
            let mut found = BTreeMap::new();
            let mut poses = BTreeSet::new();
            for &(x, z) in coords {
                let pos = ChunkPos { x, z };
                let frozen = prior.column(seed, pos);
                let fresh = current.column(seed, pos);
                for i in 0..WIDTH {
                    for k in 0..WIDTH {
                        let a = x * 16 + i as i32;
                        let b = z * 16 + k as i32;
                        let base = old.surface(a, b);
                        let now = w.surface(a, b);
                        assert_eq!(base.height, now.height);
                        if now.biome == Biome::WarmOcean {
                            assert_eq!(base.biome, Biome::Ocean);
                        } else {
                            assert_eq!(base.biome, now.biome);
                        }
                        for j in 0..HEIGHT {
                            let block = fresh.get(i, j, k);
                            let earlier = frozen.get(i, j, k);
                            if block.coral().is_none() {
                                assert_eq!(block, earlier, "{seed} {a} {j} {b}");
                                continue;
                            }
                            same_water(block, earlier);
                            assert_eq!(now.biome, Biome::WarmOcean);
                            let y = j as i32;
                            found.insert([a, y, b], block);
                            poses.insert(block.state_id());
                            if let Some([dx, dy, dz]) = block.support() {
                                let anchor = w.get(a + dx, y + dy, b + dz);
                                assert_eq!(anchor.launch_id(), 216, "{block:?} at {a} {y} {b}");
                                assert_eq!(anchor.variant(), block.variant());
                                if ChunkPos::at(a + dx, b + dz) != pos {
                                    crossings += 1;
                                }
                            } else {
                                assert!(
                                    OFFSETS.iter().any(|[dx, dy, dz]| w
                                        .get(a + dx, y + dy, b + dz)
                                        .water_material()
                                        .is_water()),
                                    "dry {seed} {a} {y} {b}"
                                );
                            }
                        }
                    }
                }
            }
            let expected = BTreeSet::from_iter(
                Block::ALL
                    .iter()
                    .filter(|b| {
                        b.coral().is_some()
                            && b.variant() < 5
                            && (b.launch_id() == 216 || b.is_waterlogged())
                    })
                    .map(|b| b.state_id()),
            );
            assert_eq!(poses, expected, "{seed} {current:?}");
            assert_eq!(poses.len(), 35);
            let mut reversed = World::with_generator(seed, current);
            for (&[x, y, z], &b) in found.iter().rev() {
                assert_eq!(reversed.get(x, y, z), b);
            }
            assert!(reversed.edited_positions().next().is_none());
        }
    }
    assert!(crossings > 0);
}

#[test]
fn reef_cold_land_waterlines_lush_caves_and_millwater_stay_intact() {
    for (prior, current) in PAIRS {
        for (x, z) in [
            (0, 0),
            (1, -1),
            (-5, -3),
            (4, -2),
            (-1, 0),
            (-2, 0),
            (-3, -3),
            (0, 8),
        ] {
            let p = ChunkPos { x, z };
            let a = prior.column(79, p);
            let b = current.column(79, p);
            for i in 0..WIDTH {
                for k in 0..WIDTH {
                    for j in 0..HEIGHT {
                        assert_eq!(a.get(i, j, k), b.get(i, j, k));
                    }
                }
            }
        }
        assert_eq!(prior.spawn(79), current.spawn(79));
        assert_eq!(current.nether(), prior.nether());
    }
}

#[test]
fn reef_columns_are_built_alone_and_saved_edits_outlive_cold_reload() {
    let p = ChunkPos::at(125, -97);
    for (prior, current) in PAIRS {
        for (g, expected) in [
            (prior, Block::Water),
            (current, Block::from_state_id(5798).unwrap()),
        ] {
            let mut w = World::with_generator(0, g);
            assert_eq!(w.loaded_count(), 0);
            assert_eq!(w.get(125, 58, -97), expected);
            assert_eq!(w.loaded_count(), 1);
            w.unload(p);
            assert_eq!(w.loaded_count(), 0);
            assert_eq!(w.get(125, 58, -97), expected);
            assert!(w.set(125, 58, -97, Block::Stone));
            w.unload(p);
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut restored = World::from_bytes(&bytes).unwrap();
            assert_eq!(restored.generator(), g);
            assert_eq!(restored.get(125, 58, -97), Block::Stone);
            let mut again = Vec::new();
            restored.snapshot().write_to(&mut again).unwrap();
            assert_eq!(bytes, again);
        }
    }
}
