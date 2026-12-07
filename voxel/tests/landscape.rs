use rustcraft_voxel::{Block, ChunkPos, HEIGHT, WIDTH, launch_column, strongholds};
use std::collections::HashMap;

#[test]
fn stronghold_frames_span_neighbor_chunks_and_surround_open_portal() {
    for seed in [1, 45, 90061, u64::MAX] {
        let mut generated = HashMap::new();
        for [x, z] in strongholds(seed) {
            let mut at = |wx: i32, y: usize, wz: i32| {
                let pos = ChunkPos::at(wx, wz);
                generated
                    .entry(pos)
                    .or_insert_with(|| launch_column(seed, pos))
                    .get(wx.rem_euclid(16) as usize, y, wz.rem_euclid(16) as usize)
            };
            for side in [-2, 2] {
                for n in -1..=1 {
                    assert_eq!(at(x + n, 25, z + side), Block::EndPortalFrame);
                    assert_eq!(at(x + side, 25, z + n), Block::EndPortalFrame);
                }
            }
            assert_eq!(at(x, 24, z), Block::Lava);
            assert_eq!(at(x, 25, z), Block::Air);
        }
    }
}

#[test]
fn highland_spawn_clearings_stay_below_the_world_ceiling() {
    for seed in 0..4096 {
        for (x, z) in [(0, 0), (-4, 1), (4, -4)] {
            let top = rustcraft_voxel::climate::surface(seed, x, z).height;
            assert!(top <= 118, "seed {seed} at {x},{z} gives {top}");
        }
    }
    let seed = rustcraft_voxel::seed_from_text("RustCraft Highlands");
    for x in -1..=0 {
        for z in -1..=0 {
            launch_column(seed, ChunkPos { x, z });
        }
    }
}

#[test]
fn bedrock_and_ore_distributions_survive_signed_coordinates() {
    let mut found = std::collections::HashSet::new();
    for (x, z) in [(0, 0), (-4, 12), (5, -8), (2, 2), (-1, -1)] {
        let c = launch_column(17643, ChunkPos { x, z });
        for x in 0..WIDTH {
            for z in 0..WIDTH {
                assert_eq!(c.get(x, 0, z), Block::Bedrock);
                for y in 1..HEIGHT {
                    let b = c.get(x, y, z);
                    match b {
                        Block::LapisOre | Block::GoldOre => assert!(y < 32),
                        Block::DiamondOre => assert!(y < 16),
                        Block::IronOre => assert!(y < 64),
                        Block::RedstoneOre => assert!(y < 17),
                        _ => {}
                    }
                    found.insert(b);
                }
            }
        }
    }
    for ore in [
        Block::CoalOre,
        Block::IronOre,
        Block::DiamondOre,
        Block::LapisOre,
        Block::GoldOre,
        Block::RedstoneOre,
    ] {
        assert!(found.contains(&ore));
    }
}
