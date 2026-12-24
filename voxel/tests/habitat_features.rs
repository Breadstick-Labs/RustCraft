//! Actual column witnesses, including pairs straddling the signed world axes.
use rustcraft_voxel::{Block::*, ChunkPos, Generator, World, climate::Habitat};
const PROFILES: [Generator; 2] = [Generator::Watersheds, Generator::WatershedsWilderness];

#[test]
fn marine_plants_share_the_reef_but_stop_at_the_ice() {
    for g in PROFILES {
        let mut ocean = World::with_generator(64, g);
        assert_eq!(ocean.habitat(894, 51, -3649), Habitat::WarmOcean);
        assert_eq!(ocean.get(894, 51, -3649), WetHornCoral);
        assert_eq!(ocean.get(-3523, 47, 4002), KelpPlant);
        assert_eq!(ocean.get(-3523, 51, 4002), Kelp4);
        assert_eq!(ocean.get(938, 60, 6324), BlueIce);
        assert_eq!(ocean.get(784, 62, -1361), Ice);
        let mut cold = World::with_generator(3905553, g);
        assert_eq!(cold.get(-1700, 47, 384), TallSeagrass);
        assert_eq!(cold.get(-1700, 48, 384), TallSeagrassUpper);
        assert_eq!(cold.habitat(-11136, 62, -12048), Habitat::DeepFrozenOcean);
        let bed = cold.surface(-11136, -12048).height;
        for y in bed + 1..=62 {
            assert_eq!(cold.get(-11136, y, -12048), Water);
        }
        let mut warm = World::with_generator(172932, g);
        assert_eq!(warm.get(-2886, 48, 603), WetSeaPickle);
    }
}

#[test]
fn deep_galleries_provide_free_water_and_supported_growth() {
    for g in PROFILES {
        let mut cave = World::with_generator(3905553, g);
        assert_eq!(cave.habitat(469, -33, -913), Habitat::LushCaves);
        assert_eq!(cave.get(469, -34, -913), Clay);
        for y in -33..=-31 {
            assert_eq!(cave.get(469, y, -913), Water);
        }
        for (x, y, z, plant) in [
            (-7, -23, -385, FruitCaveVines8),
            (-15, -19, -363, SporeBlossom),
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
        assert_eq!(w.habitat(6216, 96, -5095), Habitat::Meadow);
        assert_eq!(w.get(6216, 96, -5095), BeeNestSouth);
        assert_eq!(w.get(6216, 96, -5094), Air);
        assert_eq!(w.get(-1285, 85, 4300), CactusFlower);
        assert_eq!(w.get(-1285, 84, 4300), Cactus);
        assert_eq!(w.get(-2203, 76, 1586), SweetBerryBush3);
        assert_eq!(w.get(2023, 63, 1537), FireflyBush);
        for (x, y, z, plant) in [
            (517, 67, -2191, LargeFern),
            (1892, 90, 1833, DoubleTallGrass),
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
            (-11806, 89, -2971, DappledForest, PoplarLogZ, Grass),
            (159, 19, -27, IceCaves, Air, Calcite),
            (-228, 36, -142, IceCaves, IceCrystal, PackedIce),
            (158, 18, -28, IceCaves, SnowLayer, PackedIce),
            (59, -46, -20, DeepDark, SculkSensor, Sculk),
            (-244, 12, 531, SulfurCaves, SulfurSpikeFrustum, Sulfur),
            (-11232, 100, 5014, Grove, PowderSnow, Dirt),
        ] {
            assert_eq!(w.habitat(x, y, z), key);
            assert_eq!(w.get(x, y, z), plant);
            assert_eq!(w.get(x, y - 1, z), support);
        }
        assert_eq!(w.get(-244, 13, 531), SulfurSpike);
        assert_eq!(w.get(-244, 14, 531), Air);
        let shelf = w.get(-11825, 82, -2975);
        assert_eq!(shelf, ShelfMushroomSouth);
        let [dx, dy, dz] = shelf.support().unwrap();
        assert_eq!(w.get(-11825 + dx, 82 + dy, -2975 + dz), PoplarLog);
        assert_eq!(w.get(2214, 36, -1), HangingIcicle);
        assert_eq!(w.get(2214, 35, -1), Air);
        for (y, expected) in [
            (37, PackedIce),
            (36, HangingIcicleBase),
            (35, HangingIcicleFrustum),
            (34, HangingIcicle),
            (33, Air),
            (32, Air),
        ] {
            assert_eq!(w.get(2214, y, 0), expected);
        }
    }
}

#[test]
fn cave_vents_give_off_gas_without_erupting_and_remember_drainage() {
    for (seed, [x, y, z], depth) in [
        (64, [-478, -4, 500], 1),
        (64, [-516, -19, 488], 3),
        (3905553, [246, -14, -515], 1),
    ] {
        let p = [x, y, z];
        let top = y + depth;
        let feet = [x as f32 + 0.5, top as f32, z as f32 + 0.5];
        for g in PROFILES {
            let mut w = World::with_generator(seed, g);
            assert_eq!(w.habitat(x, y, z), Habitat::SulfurCaves);
            assert_eq!(w.get(x, y, z), WetPotentSulfur);
            for h in y + 1..=top {
                assert_eq!(w.get(x, h, z), Water);
            }
            assert_eq!(w.get(x, top + 1, z), Air);
            assert_eq!(w.get(x, top + 2, z), Air);
            assert_eq!(w.sulfur_spring(p), Some((top, 0)));
            assert!(w.sulfur_gas(feet, 0.3, 1.8));
            assert!(w.set(x, y + 1, z, Air));
            assert_eq!(w.sulfur_spring(p), None);
            w.unload(ChunkPos::at(x, z));
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut restored = World::from_bytes(&bytes).unwrap();
            assert_eq!(restored.get(x, y + 1, z), Air);
            assert!(!restored.sulfur_gas(feet, 0.3, 1.8));
            assert!(restored.set(x, y + 1, z, Water));
            assert_eq!(restored.sulfur_spring(p), Some((top, 0)));
        }
    }
}

#[test]
fn brittle_shelves_cover_connected_pools_and_remember_the_opening() {
    for (seed, [x, y, z]) in [(64, [221, -13, -396]), (3905553, [-309, -14, -312])] {
        for g in PROFILES {
            let mut w = World::with_generator(seed, g);
            let pos = ChunkPos::at(x, z);
            assert_eq!(w.habitat(x, y, z), Habitat::IceCaves);
            assert_eq!(w.get(x, y, z), BrittleIce);
            for h in [1, 2, -1, -2, -3] {
                assert_eq!(w.get(x, y + h, z), Air);
            }
            for h in [y - 4, y - 5] {
                assert_eq!(w.get(x, h, z), Water);
                for (i, k) in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
                    let wall = w.get(i, h, k);
                    assert!(wall == Water || wall.is_solid());
                }
            }
            assert!(w.get(x, y - 6, z).is_solid());
            assert!(w.set(x, y, z, Air));
            w.unload(pos);
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut restored = World::from_bytes(&bytes).unwrap();
            assert_eq!(restored.get(x, y, z), Air);
            assert_eq!(restored.get(x, y - 4, z), Water);
        }
    }
}

#[test]
fn all_four_cave_approaches_stay_clear_across_seams() {
    for (seed, [x, y, z], [dx, dz], [sx, sz], cage) in [
        (64, [1364, 31, -1352], [-4, -3], [-1, 0], ZombieSpawner),
        (3905553, [-730, 62, 339], [3, -3], [0, -1], ZombieSpawner),
        (u64::MAX, [-25, 23, 779], [2, 4], [0, 1], ZombieSpawner),
        (3905553, [109, -10, 748], [2, 3], [0, 1], SpiderSpawner),
        (8675309, [668, -23, 699], [3, -1], [1, 0], SkeletonSpawner),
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
    let (a, y, b) = (-370, -15, 1015);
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
    for (x, z, h, state) in [(-976, 245, 66, Air), (720, 0, 31, Water)] {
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

#[test]
fn tidal_deposits_and_river_banks_cross_signed_chunk_boundaries() {
    use Habitat::*;
    // The waterline travels through biome belts. A beach and a river
    // each contain exposed banks as well as submerged sediments.
    for (x, z, y, key, bed, cap) in [
        (-3472, -4096, 63, Beach, Sand, Air),
        (-3456, -4096, 54, Beach, Sand, Water),
        (-1088, -4048, 44, StonyShore, Stone, Water),
        (-1696, -4096, 65, River, Grass, Air),
        (-320, -4096, 54, River, Gravel, Water),
        (416, -4096, 45, FrozenRiver, Dirt, Ice),
        (2304, -4096, 60, Swamp, Dirt, Water),
        (-1392, -4064, 57, Forest, Dirt, Water),
    ] {
        assert_ne!(ChunkPos::at(x - 1, z), ChunkPos::at(x, z));
        for g in PROFILES {
            let mut w = World::with_generator(3905553, g);
            for a in [x, x - 1] {
                assert_eq!(w.habitat(a, y, z), key);
                assert_eq!(w.surface(a, z).height, y);
                assert_eq!(w.get(a, y, z), bed);
                for level in y + 1..62 {
                    assert!(w.get(a, level, z).is_water());
                }
                assert_eq!(w.get(a, 62.max(y + 1), z), cap);
            }
        }
    }
}

#[test]
fn submerged_spikes_keep_their_roots_and_profiles_at_chunk_boundaries() {
    let upright: &[u8] = &[4, 3, 2, 0];
    let hanging: &[u8] = &[4, 2, 0];
    for g in PROFILES {
        for (seed, [x, y, z], step, thickness) in [
            (64, [1344, -3, -7824], 1, upright),
            (u64::MAX, [1295, 29, -7881], -1, hanging),
        ] {
            let near = ChunkPos::at(x, z);
            let far = ChunkPos::at(x - step, z);
            assert_ne!(near, far);
            for first in [near, far] {
                let mut w = World::with_generator(seed, g);
                w.get(first.x * 16, y, first.z * 16);
                assert_eq!(w.get(x, y - step, z), Sulfur);
                for (j, &profile) in thickness.iter().enumerate() {
                    let h = y + step * j as i32;
                    let spike = w.get(x, h, z);
                    assert_eq!(spike.sulfur_spike(), Some((step < 0, profile)));
                    assert!(spike.is_waterlogged());
                    assert_eq!(w.get(x - step, h, z), Water);
                    if step == 1 {
                        // Upright spike at the corner of four columns.
                        assert_eq!(w.get(x, h, z - 1), Water);
                    }
                }
                assert_eq!(w.get(x, y + step * thickness.len() as i32, z), Water);
                assert!(w.set(x - step, y, z, Cobblestone));
                w.unload(near);
                w.unload(far);
                assert_eq!(w.get(x - step, y, z), Cobblestone);
                assert_eq!(w.get(x, y, z).sulfur_spike(), Some((step < 0, 4)));
            }
        }
    }
}

#[test]
fn a_supported_vent_keeps_a_solid_rim_next_to_an_unloaded_column() {
    let p @ [x, y, z] = [-8018, -6, -7829];
    let near = ChunkPos::at(x, z);
    let far = ChunkPos::at(x + 2, z);
    assert_ne!(near, far);
    for g in PROFILES {
        for first in [near, far] {
            let mut w = World::with_generator(3905553, g);
            w.get(first.x * 16, y, first.z * 16);
            assert_eq!(w.get(x, y - 1, z), Sulfur);
            assert_eq!(w.get(x, y, z), WetPotentSulfur);
            assert_eq!(w.sulfur_spring(p), Some((y + 2, 0)));
            for h in [y + 1, y + 2] {
                assert_eq!(w.get(x, h, z), Water);
                assert_eq!(w.get(x + 1, h, z), Sulfur);
                assert!(w.get(x + 2, h, z).is_solid());
            }
            assert!(w.set(x + 2, y + 2, z, Air));
            w.unload(far);
            w.unload(near);
            assert_eq!(w.get(x + 2, y + 2, z), Air);
            assert_eq!(w.get(x + 1, y + 2, z), Sulfur);
            assert_eq!(w.sulfur_spring(p), Some((y + 2, 0)));
        }
    }
}
