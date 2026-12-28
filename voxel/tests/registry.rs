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
            assert_eq!(*index, u32::from(block.state_id()));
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
        .map(|(i, &block)| (i as u32, block))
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
    for (offset, value) in [
        (8, 4u16),
        (8, 2),
        (10, u16::MAX),
        (38, u16::MAX),
        (40, u16::MAX),
    ] {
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
    assert_eq!(Block::cake(6), Block::CakeSix);
    assert_eq!(Block::CakeSix.state_id(), 11_677);
    assert_eq!(Block::cake(7), Block::Cake);
    for n in 6..=7 {
        let b = Block::cake(n);
        assert_eq!(Block::from_state_id(b.state_id()), Some(b));
        assert_eq!(b.cake_slices(), Some(n));
        assert_eq!((b.launch_id(), b.variant()), (92, 0));
    }
    assert_eq!(Block::cake(0), Block::Air);
}

#[test]
fn lava_depths_follow_every_legacy_pose_without_adding_items() {
    let names = Block::ALL[..11_779]
        .iter()
        .map(|b| format!("{b:?}"))
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(
        format!("{:x}", Sha256::digest(names)),
        "bd73312e2963729ef964e38e8cf895aabbb24d730563f889888ce914e10fd04e"
    );
    assert_eq!(Block::from_launch_id(10), Some(Block::FlowingLava));
    assert_eq!(Block::FlowingLava.state_id(), 15);
    for distance in 1..=8 {
        let b = Block::lava(distance);
        assert_eq!(b.state_id(), 11_778 + u16::from(distance));
        assert_eq!(Block::from_state_id(b.state_id()), Some(b));
        assert_eq!((b.launch_id(), b.variant(), b.emission()), (10, 0, 15));
        assert!(b.is_fluid() && b.is_lava() && !b.is_solid());
        assert_ne!(Block::from_item(10, u64::from(distance)), Some(b));
    }
}

#[test]
fn water_levels_append_to_the_registry_without_changing_existing_saves() {
    let names = Block::ALL[..312]
        .iter()
        .map(|b| format!("{b:?}"))
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(
        format!("{:x}", Sha256::digest(names)),
        "266721153f9c6cffa50fdaff723346f487a4ae1cabaeb0a90363ad4aa04e1632"
    );
    for (level, state) in [(0, 118), (1, 312), (2, 313), (3, 314)] {
        let b = Block::cauldron(level);
        assert_eq!(Block::from_state_id(state), Some(b));
        assert_eq!(b.cauldron_level(), Some(level));
        assert_eq!((b.launch_id(), b.variant()), (118, 0));
        assert!(!b.is_fluid() && b.is_solid());
    }
    assert_eq!(Block::from_launch_id(118), Some(Block::Cauldron));
    assert_eq!(Block::Water.cauldron_level(), None);
}

#[test]
fn water_does_not_close_the_recess_or_add_a_swimming_surface() {
    use rustcraft_voxel::{
        player::{self, Player},
        shape,
    };
    let mut w = World::new(49);
    for y in 117..=122 {
        w.set(0, y, 0, Block::Air);
    }
    for level in 0..=3 {
        let b = Block::cauldron(level);
        w.set(0, 116, 0, b);
        let shape = shape::at(b, [Block::Air; 4], true);
        assert_eq!(shape.parts().len(), 5);
        assert_eq!(shape.parts()[0].max, [16, 5, 16]);
        let center = [0.5, 116. + 5. / 16., 0.5];
        assert_eq!(player::standing_on(&mut w, [0, 116, 0]), Some(center));
        let mut p = Player::in_world(&w);
        for [x, top, z] in [center, [0.2, 117., 0.5], [0.5, 117., 0.8]] {
            p.relocate([x, 119., z]);
            for _ in 0..30 {
                p.step(&mut w, Default::default(), false, 0.05);
            }
            assert!(p.grounded());
            assert_eq!(p.feet, [x, top, z]);
            assert!(!player::contact(&mut w, p.feet).water);
            assert!(!p.obstructed_by_edit(&w));
        }
    }
}

#[test]
fn the_rim_contents_and_any_obstruction_compete_for_the_first_surface() {
    use rustcraft_voxel::player::{Player, surface_distance};
    let mut w = World::new(49);
    let mut p = Player::in_world(&w);
    p.pitch = -1.54;
    p.yaw = 0.;
    for y in 117..=122 {
        w.set(0, y, 0, Block::Air);
    }
    for (level, top) in [(0, 5.), (1, 8.), (2, 11.), (3, 14.)] {
        w.set(0, 116, 0, Block::cauldron(level));
        for (x, height) in [(0.5, top), (0.04, 16.)] {
            p.relocate([x, 118., 0.5]);
            let eye = p.eye();
            let dir = p.forward();
            let distance = surface_distance(&mut w, [0, 116, 0], eye.into(), dir.into()).unwrap();
            assert!((eye.y + distance * dir.y - (116. + height / 16.)).abs() < 0.0001);
            let (cell, d) = p.sight(&mut w, dir, 8.).unwrap();
            assert_eq!(cell.to_array(), [0, 116, 0]);
            assert_eq!(d, distance);
        }
        // Only the water is in reach at the center, not the basin floor.
        p.relocate([0.5, 119.82, 0.5]);
        for bucket in [true, false] {
            let hit = p.target_with_bucket(&mut w, bucket);
            assert_eq!(
                hit.map(|h| h.cell.to_array()),
                (level > 0).then_some([0, 116, 0])
            );
        }
        w.set(0, 118, 0, Block::Stone);
        let (first, _) = p.sight(&mut w, p.forward(), 8.).unwrap();
        assert_eq!(first.to_array(), [0, 118, 0]);
        assert_eq!(p.target_with_bucket(&mut w, true).unwrap().cell, first);
        w.set(0, 118, 0, Block::Air);
    }
}
