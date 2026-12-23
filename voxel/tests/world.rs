use rustcraft_voxel::{Block, ChunkPos, Column, HEIGHT, WIDTH, World, seed_from_text, spawn};
use std::{fs, io::ErrorKind};
use tempfile::tempdir;

fn hash(column: &Column) -> u64 {
    let mut h = 1u64;
    for y in 0..HEIGHT {
        for z in 0..WIDTH {
            for x in 0..WIDTH {
                h = (h ^ column.get(x, y, z) as u64).wrapping_mul(0x100000001b3);
            }
        }
    }
    h
}

#[test]
fn generation_is_order_independent_in_all_quadrants() {
    let points = [
        ChunkPos { x: -3, z: 1 },
        ChunkPos { x: 0, z: 0 },
        ChunkPos { x: 1, z: -2 },
        ChunkPos { x: -1, z: -1 },
    ];
    let seed = seed_from_text("Windmill");
    let mut world = World::new(seed);
    let first = points.map(|p| hash(world.column(p)));
    for p in points {
        world.unload(p);
    }
    for (p, expected) in points.into_iter().zip(first).rev() {
        assert_eq!(expected, hash(world.column(p)));
    }
    assert_ne!(first[0], hash(&Column::generate(seed + 1, points[0])));
    assert_eq!(ChunkPos::at(-1, -17), ChunkPos { x: -1, z: -2 });
    assert_eq!(seed_from_text("-1"), u64::MAX);
}

#[test]
fn every_seed_starts_on_dry_footing() {
    for seed in 0..64 {
        let mut world = World::new(seed);
        let [x, y, z] = spawn(seed);
        assert_eq!(world.get(x, y - 1, z), Block::Grass);
        assert_eq!(world.get(x, y, z), Block::Air);
        assert_eq!(world.get(x, y + 1, z), Block::Air);
    }
}

#[test]
fn edits_survive_eviction_restart_and_late_generation() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("island.voxel");
    let mut world = World::new(123);
    let positions = [(-17, -16), (-16, -17), (-1, 0), (0, -1), (15, 15), (16, 16)];
    for (x, z) in positions {
        assert!(world.set(x, 100, z, Block::Log));
        let pos = ChunkPos::at(x, z);
        world.install(pos, Column::generate(123, pos));
        assert_eq!(world.get(x, 100, z), Block::Log);
        world.unload(pos);
        assert_eq!(world.loaded_count(), 0);
        world.install(pos, Column::generate(123, pos));
        assert_eq!(world.get(x, 100, z), Block::Log);
        world.unload(pos);
    }
    assert!(!world.set(0, world.max_y(), 0, Block::Stone));
    assert_eq!(world.loaded_count(), 0);
    world.save(&path).unwrap();
    let mut restored = World::load(&path).unwrap();
    assert_eq!(restored.seed(), 123);
    for (x, z) in positions {
        assert_eq!(restored.get(x, 100, z), Block::Log);
    }
    assert_eq!(restored.get(17, 100, 16), Block::Air);
}

#[test]
fn snapshots_are_atomic_and_reject_corruption() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("world.voxel");
    let mut world = World::new(1);
    let before = world.snapshot();
    world.set(0, 110, 0, Block::Stone);
    before.save(&path).unwrap();
    assert_eq!(World::load(&path).unwrap().get(0, 110, 0), Block::Air);
    // An interrupted writer leaves its scratch file beside the intact commit.
    fs::write(dir.path().join("partial.tmp"), b"RCVOX").unwrap();
    assert_eq!(World::load(&path).unwrap().get(0, 110, 0), Block::Air);
    world.save(&path).unwrap();
    assert_eq!(World::load(&path).unwrap().get(0, 110, 0), Block::Stone);
    let mut bytes = fs::read(&path).unwrap();
    bytes[12] ^= 1;
    fs::write(&path, &bytes).unwrap();
    assert_eq!(
        World::load(&path).err().unwrap().kind(),
        ErrorKind::InvalidData
    );
    assert!(World::load(&dir.path().join("partial.tmp")).is_err());
}
