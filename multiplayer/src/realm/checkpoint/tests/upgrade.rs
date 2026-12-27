//! Expected facts observed with the original reader. The realm clock and
//! Overworld simulation clock are independent even before the first tick.
use super::super::{INDEX, Opened, VERSION, WorldAction, backup, world_action, world_file};
use super::{Block, Checkpoint, Dimension, Realm};
use crate::{identity::HostKey, recovery::Recovery};
use anyhow::Result;
use rustcraft_survival::{
    Stack,
    life::{Body, Creature},
};
use rustcraft_voxel::{Generator, World};
use std::{
    fs,
    path::{Path, PathBuf},
};

const V2: &[u8] = include_bytes!("../../../../tests/fixtures/inhabited-v2.rcnet");

#[test]
fn historical_postcard_fixture_has_not_been_recreated() {
    use sha2::{Digest, Sha256};
    assert_eq!(
        format!("{:x}", Sha256::digest(V2)),
        "aba7f38e9e84c14f1d8685219629e011b8c1d0c375236eae4e17086bd957f6b9"
    );
}

fn seed(folder: &Path) -> Result<PathBuf> {
    fs::create_dir(folder)?;
    HostKey::open(folder)?;
    fs::write(folder.join("cheats.rcnet"), "off")?;
    let mut terrain = World::with_generator(64, Generator::Millwater);
    terrain.set(-17, 80, 0, Block::Glass);
    terrain.set(-17, 40, 1, Block::Air);
    terrain.save(&world_file(folder, true, Dimension::Overworld))?;
    fs::write(folder.join(INDEX), V2)?;
    Ok(Recovery::capture::<backup::Server>(folder, V2)?.destination(folder))
}

fn facts(realm: &mut Realm) {
    assert_eq!(realm.tick, 88);
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(layer.life.time, 23000);
    assert_eq!(layer.world.generator(), Generator::Millwater);
    assert_eq!(layer.world.get(-17, 80, 0), Block::Glass);
    assert_eq!(layer.world.edited_block([-17, 40, 1]), Some(Block::Air));
    assert_eq!(
        realm.explorers[&[4; 32]].pack.items.belt[0],
        Some(Stack {
            id: 5,
            meta: 0,
            count: 3
        })
    );
    let [sheep, logs] = layer.life.entities.as_slice() else {
        panic!()
    };
    assert_eq!(
        (sheep.id, sheep.at, sheep.health),
        (207, [12.5, 62., -8.5], 7)
    );
    assert!(matches!(sheep.body, Body::Creature(Creature::Sheep)));
    assert_eq!(logs.id, 208);
    assert!(matches!(
        logs.body,
        Body::Drop(Stack {
            id: 17,
            meta: 1,
            count: 4
        })
    ));
}

#[test]
fn historical_world_upgrades_once_and_remains_recoverable_after_rotation() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("world");
    let recovery = seed(&source)?;
    let restored = tmp.path().join("recovered");
    let old_terrain = fs::read(source.join("level-a.rcvox"))?;
    let identity = fs::read(source.join("host.key"))?;
    for action in [
        WorldAction::Inspect,
        WorldAction::Verify,
        WorldAction::DryRun,
    ] {
        assert!(world_action(&source, action)?.contains("2 migration steps"));
        assert_eq!(fs::read(source.join(INDEX))?, V2);
        assert!(!recovery.exists());
        assert!(!source.join("voxel.lock").exists());
    }
    let export = tmp.path().join("export");
    backup::backup_world(&source, &export)?;
    assert!(!recovery.exists());
    assert_eq!(fs::read(export.join(INDEX))?, V2);
    let mut realm = Realm::open(&source, "unused", None)?;
    facts(&mut realm);
    assert!(world_action(&source, WorldAction::Upgrade).is_err());
    drop(realm);
    let current = fs::read(source.join(INDEX))?;
    assert_eq!(current[0], VERSION);
    assert_eq!(fs::read(source.join("level-a.rcvox"))?, old_terrain);
    assert!(Opened::read(&source, &current)?.applied.is_empty());
    let stamp = source.join(INDEX).metadata()?.modified()?;
    assert!(world_action(&source, WorldAction::Upgrade)?.contains("0 migration steps"));
    let mut realm = Realm::open(&source, "unused", None)?;
    facts(&mut realm);
    assert_eq!(source.join(INDEX).metadata()?.modified()?, stamp);
    for _ in 0..2 {
        realm.checkpoint().write()?;
        drop(realm);
        realm = Realm::open(&source, "unused", None)?;
        facts(&mut realm);
    }
    let _ = realm.join([4; 32], "Keeper".into(), 3)?;
    realm.step();
    assert_eq!(realm.tick, 89);
    assert_eq!(realm.layers[&Dimension::Overworld].life.time, 23001);
    drop(realm);
    backup::restore_world(&recovery, &restored)?;
    assert_eq!(fs::read(restored.join(INDEX))?, V2);
    assert_eq!(fs::read(restored.join("level-a.rcvox"))?, old_terrain);
    assert_eq!(fs::read(restored.join("host.key"))?, identity);
    assert_eq!(fs::read(restored.join("cheats.rcnet"))?, b"off");
    world_action(&restored, WorldAction::Verify)?;
    assert!(!restored.join("voxel.lock").exists());
    world_action(&restored, WorldAction::Upgrade)?;
    assert_eq!(fs::read(restored.join(INDEX))?, current);
    facts(&mut Realm::open(&restored, "unused", None)?);
    assert_eq!(fs::read(recovery.join(INDEX))?, V2);
    // A changed, otherwise readable member must fail even when re-exporting
    // the backup. Recomputing the manifest would hide this corruption.
    fs::write(recovery.join("cheats.rcnet"), b"on")?;
    assert!(world_action(&recovery, WorldAction::Verify).is_err());
    assert!(backup::backup_world(&recovery, &tmp.path().join("unsafe")).is_err());
    assert!(!tmp.path().join("unsafe").exists());
    Ok(())
}

#[test]
fn metadata_probes_and_failed_conversions_leave_the_source_intact() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("world");
    assert!(world_action(&source, WorldAction::Upgrade).is_err());
    assert!(!source.exists());
    let recovery = seed(&source)?;
    fs::create_dir(&recovery)?;
    assert!(Realm::open(&source, "unused", None).is_err());
    assert_eq!(fs::read(source.join(INDEX))?, V2);
    assert!(!source.join("level-b.rcvox").exists());
    let mut extended = V2.to_vec();
    extended.push(0);
    assert!(Checkpoint::decode(&extended).is_err());
    let dir = tmp.path().join("valid");
    seed(&dir)?;
    world_action(&dir, WorldAction::Upgrade)?;
    let index = dir.join(INDEX);
    let bytes = fs::read(&index)?;
    let good: serde_json::Value = serde_json::from_slice(&bytes[1..])?;
    for (pointer, value) in [
        ("/schema/data_version", serde_json::json!(999)),
        ("/schema/registry", serde_json::json!("unknown")),
        ("/version", serde_json::json!(3)),
        ("/schema", serde_json::Value::Null),
    ] {
        let mut bad = good.clone();
        *bad.pointer_mut(pointer).unwrap() = value;
        let mut broken = vec![VERSION];
        serde_json::to_writer(&mut broken, &bad)?;
        fs::write(&index, &broken)?;
        assert!(Realm::open(&dir, "unused", None).is_err());
        assert_eq!(fs::read(&index)?, broken);
    }
    fs::write(&index, &bytes)?;
    // A perfectly valid file from a different generation with the same seed.
    World::with_generator(64, Generator::Millwater).save(&dir.join("level-a.rcvox"))?;
    assert!(Realm::open(&dir, "unused", None).is_err());
    assert_eq!(fs::read(index)?, bytes);
    Ok(())
}

#[test]
fn an_older_capture_cannot_undo_a_later_save_in_the_same_tick() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let folder = tmp.path();
    let mut realm = Realm::open(folder, "64", None)?;
    let earlier = realm.checkpoint();
    realm
        .layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .life
        .time = 10030;
    realm.checkpoint().write()?;
    assert!(earlier.write().is_err());
    drop(realm);
    assert_eq!(
        Realm::open(folder, "64", None)?.layers[&Dimension::Overworld]
            .life
            .time,
        10030
    );
    Ok(())
}

#[test]
fn pending_snapshot_holds_the_lock_and_refuses_a_changed_root() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let folder = tmp.path();
    let realm = Realm::open(folder, "64", None)?;
    realm.checkpoint().write()?;
    let save = realm.checkpoint();
    drop(realm);
    assert!(Realm::open(folder, "64", None).is_err());
    let path = folder.join(INDEX);
    fs::write(&path, b"future data")?;
    assert!(save.write().is_err());
    assert_eq!(fs::read(&path)?, b"future data");
    assert!(!folder.join("level-b.rcvox").exists());
    Ok(())
}
