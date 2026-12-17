use rustcraft_voxel::{Block, ChestSource, ChunkPos, Generator, World};
use sha2::{Digest, Sha256};

#[test]
fn upgrading_a_launch_world_preserves_a_floor_edit_and_a_replacement_distinctly() {
    let p = [-2401, 38, 2684];
    let [x, y, z] = p;
    let pos = ChunkPos::at(x, z);
    for (dy, b, expected) in [
        (-1, Block::Planks, Some(ChestSource::Dungeon)),
        (0, Block::Chest, None),
    ] {
        // Version one used a single byte for each state in the edit list.
        let mut data = b"RCVOXEL\0\x01\x00\x02\x00".to_vec();
        data.extend(77u64.to_le_bytes());
        data.extend(1u64.to_le_bytes());
        data.extend(pos.x.to_le_bytes());
        data.extend(pos.z.to_le_bytes());
        let i = ((y + dy) * 256 + z.rem_euclid(16) * 16 + x.rem_euclid(16)) as u16;
        data.extend(i.to_le_bytes());
        data.push(u8::try_from(b.state_id()).unwrap());
        data.extend(Sha256::digest(&data));
        let mut w = World::from_bytes(&data).unwrap();
        assert_eq!(w.generator(), Generator::Launch);
        assert_eq!(w.get(x, y, z), Block::Chest);
        assert_eq!(w.chest_source(p), expected);
        let mut bytes = vec![];
        w.snapshot().write_to(&mut bytes).unwrap();
        let mut current = World::from_bytes(&bytes).unwrap();
        current.install(pos, Generator::Launch.column(77, pos));
        assert_eq!(current.get(x, y + dy, z), b);
        assert_eq!(current.chest_source(p), expected);
    }
}

#[test]
fn coordinates_alone_never_grant_structure_inventory() {
    let p = [-2401, 38, 2684];
    for generator in [
        Generator::Preview,
        Generator::LaunchWilderness,
        Generator::RiverbanksWilderness,
        Generator::UplandsWilderness,
        Generator::Nether,
        Generator::End,
    ] {
        let mut world = World::with_generator(77, generator);
        assert_eq!(world.chest_source(p), None);
        world.set(p[0], p[1], p[2], Block::Chest);
        assert_eq!(world.chest_source(p), None);
    }
}
