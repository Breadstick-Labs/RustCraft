use super::{Dimension, Realm};
use rustcraft_voxel::{
    Block, ChunkPos, Generator, HEIGHT, WIDTH, World, lighting::ColumnLight, millwater,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

fn digest(world: &mut World, pos: ChunkPos) -> [u8; 32] {
    let center = world.column(pos).clone();
    let ring = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ]
    .map(|(dx, dz)| {
        world
            .column(ChunkPos {
                x: pos.x + dx,
                z: pos.z + dz,
            })
            .clone()
    });
    let light = ColumnLight::build(&center, ring.each_ref().map(Some));
    let mut hash = Sha256::new();
    for y in 0..HEIGHT {
        for z in 0..WIDTH {
            for x in 0..WIDTH {
                hash.update(center.get(x, y, z).state_id().to_le_bytes());
            }
        }
    }
    hash.update(light.center());
    hash.finalize().into()
}

#[test]
fn reverse_traversal_preserves_signed_borders_water_lighting_and_landmarks() {
    let positions = [
        (-1, -1),
        (0, 0),
        (1, -1),
        (1, 0),
        (2, -2),
        (2, -1),
        (2, 0),
        (2, 1),
        (3, 0),
        (4, 0),
        (4, -1),
    ]
    .map(|(x, z)| ChunkPos { x, z });
    for seed in [64, 9472, u64::MAX, 0] {
        let mut world = World::new(seed);
        let first: BTreeMap<_, _> = positions
            .iter()
            .map(|&p| (p, digest(&mut world, p)))
            .collect();
        let folder = tempfile::tempdir().unwrap();
        let mut host = Realm::open(folder.path(), &(seed as i64).to_string(), None).unwrap();
        let (arrival, _) = host.join([6; 32], "Hiker".into(), 2).unwrap();
        assert_eq!(
            (arrival.seed, arrival.generator),
            (seed, Generator::Millwater)
        );
        let reverse = &mut host.layers.get_mut(&Dimension::Overworld).unwrap().world;
        for p in positions.into_iter().rev() {
            assert_eq!(digest(reverse, p), first[&p], "seed={seed} {p:?}");
        }
        let mut combined = Sha256::new();
        for hash in first.values() {
            combined.update(hash);
        }
        println!("seed {seed}: {:x}", combined.finalize());
        let h = millwater::deck(seed);
        assert_eq!(world.get(42, h, 0), Block::Water);
        assert_eq!(world.get(42, h + 1, 0), Block::Stone);
        assert_eq!(world.get(71, h + 2, 0), Block::Air);
        assert!(world.light_at([72, h + 2, 0], 0) > 0);
    }
}
