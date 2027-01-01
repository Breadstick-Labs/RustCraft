use super::*;
use rustcraft_survival::life::{Body, Creature, Jockey, Life};
use rustcraft_voxel::Block;
use serde_json::{Value, json};

fn files(folder: &Path) -> io::Result<BTreeMap<PathBuf, Vec<u8>>> {
    fs::read_dir(folder)?
        .map(|entry| {
            let entry = entry?;
            let path = entry.path();
            // Windows denies reads through a second handle while the slot
            // holds its lock. Check the empty marker without releasing it.
            let bytes = if entry.file_name() == "session.lock" {
                let lock = entry.metadata()?;
                assert!(lock.is_file());
                assert_eq!(lock.len(), 0);
                Vec::new()
            } else {
                fs::read(&path)?
            };
            Ok((path, bytes))
        })
        .collect()
}

#[test]
fn a_duplicate_cargo_key_or_an_incomplete_current_profile_stops_before_writing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut slot, world) = Slot::create(dir.path(), "Parcels".into(), 57)?;
    let golem = Creature::CopperGolem;
    slot.info
        .life
        .entity([1., 80., 2.], Body::Creature(golem), golem.species().health);
    slot.save(&world)?;
    let path = slot.path.clone();
    let file = path.join(Desktop::ROOT);
    drop(slot);
    let mut original: Value = serde_json::from_slice(&fs::read(&file)?)?;
    let info = &mut original["slot"];
    info["explorer"]["ender"][0] = json!({"id":264, "meta":0, "count":8});
    info["explorer"]["gear"]["levels"] = json!(12);
    info["explorer"]["gear"]["offhand"] = json!({"id":264, "meta":0, "count":3});
    info["explorer"]["bed"] = json!([50, 96, -20]);
    let diamonds = &json!({"id":264, "meta":0, "count":3}).to_string();
    let stone = &json!({"id":1, "meta":0, "count":1}).to_string();
    let key = info["life"]["entities"][0]["id"]
        .as_u64()
        .unwrap()
        .to_string();
    info["life"]["copper_cargo"] = json!({(key.clone()):info["explorer"]["gear"]["offhand"]});
    let reject = |record: &str| -> Result<()> {
        fs::write(&file, record)?;
        let before = files(&path)?;
        for op in ["inspect", "dry-run", "verify", "upgrade"] {
            assert!(Slot::maintain(op, &path, None).is_err(), "{op}");
        }
        assert!(Slot::open(path.clone()).is_err());
        assert_eq!(files(&path)?, before);
        Ok(())
    };
    for record in [&original, &original["slot"]] {
        let body = record.to_string();
        let one = format!(r#""{key}":{diamonds}"#);
        assert!(body.contains(&one));
        for (first, second) in [(diamonds, stone), (stone, diamonds)] {
            let parcel = format!(r#""{key}":{first}"#);
            fs::write(&file, body.replace(&one, &parcel))?;
            Slot::maintain("verify", &path, None)?;
            reject(&body.replace(&one, &format!(r#"{parcel},"{key}":{second}"#)))?;
        }
    }
    for (section, field) in [
        ("explorer", "ender"),
        ("explorer", "gear"),
        ("explorer", "bed"),
        ("life", "environment"),
        ("life", "machines"),
        ("life", "fleet"),
    ] {
        let mut broken = original.clone();
        broken["slot"][section]
            .as_object_mut()
            .unwrap()
            .remove(field)
            .unwrap();
        reject(&broken.to_string())?;
        if section == "explorer" {
            reject(&broken["slot"].to_string())?;
            let mut lan = broken.clone();
            lan.as_object_mut().unwrap().remove("schema");
            lan["version"] = json!(1);
            lan["slot"].as_object_mut().unwrap().remove("cheats");
            reject(&lan.to_string())?;
        }
    }
    let mut early = original["slot"].clone();
    early.as_object_mut().unwrap().remove("cheats");
    early["explorer"].as_object_mut().unwrap().remove("ender");
    early["explorer"]["bed"] = Value::Null;
    fs::write(&file, early.to_string())?;
    Slot::maintain("verify", &path, None)?;
    for (part, field) in [
        ("pack", "cursor"),
        ("gear", "levels"),
        ("gear", "armor"),
        ("gear", "stand"),
    ] {
        let mut incomplete = early.clone();
        incomplete["explorer"][part]
            .as_object_mut()
            .unwrap()
            .remove(field)
            .unwrap();
        reject(&incomplete.to_string())?;
    }
    early["explorer"].as_object_mut().unwrap().remove("bed");
    reject(&early.to_string())?;
    Ok(())
}

#[test]
fn only_matching_selected_layers_can_block_a_legacy_conversion() -> Result<()> {
    for (selected, active, lost) in [
        (None, Dimension::Overworld, Dimension::Nether),
        (Some(false), Dimension::Nether, Dimension::End),
        (Some(true), Dimension::End, Dimension::Nether),
    ] {
        let dir = tempfile::tempdir()?;
        let (mut slot, home) = Slot::create(dir.path(), "Portals".into(), 124)?;
        let path = slot.path.clone();
        let layer =
            |dim: Dimension, seed| World::with_generator(seed, dim.generator_for(home.generator()));
        let info = &mut slot.info;
        info.checkpoint = selected;
        info.explorer.journey.dimension = active;
        if active != Dimension::Overworld {
            info.other_life
                .insert(Dimension::Overworld, Life::default());
            home.save(&path.join(extra_file(selected, Dimension::Overworld)))?;
        }
        layer(active, home.seed()).save(&path.join(terrain_file(selected)))?;
        let original = serde_json::to_vec(info)?;
        fs::write(path.join(Desktop::ROOT), &original)?;
        drop(slot);
        // Previous trip, previous generation and previous Save As destination.
        layer(active, home.seed()).save(&path.join(extra_file(selected, active)))?;
        layer(lost, home.seed())
            .save(&path.join(extra_file(Some(!selected.unwrap_or(true)), lost)))?;
        let file = path.join(extra_file(selected, lost));
        layer(lost, 125).save(&file)?;
        Slot::maintain("dry-run", &path, None)?;
        let mut missing = layer(lost, home.seed());
        missing.set(-17, 80, 0, Block::Glass);
        missing.save(&file)?;
        let before = files(&path)?;
        for op in ["inspect", "verify", "dry-run", "upgrade"] {
            assert!(Slot::maintain(op, &path, None).is_err(), "{op}");
        }
        assert!(Recovery::capture::<Desktop>(&path, &original).is_err());
        assert!(Slot::open(path.clone()).is_err());
        assert_eq!(files(&path)?, before);
        assert!(Slot::backups(&profile_folder(dir.path()))?.is_empty());
        assert_eq!(World::load(&file)?.get(-17, 80, 0), Block::Glass);
    }
    Ok(())
}

#[test]
fn invalid_riders_and_players_cannot_replace_desktop_or_browser_checkpoints() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (mut slot, world) = Slot::create(dir.path(), "Riders".into(), 42)?;
    let path = slot.path.clone();
    let mut life = Life::default();
    life.entity([0.5, 116., -1.5], Body::Creature(Creature::Chicken), 4);
    let mount = life.entities.last().unwrap().id;
    life.entity([0.5, 116.5125, -1.5], Body::Young(Creature::Zombie), 20);
    let rider = life.entities.last().unwrap().id;
    let mut data = serde_json::to_value(&life)?;
    data["jockeys"] = json!([Jockey { mount, rider }]);
    data["recovery"] = json!({
        "patients":{}, "grateful":{}, "dizzy":{}, "cages":[], "jockey_chickens":[mount]
    });
    slot.info.life = serde_json::from_value(data)?;
    let dim = Dimension::Nether;
    slot.parked.insert(
        dim,
        World::with_generator(world.seed(), world.generator().nether()),
    );
    slot.info.other_life.insert(dim, slot.info.life.clone());
    slot.save(&world)?;
    let before = files(&path)?;
    let record = transfer::Record::capture(&slot.snapshot(&world))?.verified_json()?;
    for fault in 0..3 {
        let mut save = slot.snapshot(&world);
        match fault {
            0 => save.info.life.entities.retain(|e| e.id != rider),
            1 => save
                .info
                .other_life
                .get_mut(&dim)
                .unwrap()
                .entities
                .retain(|e| e.id != rider),
            _ => save.info.player.feet[0] = f32::NAN,
        }
        assert!(transfer::Record::capture(&save).is_err());
        assert!(
            save.commit_with(|| panic!("started writing a bad checkpoint"))
                .is_err()
        );
        assert_eq!(files(&path)?, before);
    }
    drop(slot);
    assert!(Slot::open(path)?.0.info.life.valid_horses());
    let (info, _, parked) = transfer::Record::read(record.as_bytes())?.unpack()?;
    assert!(info.life.valid_horses() && info.other_life[&dim].valid_horses());
    assert_eq!(parked.len(), 1);
    Ok(())
}

#[test]
fn original_pose_only_and_first_night_slots_keep_their_unsuffixed_terrain() -> Result<()> {
    for inhabited in [false, true] {
        let dir = tempfile::tempdir()?;
        let (slot, mut home) = Slot::create(dir.path(), "Headland".into(), 91)?;
        let path = slot.path.clone();
        let player = slot.info.player;
        let mut original = json!({
            "name": "Headland",
            "player": {"feet": player.feet, "yaw": player.yaw, "pitch": player.pitch, "slot": player.slot},
        });
        if inhabited {
            let explorer = &slot.info.explorer;
            original["explorer"] = json!({
                "pack": explorer.pack, "vitals": explorer.vitals, "station": explorer.station,
                "bed": null, "progress": 0.0
            });
            original["life"] = json!({
                "time": 23000, "entities": [], "furnaces": [], "torches": [], "next_id": 0
            });
        }
        home.set(-17, 81, 7, Block::Glass);
        home.save(&path.join("terrain.rcv"))?;
        let bytes = serde_json::to_vec(&original)?;
        fs::write(path.join(Desktop::ROOT), &bytes)?;
        drop(slot);
        let (slot, mut world) = Slot::open(path.clone())?;
        assert_eq!(slot.info.player.feet, player.feet);
        assert_eq!(world.get(-17, 81, 7), Block::Glass);
        assert_eq!(slot.info.life.time, if inhabited { 23000 } else { 0 });
        drop(slot);
        assert!(Slot::maintain("verify", &path, None)?.contains("0 migration steps"));
        let backups = Slot::backups(&profile_folder(dir.path()))?;
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read(backups[0].0.join(Desktop::ROOT))?, bytes);
    }
    Ok(())
}

#[test]
fn defaults_cannot_turn_damaged_slots_into_empty_worlds() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (slot, _) = Slot::create(dir.path(), "Kingfisher".into(), 13)?;
    let path = slot.path.clone();
    drop(slot);
    let index = path.join(Desktop::ROOT);
    let original: Value = serde_json::from_slice(&fs::read(&index)?)?;
    for (where_, key) in [
        ("", "sharing"),
        ("/slot", "explorer"),
        ("/slot", "life"),
        ("/slot", "cheats"),
        ("/slot", "other_life"),
        ("/slot", "checkpoint"),
        ("/slot/explorer", "mode"),
        ("/slot/explorer", "owner"),
        ("/slot/explorer", "journey"),
        ("/slot/life", "rules"),
    ] {
        let mut broken = original.clone();
        broken
            .pointer_mut(where_)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove(key)
            .unwrap();
        let bytes = serde_json::to_vec(&broken)?;
        fs::write(&index, &bytes)?;
        assert!(Slot::maintain("verify", &path, None).is_err(), "{key}");
        assert!(Slot::open(path.clone()).is_err(), "{key}");
        assert_eq!(fs::read(&index)?, bytes);
    }
    for target in ["life", "player", "explorer"] {
        let mut legacy = original["slot"].clone();
        legacy[target]["unknown"] = json!([1, 2, 3]);
        assert!(
            shared::read(&serde_json::to_vec(&legacy)?).is_err(),
            "{target}"
        );
    }
    fs::write(&index, serde_json::to_vec(&original["slot"])?)?;
    fs::write(path.join("fallen"), [])?;
    assert!(Slot::open(path.clone()).is_err());
    assert!(Slot::backups(&profile_folder(dir.path()))?.is_empty());
    Ok(())
}
