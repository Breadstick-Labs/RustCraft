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

fn json_root(state: &serde_json::Value) -> Result<Vec<u8>> {
    let mut bytes = vec![state["version"].as_u64().unwrap() as u8];
    serde_json::to_writer(&mut bytes, state)?;
    Ok(bytes)
}

#[test]
fn selected_parked_terrain_cannot_be_left_out_of_recovery_or_regenerated() -> Result<()> {
    for generation in [false, true] {
        let tmp = tempfile::tempdir()?;
        let folder = tmp.path().join("server");
        let export = tmp.path().join("export");
        let mut world = Realm::open(&folder, "Harbour", None)?;
        HostKey::open(&folder)?;
        world
            .layers
            .get_mut(&Dimension::Nether)
            .unwrap()
            .world
            .set(-17, 80, 0, Block::Glass);
        world.checkpoint().write()?;
        if !generation {
            world.checkpoint().write()?;
        }
        drop(world);
        let root = folder.join(INDEX);
        let mut state: serde_json::Value = serde_json::from_slice(&fs::read(&root)?[1..])?;
        assert_eq!(state["generation"], generation);
        state["version"] = 3.into();
        state.as_object_mut().unwrap().remove("schema");
        let intact = json_root(&state)?;
        let path = world_file(&folder, generation, Dimension::Nether);
        let before = fs::read(&path)?;
        assert_eq!(World::load(&path)?.get(-17, 80, 0), Block::Glass);
        state["other_life"]
            .as_object_mut()
            .unwrap()
            .remove("Nether");
        let missing = json_root(&state)?;
        fs::write(&root, &missing)?;
        for action in [
            WorldAction::Inspect,
            WorldAction::Verify,
            WorldAction::DryRun,
            WorldAction::Upgrade,
        ] {
            assert!(
                world_action(&folder, action)
                    .unwrap_err()
                    .to_string()
                    .contains("Nether")
            );
        }
        assert!(Realm::open(&folder, "other", None).is_err());
        assert!(backup::backup_world(&folder, &export).is_err());
        assert!(!export.exists());
        assert_eq!(fs::read(&root)?, missing);
        assert_eq!(fs::read(&path)?, before);
        assert!(fs::read_dir(&folder)?.all(|item| !item.unwrap().file_type().unwrap().is_dir()));
        fs::write(&root, intact)?;
        backup::backup_world(&folder, &export)?;
        assert_eq!(
            fs::read(world_file(&export, generation, Dimension::Nether))?,
            before
        );
        for _ in 0..2 {
            let mut reopened = Realm::open(&folder, "other", None)?;
            assert_eq!(
                reopened
                    .layers
                    .get_mut(&Dimension::Nether)
                    .unwrap()
                    .world
                    .get(-17, 80, 0),
                Block::Glass
            );
            reopened.checkpoint().write()?;
        }
    }
    Ok(())
}

#[test]
fn historical_defaults_do_not_hide_missing_mode_or_unknown_player_data() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let folder = tmp.path().join("server");
    seed(&folder)?;
    world_action(&folder, WorldAction::Upgrade)?;
    let mut state: serde_json::Value = serde_json::from_slice(&fs::read(folder.join(INDEX))?[1..])?;
    for version in [VERSION, 3] {
        state["version"] = version.into();
        if version == 3 {
            state.as_object_mut().unwrap().remove("schema");
        }
        Checkpoint::decode(&json_root(&state)?)?;
        for field in ["mode", "other_life"] {
            let mut broken = state.clone();
            broken.as_object_mut().unwrap().remove(field);
            assert!(Checkpoint::decode(&json_root(&broken)?).is_err(), "{field}");
        }
        for pointer in [
            "/life",
            "/explorers/0/1",
            "/players/0/1",
            "/explorers/0/1/pack",
        ] {
            let mut broken = state.clone();
            broken.pointer_mut(pointer).unwrap()["unknown"] = u64::MAX.into();
            assert!(
                Checkpoint::decode(&json_root(&broken)?).is_err(),
                "{pointer}"
            );
        }
    }
    // Pre-dimension v3 had neither world rules nor player modes. Gear
    // arrived with travel, and personal chests came even later.
    for field in ["mode", "other_life"] {
        state.as_object_mut().unwrap().remove(field);
    }
    state["life"].as_object_mut().unwrap().remove("rules");
    for field in ["mode", "journal", "flying", "owner", "journey"] {
        state["explorers"][0][1]
            .as_object_mut()
            .unwrap()
            .remove(field);
    }
    assert!(Checkpoint::decode(&json_root(&state)?).is_err());
    for field in ["gear", "ender"] {
        state["explorers"][0][1]
            .as_object_mut()
            .unwrap()
            .remove(field)
            .unwrap();
    }
    let old = Checkpoint::decode(&json_root(&state)?)?;
    assert_eq!(old.life.time, 23000);
    assert_eq!(old.tick, 88);
    Ok(())
}

#[test]
fn a_split_player_and_inventory_cannot_be_adopted_or_backed_up() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let folder = tmp.path().join("server");
    seed(&folder)?;
    let index = folder.join(INDEX);
    let copy = tmp.path().join("copy");
    let check = |bytes: &[u8]| -> Result<()> {
        fs::write(&index, bytes)?;
        for action in [
            WorldAction::Inspect,
            WorldAction::Verify,
            WorldAction::DryRun,
            WorldAction::Upgrade,
        ] {
            let error = world_action(&folder, action).unwrap_err();
            assert!(error.to_string().contains("no matching"), "{error}");
        }
        assert!(Realm::open(&folder, "unused", None).is_err());
        assert!(backup::backup_world(&folder, &copy).is_err());
        assert!(!copy.exists());
        assert_eq!(fs::read(&index)?, bytes);
        Ok(())
    };

    // Both records have an ID in this historical positional file.
    let mut different = V2.to_vec();
    assert_eq!(&different[4..36], &[4; 32]);
    assert_eq!(&different[58..90], &[4; 32]);
    different[58] = 5;
    check(&different)?;

    fs::write(&index, V2)?;
    world_action(&folder, WorldAction::Upgrade)?;
    let mut state: serde_json::Value = serde_json::from_slice(&fs::read(&index)?[1..])?;
    for version in [VERSION, 3] {
        if version == 3 {
            state["version"] = version.into();
            state.as_object_mut().unwrap().remove("schema");
        }
        Checkpoint::decode(&json_root(&state)?)?.validate()?;
        for group in ["players", "explorers"] {
            let mut bad = state.clone();
            bad[group][0][0][2] = 5.into();
            check(&json_root(&bad)?)?;
        }
        let mut absent = state.clone();
        absent["players"] = serde_json::json!([]);
        check(&json_root(&absent)?)?;
        // A v1 player can remain offline through later upgrades.
        let mut waiting = state.clone();
        waiting["explorers"] = serde_json::json!([]);
        let waiting = json_root(&waiting)?;
        if version == 3 {
            let upgraded = Opened::read(&folder, &waiting)?;
            let bytes = upgraded.candidate(&folder)?;
            let ready = Checkpoint::decode(&bytes)?;
            assert_eq!(ready.explorers.len(), 1);
            assert_eq!(ready.explorers[&[4; 32]].owner, 0);
            assert!(
                ready.explorers[&[4; 32]]
                    .pack
                    .items
                    .belt
                    .iter()
                    .all(Option::is_none)
            );
        } else {
            check(&waiting)?;
        }
    }
    Ok(())
}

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
        assert!(world_action(&source, action)?.contains("4 migration steps"));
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

#[test]
fn a_v3_ominous_trial_previews_its_first_birth_to_a_guest_and_resumes_once() -> Result<()> {
    use serde_json::json;
    let tmp = tempfile::tempdir()?;
    let folder = tmp.path().join("trial");
    fs::create_dir(&folder)?;
    HostKey::open(&folder)?;
    let cell = [8, 116, 8];
    let mut world = World::new(64);
    world.set(8, 116, 8, Block::EmptySpawner.trial_pose(true, 2));
    world.save(&world_file(&folder, true, Dimension::Overworld))?;

    // The selector and the encounter lived in separate lists in v3.
    // Reopen one step before the first scheduled skeleton.
    let mut old = Checkpoint::new(Default::default());
    old.generation = true;
    old.version = 3;
    old.tick = 317;
    old.life.time = 73;
    let mut state = serde_json::to_value(old)?;
    state["life"]["relics"] = json!({
        "waves": [[cell, {"players":[33],"living":[],"spawned":0,"next":74,
            "cooldown":0,"reward":0,"potato_rewards":false}]],
        "eggs": [[cell,51]], "claims":[], "vaults":[],
        "omens":{"33":{"bad_until":[0,0,0,0,0],"trial_until":18034}}
    });
    let original = json_root(&state)?;
    fs::write(folder.join(INDEX), &original)?;
    let recovery = Recovery::capture::<backup::Server>(&folder, &original)?.destination(&folder);
    trial_visits(&folder)?;
    assert_eq!(fs::read(recovery.join(INDEX))?, original);
    Ok(())
}

fn trial_visits(folder: &Path) -> Result<()> {
    use crate::Frame;
    use rustcraft_survival::life::{CageView, SpawnSpec};
    let cell = [8, 116, 8];
    let expected = CageView {
        cell,
        occupant: SpawnSpec::Adult(Creature::Skeleton),
    };
    let mut owner = [0; 32];
    owner[0] = 33;
    let guest = [27; 32];
    for visit in 0..3 {
        let mut realm = Realm::open(folder, "64", None)?;
        assert_eq!(realm.tick, 317 + visit);
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        assert_eq!(layer.life.time, 73 + visit);
        assert_eq!(
            layer.world.get(8, 116, 8),
            Block::EmptySpawner.trial_pose(true, 2)
        );
        let (_, mut owner_view) = realm.join(owner, "Keeper".into(), 2)?;
        let (_, mut guest_view) = realm.join(guest, "Guest".into(), 2)?;
        realm
            .online
            .get_mut(&owner)
            .unwrap()
            .relocate([8.5, 116., 10.5]);
        realm
            .online
            .get_mut(&guest)
            .unwrap()
            .relocate([6.5, 116., 10.5]);
        for before in [true, false] {
            if !before {
                realm.advance();
            }
            for (id, views) in [(owner, &mut owner_view), (guest, &mut guest_view)] {
                let frame = realm.frame(&id, views)?;
                let view = Frame::from_scene(frame.decode_scene()?).expect("guest readback");
                assert_eq!(view.cages, [expected]);
                let born = visit != 0 || !before;
                let mut skeletons = view
                    .entities
                    .iter()
                    .filter(|e| matches!(e.body, Body::Creature(Creature::Skeleton)));
                assert_eq!(skeletons.next().map(|e| e.id), born.then_some(1));
                assert!(skeletons.next().is_none());
            }
        }
        realm.checkpoint().write()?;
        drop(realm);
        let data = fs::read(folder.join(INDEX))?;
        let saved: serde_json::Value = serde_json::from_slice(&data[1..])?;
        let life = &saved["life"];
        assert_eq!(life["time"], 74 + visit);
        assert!(life["relics"].get("eggs").is_none());
        let wave = &life["relics"]["waves"][0][1];
        assert_eq!(wave["spawned"], 1);
        assert_eq!(wave["next"], 114);
        assert_eq!(wave["living"], serde_json::json!([1]));
        assert!(world_action(folder, WorldAction::Verify)?.contains("0 migration steps"));
        assert_eq!(fs::read(folder.join(INDEX))?, data);
    }
    Ok(())
}
