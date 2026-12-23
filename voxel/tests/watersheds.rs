use Generator::{Void, Watersheds, WatershedsWilderness};
use rustcraft_voxel::{
    Block, ChunkPos, Generator, World,
    climate::Habitat,
    structures::{Kind, sites_in},
};
use std::collections::HashSet;

#[test]
fn generation_profiles_round_trip_without_retargeting_old_saves() {
    for (id, g) in [
        (46, Generator::Trials),
        (47, Watersheds),
        (48, WatershedsWilderness),
        (49, Void),
    ] {
        assert_eq!(Generator::from_version(id), Some(g));
        let mut w = World::with_generator(64, g);
        let [x, y, z] = g.spawn(w.seed());
        assert_eq!((w.min_y(), w.max_y()), (-64, 320));
        assert_eq!((g.nether().max_y(), g.end().max_y()), (256, 256));
        assert!(w.get(x, y - 1, z).is_solid());
        for h in y..=y + 2 {
            assert_eq!(w.get(x, h, z), Block::Air);
        }
        assert!(!w.set(16, -65, -16, Block::Clay));
        assert!(!w.set(16, 320, -16, Block::Clay));
        for y in [-64, -1, 0, 319] {
            assert!(w.set(16, y, -16, Block::Cobblestone));
        }
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut loaded = World::from_bytes(&bytes).unwrap();
        assert_eq!(loaded.generator(), g);
        for y in [-64, -1, 0, 319] {
            assert_eq!(loaded.get(16, y, -16), Block::Cobblestone);
        }
    }
}

#[test]
fn special_flat_world_has_exactly_one_pad() {
    let mut w = World::with_generator(3905553, Void);
    let [a, y, b] = Void.spawn(w.seed());
    let mut count = 0;
    for x in -17..=32 {
        for z in -17..=32 {
            assert_eq!(w.habitat(x, y, z), Habitat::TheVoid);
            assert_eq!(w.get(x, -64, z), Block::Air);
            let p = w.get(x, y - 1, z);
            assert_eq!(p == Block::Cobblestone, (x, z) == (a, b));
            if p != Block::Air {
                count += 1;
            }
            assert_eq!(w.get(x, 63, z), Block::Air);
        }
    }
    assert_eq!(count, 33 * 33);
    assert_eq!(Void.strongholds(w.seed()).count(), 0);
    assert!(sites_in(Void, w.seed(), ChunkPos::at(a, b)).is_empty());
}

#[test]
fn signed_boundaries_and_parallel_column_order() {
    let seed = u64::MAX;
    let coordinates = [
        (i32::MIN, i32::MAX),
        (-17, 16),
        (-16, 16),
        (-1, -1),
        (0, 0),
        (15, -17),
        (16, -17),
        (i32::MAX, i32::MIN),
    ];
    let mut world = World::with_generator(seed, Watersheds);
    for (x, z) in coordinates {
        for y in [i32::MIN, -64, -16, 0, 63, 319, i32::MAX] {
            assert_eq!(
                world.habitat(x, y, z),
                WatershedsWilderness.habitat(seed, x, y, z)
            );
        }
    }
    assert_eq!(world.loaded_count(), 0);
    let positions = coordinates.map(|(x, z)| ChunkPos::at(x, z));
    let jobs = positions.map(|p| std::thread::spawn(move || Watersheds.column(seed, p)));
    for (p, job) in positions.into_iter().zip(jobs).rev() {
        let col = world.column(p);
        let expected = job.join().unwrap();
        for x in 0..16 {
            for z in 0..16 {
                for y in -64..320 {
                    assert_eq!(col.get_signed(x, y, z), expected.get_signed(x, y, z));
                }
            }
        }
    }
}

#[test]
fn portal_locator_and_generation_share_all_rings() {
    let seed = 3905553;
    assert_eq!(WatershedsWilderness.strongholds(seed).count(), 0);
    let portals = Watersheds.strongholds(seed).collect::<Vec<_>>();
    assert_eq!(portals[..3], rustcraft_voxel::strongholds(seed));
    assert_eq!(portals.iter().collect::<HashSet<_>>().len(), 128);
    for [x, z] in portals {
        let pos = ChunkPos::at(x, z);
        assert!(
            sites_in(Watersheds, seed, pos)
                .iter()
                .any(|s| s.kind == Kind::Stronghold && s.origin == [x, 24, z])
        );
        assert!(sites_in(WatershedsWilderness, seed, pos).is_empty());
    }
}
