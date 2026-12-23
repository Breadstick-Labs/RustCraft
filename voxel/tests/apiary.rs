//! Each recorded sample is a real tree on both settings. Compare whole
//! columns to catch changed cover, structures, ores and older terrain.
use rustcraft_voxel::{Block, ChunkPos, Generator, HEIGHT, WIDTH, World, climate::Biome};

const SEED: u64 = 3905553;
const CASES: [([i32; 2], [i32; 3], Biome); 6] = [
    ([-1804, 1408], [-1805, 94, 1408], Biome::CherryGrove),
    ([-1730, 703], [-1730, 78, 704], Biome::BirchGrove),
    ([-1670, 1704], [-1671, 72, 1704], Biome::Plains),
    ([-1592, 586], [-1592, 64, 587], Biome::Forest),
    ([-1584, -1594], [-1583, 73, -1594], Biome::BirchGrove),
    ([-1514, 1306], [-1515, 70, 1306], Biome::MangroveSwamp),
];

#[test]
fn apiary_versioned_signed_tree_samples_keep_original_cells_and_the_south_exit() {
    assert_eq!(Generator::CURRENT, Generator::CopperVeins);
    assert_eq!(Generator::WILDERNESS, Generator::CopperVeinsWilderness);
    for (v, before, after) in [
        (26, Generator::Reefs, Generator::Apiaries),
        (
            27,
            Generator::ReefsWilderness,
            Generator::ApiariesWilderness,
        ),
    ] {
        assert_eq!(Generator::from_version(v), Some(after));
        assert_eq!(after.nether(), before.nether());
        assert_eq!(after.spawn(SEED), before.spawn(SEED));
        assert_eq!(after.structures(), before.structures());
        for ([ax, az], p, biome) in CASES {
            let [x, y, z] = p;
            let mut w = World::with_generator(SEED, after);
            assert_eq!(w.surface(ax, az).biome, biome);
            let pos = ChunkPos::at(x, z);
            let previous = before.column(SEED, pos);
            assert_eq!(previous.bee_nests(pos).count(), 0);
            let current = w.column(pos);
            let sites: Vec<_> = current.bee_nests(pos).collect();
            assert!(sites.contains(&p), "{after:?} {p:?}");
            let mut changes = 0;
            for dy in 0..HEIGHT {
                for dz in 0..WIDTH {
                    for dx in 0..WIDTH {
                        let old = previous.get(dx, dy, dz);
                        let new = current.get(dx, dy, dz);
                        if old != new {
                            assert_eq!((old, new), (Block::Air, Block::BeeNestSouth));
                            changes += 1;
                        }
                    }
                }
            }
            assert_eq!(changes, sites.len());
            assert_eq!(w.get(x, y, z), Block::BeeNestSouth);
            assert!(w.get(x, y + 1, z).natural_leaves());
            assert_eq!(w.get(x, y, z + 1), Block::Air);
            assert!(matches!(
                w.get(ax, y, az),
                Block::Log | Block::BirchLog | Block::CherryLog | Block::MangroveLog
            ));
            assert_eq!(
                w.loaded_count(),
                if ChunkPos::at(ax, az) == pos { 1 } else { 2 }
            );
            w.unload(pos);
            assert_eq!(w.get(x, y, z), Block::BeeNestSouth);
            w.set(x, y, z, Block::Air);
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut restored = World::from_bytes(&bytes).unwrap();
            assert_eq!(restored.generator(), after);
            assert_eq!(restored.get(x, y, z), Block::Air);
        }
    }
}

#[test]
fn apiary_predecessors_preserve_world_settings_after_save_and_reload() {
    for version in 1..=25 {
        let g = Generator::from_version(version).unwrap();
        assert!(!g.has_apiaries());
        let mut w = World::with_generator(SEED, g);
        w.set(-15, 113, 16, Block::Beehive5);
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut restored = World::from_bytes(&bytes).unwrap();
        assert_eq!(restored.generator(), g);
        assert_eq!(restored.get(-15, 113, 16), Block::Beehive5);
        let pos = ChunkPos::at(-1730, 704);
        assert_eq!(restored.column(pos).bee_nests(pos).count(), 0);
    }
}
