use super::*;
use crate::{ChunkPos, World};
use std::collections::BTreeSet;

fn start(seed: u64, [x, y, z]: [i32; 3]) -> Lake {
    starts(
        seed,
        i64::from(x.div_euclid(16)),
        i64::from(z.div_euclid(16)),
    )
    .find(|l| (l.x, l.y, l.z) == (x.into(), y, z.into()))
    .unwrap()
}

#[test]
fn a_cut_keeps_connected_strata_and_a_complete_outer_seal() {
    for seed in 0..256 {
        let lake = Lake {
            x: 0,
            z: 0,
            y: 0,
            shape: hash(seed, 1, 2, 3),
        };
        let cuts = lake.cuts();
        for level in -3..3 {
            let mut layer: BTreeSet<_> = cuts
                .iter()
                .filter(|cut| (-cut.pocket.depth..cut.pocket.head).contains(&level))
                .map(|c| (c.x, c.z))
                .collect();
            if let Some(&root) = layer.first() {
                let mut visit = vec![root];
                while let Some((x, z)) = visit.pop() {
                    if layer.remove(&(x, z)) {
                        visit.extend([(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)]);
                    }
                }
            }
            assert!(layer.is_empty(), "shape {seed} level {level}");
        }
        for c in &cuts {
            if c.pocket.depth > 0 {
                assert!(c.floor > c.pocket.depth);
                for (u, v) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let neighbor = cuts
                        .iter()
                        .find(|n| n.x == c.x + u && n.z == c.z + v)
                        .unwrap();
                    assert!(neighbor.floor >= c.pocket.depth);
                }
            }
        }
    }
}

#[test]
fn signed_lakes_hold_across_four_chunks_and_saved_edits() {
    for generator in [Generator::Watersheds, Generator::WatershedsWilderness] {
        for (seed, pos @ [x, y, z], count) in [
            (64, [767, 67, 637], 156),
            (64, [10, 1, 143], 144),
            (3_905_553, [-836, 90, 433], 143),
        ] {
            let lake = start(seed, pos);
            let cuts = lake.cuts();
            assert!(lake.fits(generator, seed, &cuts));
            let mut world = World::with_generator(seed, generator);
            let mut chunks = BTreeSet::new();
            let mut occupied = Vec::new();
            for c in &cuts {
                let (a, b) = (c.x as i32, c.z as i32);
                if c.pocket.depth > 0 {
                    chunks.insert(ChunkPos::at(a, b));
                    for h in y - c.pocket.depth..y {
                        assert_eq!(world.get(a, h, b), Lava);
                        occupied.push((a, h, b));
                        for (i, j, k) in [(0, -1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)]
                        {
                            let face = world.get(a + i, h + j, b + k);
                            assert!(face == Lava || face.is_solid(), "unsealed at {a} {h} {b}");
                        }
                    }
                }
                for h in y..y + c.pocket.head {
                    assert_eq!(world.get(a, h, b), Air);
                }
            }
            assert_eq!(occupied.len(), count);
            assert_eq!(chunks.len(), 4);
            for chunk in chunks {
                world.unload(chunk);
            }
            for (a, h, b) in occupied.into_iter().rev() {
                assert_eq!(world.get(a, h, b), Lava);
            }
            world.set(x, y - 1, z, Obsidian);
            let mut bytes = Vec::new();
            world.snapshot().write_to(&mut bytes).unwrap();
            let mut restored = World::from_bytes(&bytes).unwrap();
            assert_eq!(restored.get(x, y - 1, z), Obsidian);
            assert_eq!(restored.get(x, y, z), Air);
        }
    }
}

#[test]
fn landmarks_and_the_spawn_clearing_take_priority() {
    let seed = 3_905_553;
    let lake = start(seed, [137, 29, 76]);
    let cuts = lake.cuts();
    assert!(lake.fits(Generator::WatershedsWilderness, seed, &cuts));
    assert!(!lake.fits(Generator::Watersheds, seed, &cuts));
    assert!(reserved(
        Generator::WatershedsWilderness,
        seed,
        [137, 76],
        28..=29
    ));
    assert!(!reserved(
        Generator::WatershedsWilderness,
        seed,
        [137, 76],
        34..=36
    ));
    assert!(!reserved(Generator::Watersheds, seed, [137, 76], 28..=29));
    let center = Lake { x: 0, z: 0, ..lake };
    for g in [Generator::Watersheds, Generator::WatershedsWilderness] {
        assert!(!center.fits(g, seed, &center.cuts()));
    }
}
