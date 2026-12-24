use Generator::{Void, Watersheds, WatershedsWilderness};
use rustcraft_voxel::{
    Block, ChunkPos, Generator, WIDTH, World,
    climate::Habitat,
    player::Player,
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
    let legacy = rustcraft_voxel::strongholds(seed);
    assert_eq!(
        Generator::Trials.strongholds(seed).collect::<Vec<_>>(),
        legacy
    );
    assert_eq!(portals.len(), 128);
    assert_eq!(portals.iter().collect::<HashSet<_>>().len(), 128);
    let mut current = World::with_generator(seed, Watersheds);
    let mut old = World::with_generator(seed, Generator::Trials);
    for [x, z] in legacy {
        assert_eq!(old.get(x + 2, 25, z), Block::EndPortalFrame);
        assert_ne!(current.get(x + 2, 25, z), Block::EndPortalFrame);
    }
    let mut start = 0;
    for (ring, count) in [3, 6, 10, 15, 21, 28, 36, 9].into_iter().enumerate() {
        let segment = &portals[start..start + count];
        let radius = 2048.0 + 3072.0 * ring as f64;
        let mut turns = Vec::new();
        for &[x, z] in segment {
            let (a, b) = (f64::from(x), f64::from(z));
            assert!((a.hypot(b) - radius).abs() < 864.0);
            turns.push(b.atan2(a).to_degrees());
            assert_eq!([x.rem_euclid(16), z.rem_euclid(16)], [8, 8]);
        }
        turns.sort_by(f64::total_cmp);
        turns.push(turns[0] + 360.0);
        let mut gaps: Vec<_> = turns.windows(2).map(|pair| pair[1] - pair[0]).collect();
        if ring == 7 {
            gaps.sort_by(f64::total_cmp);
            assert!((gaps.pop().unwrap() - 72.0).abs() < 2.0);
        }
        let gap = if ring == 7 {
            36.0
        } else {
            360.0 / count as f64
        };
        assert!(
            gaps.into_iter()
                .all(|g| (g - gap).abs() < 24_000.0 / radius)
        );
        let [a, b] = segment[0];
        assert_eq!(current.get(a + 2, 25, b), Block::EndPortalFrame);
        start += count;
    }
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

#[test]
fn all_overworld_regions_reachable_without_loading_chunks() {
    let w = World::with_generator(3905553, Watersheds);
    let mut keys = HashSet::new();
    for z in (-4096..4096).step_by(32) {
        for x in (-4096..4096).step_by(32) {
            keys.insert(w.habitat(x, 319, z));
            keys.insert(w.habitat(x, -25, z));
        }
    }
    assert_eq!(keys.len(), 57);
    assert_eq!(w.loaded_count(), 0);
    for seed in [64, 3905553, u64::MAX, 8675309] {
        for g in [Watersheds, WatershedsWilderness] {
            let [x, y, z] = g.spawn(seed);
            let mut world = World::with_generator(seed, g);
            assert!(world.get(x, y - 1, z).is_solid());
            for h in y..=y + 2 {
                assert_eq!(world.get(x, h, z), Block::Air);
            }
        }
    }
}

#[test]
fn weathered_shoulders_and_resistant_ice_peaks_cross_signed_chunk_edges() {
    for g in [Watersheds, WatershedsWilderness] {
        let mut w = World::with_generator(3905553, g);
        // Exposed foothills lose relief while inland ridges keep their summit.
        for (x, y, z, habitat, top) in [
            (-1746, 128, -8206, Habitat::StonyPeaks, Block::Stone),
            (-1744, 127, -8206, Habitat::StonyPeaks, Block::Calcite),
            (-11214, 160, 11039, Habitat::FrozenPeaks, Block::PackedIce),
            (-11214, 160, 11040, Habitat::FrozenPeaks, Block::PackedIce),
        ] {
            assert_eq!(w.surface(x, z).height, y);
            assert_eq!(w.habitat(x, y, z), habitat);
            assert_eq!(w.get(x, y, z), top);
            assert_eq!(w.get(x, y + 1, z), Block::Air);
            assert_eq!(w.get(x, -64, z), Block::Bedrock);
        }
    }
}

#[test]
fn walk_from_daylight_into_a_chamber_across_a_chunk_edge() {
    for g in [Watersheds, WatershedsWilderness] {
        let seed = (-666_628_951_i64) as u64;
        let mut w = World::with_generator(seed, g);
        let x = 6320;
        let z = 16_720;
        assert!((57..320).all(|y| !w.get(x, y, z - 1).is_solid()));
        assert_eq!(w.get(x + 1, 59, z + 1), Block::Stone);
        assert_eq!(w.get(x, 86, z + 1), Block::Dirt);
        assert_eq!(w.get(x, 88, z + 1), Block::Grass);
        let mut player = Player::new(seed);
        player.feet = rustcraft_voxel::player::standing_on(&mut w, [x, 56, z - 1]).unwrap();
        player.yaw = std::f32::consts::PI;
        player.step(&mut w, glam::Vec2::ZERO, false, 0.05);
        for _ in 0..8 {
            player.step(&mut w, glam::Vec2::Y, false, 0.05);
            assert!(player.grounded());
        }
        assert_eq!(player.feet[2].floor() as i32, z + 1);
        assert_eq!(player.feet[1], 57.0);
    }
}

#[test]
fn underground_regions_line_real_caves() {
    let mut w = World::with_generator(3905553, Watersheds);
    for (x, y, z, key, floor) in [
        (-128, 30, 18, Habitat::IceCaves, Block::Calcite),
        (-129, 29, 18, Habitat::IceCaves, Block::PackedIce),
        (12, 17, -314, Habitat::SulfurCaves, Block::Sulfur),
        (54, -47, -20, Habitat::DeepDark, Block::Sculk),
        (-64, 33, -8, Habitat::DripstoneCaves, Block::DripstoneBlock),
    ] {
        assert_eq!(w.habitat(x, y, z), key);
        assert_eq!(w.get(x, y, z), Block::Air);
        assert_eq!(w.get(x, y - 1, z), floor);
    }
}

#[test]
fn rooms_use_versioned_attempts_and_respect_the_structure_switch() {
    let seed = 3905553;
    let mut old = World::with_generator(seed, Generator::Trials);
    let mut new = World::with_generator(seed, Watersheds);
    let mut bare = World::with_generator(seed, WatershedsWilderness);
    assert_eq!(old.get(0, 10, 95), Block::SpiderSpawner);
    assert_ne!(new.get(0, 10, 95), Block::SpiderSpawner);
    for (x, y, z) in [(-899, 92, 446), (-42, -39, 39)] {
        assert_eq!(new.get(x, y, z), Block::SpiderSpawner);
        assert_ne!(bare.get(x, y, z), Block::SpiderSpawner);
    }
    for w in [&mut old, &mut new] {
        assert_eq!(w.get(792, -20, -1368), Block::BreezeTrialReady);
    }
    assert_ne!(bare.get(792, -20, -1368), Block::BreezeTrialReady);
}

#[test]
fn surviving_cages_are_walkable_only_in_their_generation_family() {
    let seed = 3_905_553;
    let trials = Block::TrialBreezeSpawner.trial_pose(false, 1);
    for (point, kind, block, old, current) in [
        (
            [0, 10, 95],
            Kind::MonsterRoom,
            Block::SpiderSpawner,
            true,
            false,
        ),
        (
            [-899, 92, 446],
            Kind::MonsterRoom,
            Block::SpiderSpawner,
            false,
            true,
        ),
        (
            [-42, -39, 39],
            Kind::MonsterRoom,
            Block::SpiderSpawner,
            false,
            true,
        ),
        ([792, -20, -1368], Kind::TrialChambers, trials, true, true),
    ] {
        let [x, y, z] = point;
        for (g, present) in [
            (Generator::Trials, old),
            (Generator::CURRENT, current),
            (Generator::WILDERNESS, false),
            (Generator::Void, false),
        ] {
            let mut world = World::with_generator(seed, g);
            assert_eq!(world.get(x, y, z) == block, present, "{g:?} {point:?}");
            let starts = sites_in(g, seed, ChunkPos::at(x, z));
            assert_eq!(
                starts
                    .iter()
                    .any(|s| s.kind == kind && s.origin[0] == x && s.origin[2] == z),
                present
            );
            if !present {
                continue;
            }
            let mut player = Player::in_world(&world);
            player.relocate([x as f32 + 0.5, y as f32, z as f32 - 1.5]);
            player.yaw = std::f32::consts::PI;
            for _ in 0..5 {
                player.step(&mut world, glam::Vec2::Y, false, 0.05);
            }
            assert_eq!(player.feet[1], y as f32);
            assert!(player.feet[2] > z as f32 - 1.);
            assert!(
                world
                    .spawners_near(player.feet)
                    .any(|entry| entry == (point, block))
            );
            assert!(world.set(x, y, z, Block::Air));
            let mut data = Vec::new();
            world.snapshot().write_to(&mut data).unwrap();
            let mut restored = World::from_bytes(&data).unwrap();
            assert_eq!(restored.generator(), g);
            assert_eq!(restored.get(x, y, z), Block::Air);
            assert!(!restored.spawners_near(player.feet).any(|(p, _)| p == point));
        }
    }
}

#[test]
fn independent_workers_reverse_chunks_at_spawn_structure_and_signed_seams() {
    let route = [
        ChunkPos::at(0, 0),
        ChunkPos::at(-1, -1),
        ChunkPos::at(-75, -86),
        ChunkPos::at(-81, -86),
        ChunkPos::at(152, -1),
        ChunkPos::at(152, 0),
        ChunkPos::at(-899, 446),
        ChunkPos::at(1536, -1358),
        ChunkPos::at(-42, 39),
        ChunkPos::at(54, 47),
        ChunkPos::at(-128, -12),
        ChunkPos::at(-129, -12),
        ChunkPos::at(105, 127),
        ChunkPos::at(105, 128),
        ChunkPos::at(792, -1368),
        ChunkPos::at(800, -1368),
        ChunkPos::at(i32::MIN, i32::MAX),
        ChunkPos::at(i32::MAX, i32::MIN),
    ];
    for seed in [64, 3_905_553, u64::MAX] {
        for g in [Generator::CURRENT, Generator::WILDERNESS, Generator::Void] {
            assert!(!g.has_millwater());
            let worker = std::thread::spawn(move || {
                let mut world = World::with_generator(seed, g);
                for p in route.into_iter().rev() {
                    world.column(p);
                }
                world
            });
            let mut forward = World::with_generator(seed, g);
            for p in route {
                forward.column(p);
            }
            let reverse = worker.join().unwrap();
            let [x, y, z] = g.spawn(seed);
            assert_ne!(forward.get(x, y - 1, z), Block::Air);
            assert_eq!(forward.get(x, y, z), Block::Air);
            assert_eq!(forward.get(x, y + 1, z), Block::Air);
            assert_eq!(
                Player::in_world(&forward).feet,
                [x as f32 + 0.5, y as f32, z as f32 + 0.5]
            );
            for p in route {
                let a = forward.loaded(p).unwrap();
                let b = reverse.loaded(p).unwrap();
                for y in -64..320 {
                    for z in 0..WIDTH {
                        for x in 0..WIDTH {
                            let cell = a.get_signed(x, y, z);
                            assert_eq!(
                                cell,
                                b.get_signed(x, y, z),
                                "{seed} {g:?} {p:?} {x} {y} {z}"
                            );
                            if !g.structures() {
                                assert!(!cell.configured_spawner());
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_floor_and_deepslate_grade_through_the_signed_origin() {
    use Block::{Bedrock, Deepslate, Stone};
    for g in [Watersheds, WatershedsWilderness] {
        let mut bed = [0; 6];
        let mut hosts = [[0; 2]; 9];
        for seed in [64, 3905553] {
            for cx in [-1, 0] {
                for cz in [-1, 0] {
                    let c = g.column(seed, ChunkPos { x: cx, z: cz });
                    for x in 0..WIDTH {
                        for z in 0..WIDTH {
                            for (row, count) in bed.iter_mut().enumerate() {
                                *count +=
                                    usize::from(c.get_signed(x, -64 + row as i32, z) == Bedrock);
                            }
                            for (y, pair) in hosts.iter_mut().enumerate() {
                                match c.get(x, y, z) {
                                    Stone => pair[0] += 1,
                                    Deepslate => pair[1] += 1,
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
        }
        let n = 8 * WIDTH * WIDTH;
        assert_eq!((bed[0], bed[5]), (n, 0));
        for (row, count) in bed.iter().enumerate().take(5).skip(1) {
            assert!(count.abs_diff((5 - row) * n / 5) < n / 20, "{bed:?}");
        }
        assert_eq!((hosts[0][0], hosts[8][1]), (0, 0));
        for (y, [stone, slate]) in hosts.iter().copied().enumerate() {
            let rock: usize = stone + slate;
            assert!(rock > n / 3);
            assert!(slate.abs_diff((8 - y) * rock / 8) < rock / 14, "{hosts:?}");
        }
    }
}
