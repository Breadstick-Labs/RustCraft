//! Actual column witnesses, including pairs straddling the signed world axes.
use rustcraft_voxel::{Block::*, ChunkPos, Generator, World, climate::Habitat};
const PROFILES: [Generator; 2] = [Generator::Watersheds, Generator::WatershedsWilderness];

#[test]
fn marine_plants_share_the_reef_but_stop_at_the_ice() {
    for g in PROFILES {
        let mut ocean = World::with_generator(64, g);
        assert_eq!(ocean.habitat(894, 51, -3649), Habitat::WarmOcean);
        assert_eq!(ocean.get(894, 51, -3649), WetHornCoral);
        assert_eq!(ocean.get(-3568, 57, 3912), KelpPlant);
        assert_eq!(ocean.get(-3568, 61, 3912), Kelp4);
        assert_eq!(ocean.get(938, 60, 6324), BlueIce);
        assert_eq!(ocean.get(784, 62, -1361), Ice);
        let mut cold = World::with_generator(3905553, g);
        assert_eq!(cold.get(-1697, 50, 397), TallSeagrass);
        assert_eq!(cold.get(-1697, 51, 397), TallSeagrassUpper);
        assert_eq!(cold.habitat(-11136, 62, -12048), Habitat::DeepFrozenOcean);
        let bed = cold.surface(-11136, -12048).height;
        for y in bed + 1..=62 {
            assert_eq!(cold.get(-11136, y, -12048), Water);
        }
        let mut warm = World::with_generator(172932, g);
        assert_eq!(warm.get(-2903, 58, 593), WetSeaPickle);
    }
}

#[test]
fn deep_galleries_provide_free_water_and_supported_growth() {
    for g in PROFILES {
        let mut cave = World::with_generator(3905553, g);
        assert_eq!(cave.habitat(-11412, -34, -8647), Habitat::LushCaves);
        assert_eq!(cave.get(-11412, -35, -8647), Clay);
        for y in -34..=-32 {
            assert_eq!(cave.get(-11412, y, -8647), Water);
        }
        for (x, y, z, plant) in [
            (-11072, -3, 1336, FruitCaveVines8),
            (-44, -44, -458, SporeBlossom),
        ] {
            assert_eq!(cave.get(x, y + 1, z), MossBlock);
            assert_eq!(cave.get(x, y, z), plant);
            assert_eq!(cave.get(x, y - 1, z), Air);
            assert_eq!(cave.get(x, y - 2, z), Air);
        }
    }
}

#[test]
fn colonies_and_patch_plants_keep_their_supports() {
    for g in PROFILES {
        let mut w = World::with_generator(172932, g);
        assert_eq!(w.habitat(6216, 111, -5095), Habitat::Meadow);
        assert_eq!(w.get(6216, 111, -5095), BeeNestSouth);
        assert_eq!(w.get(6216, 111, -5094), Air);
        assert_eq!(w.get(-1274, 92, 4273), CactusFlower);
        assert_eq!(w.get(-1274, 91, 4273), Cactus);
        assert_eq!(w.get(-2203, 71, 1586), SweetBerryBush3);
        assert_eq!(w.get(2016, 64, 1550), FireflyBush);
        for (x, y, z, plant) in [
            (512, 80, -2177, LargeFern),
            (1904, 94, 1849, DoubleTallGrass),
        ] {
            assert_eq!(w.get(x, y, z), plant);
            let ([_, top, _], partner) = plant.meadow_partner([x, y, z]).unwrap();
            assert_eq!(w.get(x, top, z), partner);
            assert!(w.get(x, y - 1, z).is_solid());
        }
    }
}

#[test]
fn four_log_spruce_crosses_a_negative_seam_without_replanting_after_edits() {
    let (x, y, z) = (-9825, 78, -5310);
    for g in PROFILES {
        let mut world = World::with_generator(64, g);
        let positions = [ChunkPos::at(x, z), ChunkPos::at(x + 1, z)];
        assert_ne!(positions[0], positions[1]);
        let jobs = positions.map(|p| std::thread::spawn(move || g.column(64, p)));
        for (dx, job) in jobs.into_iter().enumerate().rev() {
            let col = job.join().unwrap();
            let wx = x + dx as i32;
            for wz in z..=z + 1 {
                for level in y - 6..=y {
                    let generated = col.get_signed(
                        wx.rem_euclid(16) as usize,
                        level,
                        wz.rem_euclid(16) as usize,
                    );
                    assert_eq!(generated, SpruceLog);
                    assert_eq!(world.get(wx, level, wz), generated);
                }
            }
            assert!(world.set(wx, y, z + dx as i32, Air));
            world.unload(positions[dx]);
        }
        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        let mut restored = World::from_bytes(&bytes).unwrap();
        for dx in 0..=1 {
            assert_eq!(restored.get(x + dx, y, z + dx), Air);
            assert_eq!(restored.get(x + dx, y, z + 1 - dx), SpruceLog);
        }
    }
}

#[test]
fn signed_extremes_match_direct_columns_even_when_loaded_in_reverse() {
    let seed = (-666628951i64) as u64;
    for g in PROFILES {
        let mut world = World::with_generator(seed, g);
        for (x, z) in [
            (i32::MAX, i32::MAX),
            (i32::MIN, i32::MAX),
            (i32::MAX, i32::MIN),
            (i32::MIN, i32::MIN),
        ] {
            let first = ChunkPos::at(x, z);
            let near = ChunkPos::at(x - x.signum() * 16, z);
            let column = g.column(seed, first);
            assert_eq!((column.min_y(), column.max_y()), (-64, 320));
            world.get(x - x.signum() * 16, 64, z);
            for y in (-64..=319).rev() {
                assert_eq!(
                    world.get(x, y, z),
                    column.get_signed(x.rem_euclid(16) as usize, y, z.rem_euclid(16) as usize)
                );
                assert_eq!(g.habitat(seed, x, y, z), world.habitat(x, y, z));
            }
            world.unload(near);
            world.unload(first);
        }
    }
}

#[test]
fn dappled_wood_and_cave_growth_share_supported_anchors() {
    use Habitat::*;
    for g in PROFILES {
        let mut w = World::with_generator(3905553, g);
        for (x, y, z, key, plant, support) in [
            (-11832, 77, -2970, DappledForest, PoplarLogZ, Grass),
            (-79, -32, -457, IceCaves, IceCrystal, PackedIce),
            (-97, -7, -528, DeepDark, SculkSensor, Sculk),
            (-12071, -13, -9020, SulfurCaves, SulfurSpikeFrustum, Sulfur),
            (-11216, 122, 5024, Grove, PowderSnow, Dirt),
        ] {
            assert_eq!(w.habitat(x, y, z), key);
            assert_eq!(w.get(x, y, z), plant);
            assert_eq!(w.get(x, y - 1, z), support);
        }
        assert_eq!(w.get(-12071, -12, -9020), SulfurSpike);
        assert_eq!(w.get(-12071, -11, -9020), Air);
        let shelf = w.get(-11825, 79, -2975);
        assert_eq!(shelf, ShelfMushroomSouth);
        let [dx, dy, dz] = shelf.support().unwrap();
        assert_eq!(w.get(-11825 + dx, 79 + dy, -2975 + dz), PoplarLog);
        for (y, expected) in [
            (-27, PackedIce),
            (-28, HangingIcicleBase),
            (-29, HangingIcicleFrustum),
            (-30, HangingIcicle),
            (-31, Air),
            (-32, Air),
        ] {
            assert_eq!(w.get(-124, y, -495), expected);
        }
    }
}

#[test]
fn all_four_cave_approaches_stay_clear_across_seams() {
    for (seed, [x, y, z], [dx, dz], [sx, sz], cage) in [
        (64, [1364, 31, -1352], [-4, -3], [-1, 0], ZombieSpawner),
        (3905553, [1469, -17, -1357], [0, -3], [0, -1], ZombieSpawner),
        (u64::MAX, [-709, 28, 572], [-1, 3], [0, 1], SpiderSpawner),
        (8675309, [-804, -21, 381], [3, -2], [1, 0], SkeletonSpawner),
    ] {
        let (u, v) = (x + dx, z + dz);
        assert_ne!(ChunkPos::at(u, v), ChunkPos::at(u + sx, v + sz));
        for first in [(x, z), (u + sx, v + sz)] {
            let mut w = World::with_generator(seed, Generator::Watersheds);
            w.get(first.0, y, first.1);
            assert_eq!(w.get(x, y, z), cage);
            for step in -1..=1 {
                for h in y..=y + 1 {
                    assert_eq!(w.get(u + step * sx, h, v + step * sz), Air, "{x},{y},{z}");
                }
            }
        }
    }
}

#[test]
fn a_chest_cannot_block_the_only_corner_entrance() {
    for (seed, [x, y, z], side) in [
        (64, [-729, -6, 380], -4),
        ((-666628951_i64) as u64, [64, -53, 217], 3),
    ] {
        let mut w = World::with_generator(seed, Generator::Watersheds);
        assert!(w.get(x, y, z).configured_spawner());
        for offset in -1..=1 {
            for h in y..=y + 1 {
                assert_eq!(w.get(x - 3, h, z + side + offset), Air);
            }
        }
    }
}

#[test]
fn a_turn_into_a_corner_stays_open_between_two_chests() {
    let mut w = World::with_generator((-666628951_i64) as u64, Generator::Watersheds);
    assert_eq!(w.get(151, -49, 64), ZombieSpawner);
    let clear = |w: &mut World, x, z| (-49..=-48).all(|y| w.get(x, y, z) == Air);
    for (x, z) in [(146, 60), (147, 60), (148, 60), (148, 61), (149, 62)] {
        assert!(clear(&mut w, x, z));
    }
    assert!(clear(&mut w, 149, 61) || clear(&mut w, 148, 62));
}

#[test]
fn an_empty_treasure_roll_still_has_a_supported_room_and_a_cage() {
    let mut w = World::with_generator(64, Generator::Watersheds);
    let mut bare = World::with_generator(64, Generator::WatershedsWilderness);
    let (a, y, b) = (1390, -21, -1356);
    assert_eq!(w.get(a, y, b), ZombieSpawner);
    let mut moss = 0;
    for x in a - 3..=a + 3 {
        for z in b - 3..=b + 3 {
            let floor = w.get(x, y - 1, z);
            assert!(matches!(floor, Cobblestone | MossyCobblestone));
            moss += usize::from(floor == MossyCobblestone);
            assert_eq!(w.chest_source([x, y, z]), None);
            assert!(!w.get(x, y, z).is_chest());
            assert!(w.get(x, y + 4, z).is_solid());
            assert_eq!(w.get(x, y + 4, z), bare.get(x, y + 4, z));
        }
    }
    assert!((1..49).contains(&moss));
}

#[test]
fn fissures_cross_water_and_land_seams_without_floating_soil() {
    for (x, z, h, state) in [(-912, 337, 71, Air), (720, 0, 33, Water)] {
        assert_ne!(ChunkPos::at(x - 1, z), ChunkPos::at(x, z));
        for first in [x - 1, x] {
            let mut world = World::with_generator(64, Generator::WatershedsWilderness);
            world.get(first, h, z);
            for a in [x - 1, x] {
                assert_eq!(world.surface(a, z).height, h);
                for y in h - 4..=h + 1 {
                    let b = world.get(a, y, z);
                    assert!(
                        b == state || (state == Water && b.is_water()),
                        "{a},{y},{z} {b:?}"
                    );
                }
            }
        }
    }
}
