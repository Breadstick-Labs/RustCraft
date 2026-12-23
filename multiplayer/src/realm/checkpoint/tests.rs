use super::{Checkpoint, Id, Realm};
use crate::wire::Dimension;
use anyhow::Result;
use rustcraft_survival::{Pack, Vitals, life::Station};
use rustcraft_voxel::{Block, player::Player};
use std::{collections::BTreeMap, fs};

#[test]
fn v1_restores_positions_and_starts_life_at_the_saved_tick() -> Result<()> {
    let id: Id = [9; 32];
    let player = Player::new(9);
    let bytes = postcard::to_allocvec(&(1_u8, true, 215_u64, BTreeMap::from([(id, player)])))?;
    let state = Checkpoint::decode(&bytes)?;
    assert!(state.generation);
    assert_eq!(state.players[&id].feet, player.feet);
    assert_eq!(state.tick, 215);
    assert_eq!(state.life.time, 215);
    assert!(state.explorers.is_empty());
    assert!(state.other_life.is_empty());
    Ok(())
}

#[test]
fn importing_an_old_build_protects_its_leaf_edits_without_regenerating_terrain() -> Result<()> {
    use rustcraft_voxel::{Generator, World};
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("import.rcvox");
    let mut old = World::with_generator(83, Generator::Millwater);
    old.set(-32, 115, 0, Block::SpruceLeaves);
    old.save(&source)?;
    let world = dir.path().join("imported");
    let mut realm = Realm::open(&world, "different", Some(&source))?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(layer.world.generator(), Generator::Millwater);
    layer.life.tick(&mut layer.world, &[[0., 115., 0.]]);
    assert_eq!(layer.world.get(-32, 115, 0), Block::PlacedSpruceLeaves);
    layer.world.set(-33, 115, 0, Block::SpruceLeaves);
    realm.checkpoint().write()?;
    drop(realm);
    let mut reopened = Realm::open(&world, "again", None)?;
    let layer = reopened.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.tick(&mut layer.world, &[]);
    assert_eq!(layer.world.get(-32, 115, 0), Block::PlacedSpruceLeaves);
    assert_eq!(layer.world.get(-33, 115, 0), Block::SpruceLeaves);
    Ok(())
}

// Written with the v2 positional Postcard layout and the original first-night crate.
#[test]
fn v2_checkpoint_preserves_creatures_drops_and_inventory() {
    use rustcraft_survival::{
        Stack,
        life::{Body, Creature},
    };
    let cp =
        Checkpoint::decode(include_bytes!("../../../tests/fixtures/inhabited-v2.rcnet")).unwrap();
    assert_eq!(cp.life.time, 23000);
    assert_eq!(
        cp.explorers[&[4; 32]].pack.items.belt[0],
        Some(Stack {
            id: 5,
            meta: 0,
            count: 3
        })
    );
    let [sheep, logs] = cp.life.entities.as_slice() else {
        panic!("Expected both v2 entities");
    };
    assert!(matches!(sheep.body, Body::Creature(Creature::Sheep)));
    assert_eq!(
        (sheep.id, sheep.at, sheep.health, sheep.fleece),
        (207, [12.5, 62., -8.5], 7, 0)
    );
    assert!(matches!(
        logs.body,
        Body::Drop(Stack {
            id: 17,
            meta: 1,
            count: 4
        })
    ));
    assert_eq!(logs.id, 208);
}

#[test]
fn loads_the_previous_postcard_player_and_clock_from_disk_format() {
    let id: Id = [4; 32];
    let v2_explorer = (
        Pack::default(),
        Vitals::default(),
        Station::Closed,
        None::<[i32; 3]>,
        0_f32,
    );
    let explorers = BTreeMap::from([(id, v2_explorer)]);
    let v2_life = (
        23000_u64,
        Vec::<()>::new(),
        Vec::<()>::new(),
        Vec::<()>::new(),
        0_u64,
    );
    let old = (
        2_u8,
        true,
        88_u64,
        BTreeMap::from([(id, Player::new(9))]),
        explorers,
        v2_life,
    );
    let bytes = postcard::to_allocvec(&old).unwrap();
    let cp = Checkpoint::decode(&bytes).unwrap();
    assert!(cp.players.contains_key(&id));
    assert_eq!(cp.explorers[&id].vitals.health, 20);
    assert_eq!(cp.life.time, 23000);
    assert_eq!(cp.version, 3);
}

#[test]
fn incomplete_generation_keeps_the_last_committed_world_in_every_dimension() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let folder = dir.path();
    let mut realm = Realm::open(folder, "Harbor", None)?;
    realm.tick = 30;
    for layer in realm.layers.values_mut() {
        layer.world.set(1, 96, 3, Block::Stone);
    }
    realm.checkpoint().write()?;
    realm.committed();
    let index = fs::read(folder.join("level.rcnet"))?;
    assert_eq!(index[0], 3);
    for name in ["level-a.rcvox", "nether-b.rcvox", "end-b.rcvox"] {
        assert!(folder.join(name).is_file());
    }

    // Force the last snapshot to fail after the other two have been written.
    fs::create_dir(folder.join("end-a.rcvox"))?;
    realm.tick = 55;
    for layer in realm.layers.values_mut() {
        layer.world.set(1, 96, 3, Block::DiamondOre);
    }
    assert!(realm.checkpoint().write().is_err());
    assert!(folder.join("level-b.rcvox").is_file());
    assert!(folder.join("nether-a.rcvox").is_file());
    assert_eq!(fs::read(folder.join("level.rcnet"))?, index);
    drop(realm);

    let mut restored = Realm::open(folder, "Harbor", None)?;
    assert_eq!(restored.tick, 30);
    for dim in [Dimension::Overworld, Dimension::Nether, Dimension::End] {
        let layer = restored.layers.get_mut(&dim).unwrap();
        assert_eq!(layer.world.get(1, 96, 3), Block::Stone);
    }
    Ok(())
}

#[test]
fn corrupt_or_unrecognized_checkpoints_do_not_open() {
    for bytes in [b"".as_slice(), &[1], &[2], &[3], &[4, 0]] {
        assert!(Checkpoint::decode(bytes).is_err());
    }
}

#[test]
fn loading_old_binary_gear_preserves_enchantments_on_the_final_use() -> Result<()> {
    use rustcraft_survival::{Stack, wear_tool};
    // The original wire format was the item id, metadata and stack count.
    let spells = 0x3333_u64 << 13;
    for (damage, expected) in [(0, 0), (249, 249), (250, 249)] {
        let bytes = postcard::to_allocvec(&(257u16, spells | damage, 1u8))?;
        let stack: Stack = postcard::from_bytes(&bytes)?;
        assert_eq!(stack.meta, spells | expected);
        assert_eq!(
            postcard::to_allocvec(&stack)?,
            postcard::to_allocvec(&(257u16, spells | expected, 1u8))?
        );
        let mut slot = Some(stack);
        wear_tool(&mut slot, (250 - expected) as u16);
        assert!(slot.is_none());
    }
    Ok(())
}

#[test]
fn checkpoints_keep_their_dimension_family_and_require_a_matching_reader() -> Result<()> {
    use rustcraft_voxel::{Generator::*, World};
    for (home, nether, end) in [
        (Cages, CagesNether, NaturalEnd),
        (Tall, TallNether, TallEnd),
        (TallWilderness, TallNether, TallEnd),
        (CopperVeins, NetherOres, FurnishedEnd),
        (Trials, NetherOres, FurnishedEnd),
        (CopperVeinsWilderness, NetherOresWilderness, TallEnd),
    ] {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("realm");
        let map = root.path().join("home.rcworld");
        World::with_generator(2, home).save(&map)?;
        let mut realm = Realm::open(&folder, "2", Some(&map))?;
        let y = home.min_y() + 3;
        for (dim, g) in [
            (Dimension::Overworld, home),
            (Dimension::Nether, nether),
            (Dimension::End, end),
        ] {
            let layer = realm.layers.get_mut(&dim).unwrap();
            assert_eq!(layer.world.generator(), g);
            layer
                .world
                .set(-17, y.max(g.min_y() + 3), 82, Block::DiamondOre);
        }
        realm.checkpoint().write()?;
        drop(realm);
        let mut reopened = Realm::open(&folder, "2", None)?;
        reopened.check_terrain(crate::TRIAL_PROTOCOL)?;
        assert_eq!(
            reopened.check_terrain(crate::VEIN_PROTOCOL).is_err(),
            home == Trials
        );
        reopened.check_terrain(crate::wire::AGENT_PROTOCOL)?;
        let historical = !home.has_copper_veins();
        assert_eq!(
            reopened.check_terrain(crate::BLOCK_PROTOCOL).is_ok(),
            historical
        );
        assert_eq!(
            reopened.check_terrain(crate::HEIGHT_PROTOCOL).is_ok(),
            historical
        );
        assert_eq!(
            reopened.check_terrain(crate::CAGE_PROTOCOL).is_ok(),
            home == Cages
        );
        for (dim, g) in [
            (Dimension::Overworld, home),
            (Dimension::Nether, nether),
            (Dimension::End, end),
        ] {
            let layer = reopened.layers.get_mut(&dim).unwrap();
            assert_eq!(layer.world.generator(), g);
            assert_eq!(
                layer.world.get(-17, y.max(g.min_y() + 3), 82),
                Block::DiamondOre
            );
        }
    }
    Ok(())
}

#[test]
fn parked_dimensions_require_new_terrain_support_and_matching_checkpoints() -> Result<()> {
    use rustcraft_voxel::{Generator::*, World};
    for (dim, g) in [
        (Dimension::Nether, NetherOres),
        (Dimension::Nether, NetherOresWilderness),
        (Dimension::End, FurnishedEnd),
    ] {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("realm");
        let map = root.path().join("home.rcworld");
        World::with_generator(2, Tall).save(&map)?;
        let mut realm = Realm::open(&folder, "2", Some(&map))?;
        realm.check_terrain(crate::BLOCK_PROTOCOL)?;
        realm.layers.get_mut(&dim).unwrap().world = World::with_generator(2, g);
        assert!(realm.check_terrain(crate::BLOCK_PROTOCOL).is_err());
        realm.check_terrain(crate::TRIAL_PROTOCOL)?;
        realm.check_terrain(crate::VEIN_PROTOCOL)?;
        realm.checkpoint().write()?;
        drop(realm);
        let err = Realm::open(&folder, "2", None).err().unwrap();
        assert!(err.to_string().contains("Mismatched dimension"));
    }
    Ok(())
}

#[test]
fn a_destination_snapshot_cannot_be_imported_as_the_home_world() -> Result<()> {
    use rustcraft_voxel::{Generator, World};
    for g in [
        Generator::NetherLandmarks,
        Generator::CagesNether,
        Generator::TallNether,
        Generator::NetherOres,
        Generator::NetherOresWilderness,
        Generator::EndIslands,
        Generator::TallEnd,
        Generator::FurnishedEnd,
    ] {
        let root = tempfile::tempdir()?;
        let map = root.path().join("destination.rcworld");
        World::with_generator(42, g).save(&map)?;
        let err = Realm::open(root.path(), "42", Some(&map)).err().unwrap();
        assert!(err.to_string().contains("overworld generator"));
    }
    Ok(())
}

#[test]
fn tall_rejoin_checks_private_pot_designs_before_downgrade() -> Result<()> {
    use rustcraft_survival::{ItemSet, Stack};
    use rustcraft_voxel::{Generator, World};
    let root = tempfile::tempdir()?;
    let folder = root.path().join("realm");
    let map = root.path().join("home.rcworld");
    World::with_generator(2, Generator::Tall).save(&map)?;
    let mut realm = Realm::open(&folder, "2", Some(&map))?;
    let warm = Stack {
        meta: (1 << 12) | 3,
        ..Stack::one(4328)
    };
    let cold = Stack {
        meta: (1 << 20) | 6,
        ..Stack::one(4328)
    };
    let bag = [42; 32];
    let personal = [43; 32];
    realm.join(bag, "Bag".into(), 2)?;
    realm.join(personal, "Storage".into(), 2)?;
    realm.explorers.get_mut(&bag).unwrap().pack.items.bag[26] = Some(warm);
    let mut storage = [None; 27];
    storage[26] = Some(cold);
    realm
        .explorers
        .get_mut(&personal)
        .unwrap()
        .restore_ender_slots(storage);
    realm.checkpoint().write()?;
    drop(realm);

    let reopened = Realm::open(&folder, "2", None)?;
    reopened.check_terrain(crate::HEIGHT_PROTOCOL)?;
    let old = crate::wire::item_set(crate::HEIGHT_PROTOCOL);
    reopened.check_legacy(&[44; 32], old)?;
    for id in [bag, personal] {
        let rejection = reopened.check_legacy(&id, old).unwrap_err();
        assert!(rejection.to_string().contains("saved inventory"));
        reopened.check_legacy(&id, ItemSet::Current)?;
    }
    assert_eq!(reopened.explorers[&bag].pack.items.bag[26], Some(warm));
    assert_eq!(reopened.explorers[&personal].ender_slots()[26], Some(cold));
    Ok(())
}
