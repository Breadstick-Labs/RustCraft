use rustcraft_voxel::{Block, ChunkPos, Generator, World};
use sha2::{Digest, Sha256};

/// Frozen RCVOXEL v1 layout. Do not use the current snapshot encoder here.
fn legacy(count: u16) -> Vec<u8> {
    let mut data = b"RCVOXEL\0\x01\x00\x02\x00".to_vec();
    data.extend(64u64.to_le_bytes());
    data.extend(u64::from(count).to_le_bytes());
    for index in 0..count {
        data.extend((-1i32).to_le_bytes());
        data.extend(1i32.to_le_bytes());
        data.extend(index.to_le_bytes());
        data.push(index as u8);
    }
    data.extend(Sha256::digest(&data));
    data
}

#[test]
fn all_legacy_states_keep_their_ids_and_upgrade_to_the_wide_format() {
    let mut world = World::from_bytes(&legacy(243)).unwrap();
    assert_eq!(world.generator(), Generator::Launch);
    let entries: Vec<_> = world.column_edits(ChunkPos { x: -1, z: 1 }).collect();
    let names = entries
        .iter()
        .map(|(index, block)| {
            assert_eq!(*index, block.state_id());
            format!("{block:?}")
        })
        .collect::<Vec<_>>()
        .join(",");
    // SHA-256 of the comma-separated v1.1.1 discriminant names, in storage order.
    assert_eq!(
        format!("{:x}", Sha256::digest(names)),
        "af5a5ca40aa4835697906b55db2c2155cdec23ec0b8576cd857171cb47aec7c6"
    );
    assert!(Block::ALL.len() > 256);
    let all: Vec<_> = Block::ALL
        .iter()
        .enumerate()
        .map(|(i, &block)| (i as u16, block))
        .collect();
    let pos = ChunkPos { x: 1, z: -1 };
    assert!(world.apply_edits(pos, &all));
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    assert_eq!(&bytes[8..10], &2u16.to_le_bytes());
    assert_eq!(bytes.len(), 60 + 12 * (entries.len() + all.len()));
    let after = World::from_bytes(&bytes).unwrap();
    assert_eq!(after.column_edits(pos).collect::<Vec<_>>(), all);
    assert_eq!(
        after
            .column_edits(ChunkPos { x: -1, z: 1 })
            .collect::<Vec<_>>(),
        entries
    );
}

#[test]
fn unsupported_versions_and_states_fail_even_with_a_matching_checksum() {
    assert!(World::from_bytes(&legacy(244)).is_err());
    for (offset, value) in [(8, 3u16), (10, u16::MAX), (38, u16::MAX)] {
        let mut world = World::new(64);
        world.set(0, 110, 0, Block::Tideglass15);
        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        bytes.truncate(bytes.len() - 32);
        bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
        bytes.extend(Sha256::digest(&bytes));
        assert!(World::from_bytes(&bytes).is_err());
    }
}

#[test]
fn all_1_4_states_keep_their_indices_before_the_first_serving() {
    let names = Block::ALL[..301]
        .iter()
        .map(|b| format!("{b:?}"))
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(
        format!("{:x}", Sha256::digest(names)),
        "da74b2e55fdd27b59511dba64fcf012f6d44046310afcb112c19babb931e024e"
    );
    for n in 1..=5 {
        assert_eq!(Block::cake(n).state_id(), 300 + u16::from(n));
        assert_eq!(Block::cake(n).cake_slices(), Some(n));
    }
    assert_eq!(Block::cake(6), Block::Cake);
    assert_eq!(Block::cake(0), Block::Air);
}
