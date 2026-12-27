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
    state.validate()?;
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
    let mut player = cp.explorers[&[4; 32]].clone();
    assert_eq!(player.strike_damage(272, cp.life.time + 1, 0), 1);
    assert_eq!(player.strike_damage(272, cp.life.time + 13, 0), 5);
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
        (sheep.id, sheep.at, sheep.health, sheep.form.coat()),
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
    assert_eq!(cp.version, 2);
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
    let index = fs::read(folder.join("level.rcnet"))?;
    assert_eq!(index[0], super::VERSION);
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
fn returning_players_keep_distinct_owners_when_their_keys_start_alike() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let folder = tmp.path().join("harbor");
    let mut realm = Realm::open(&folder, "Harbor", None)?;
    let first = [7; 32];
    let mut second = first;
    second[31] = 8;
    realm.join(first, "Harbor".into(), 2)?;
    let original = realm.explorers[&first].owner;
    assert_ne!(original, 0);
    realm.leave(&first);
    realm.join(second, "Harbor".into(), 2)?;
    let other = realm.explorers[&second].owner;
    assert_ne!(other, 0);
    assert_ne!(other, original);
    realm.checkpoint().write()?;
    let mut overlapping = realm.checkpoint();
    overlapping.state.explorers.get_mut(&second).unwrap().owner = original;
    assert!(overlapping.write().is_err());
    drop(realm);
    let mut reopened = Realm::open(&folder, "Harbor", None)?;
    for (key, owner) in [(second, other), (first, original)] {
        reopened.join(key, "Harbor".into(), 2)?;
        assert_eq!(reopened.explorers[&key].owner, owner);
    }
    Ok(())
}

#[test]
fn a_writer_cannot_strand_an_offline_inventory_in_another_profile() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let folder = tmp.path().join("harbor");
    let mut realm = Realm::open(&folder, "Harbor", None)?;
    let id = [17; 32];
    realm.join(id, "Harbor".into(), 2)?;
    let explorer = realm.explorers.get_mut(&id).unwrap();
    explorer.gear.levels = 12;
    explorer.pack.items.belt[5] = Some(rustcraft_survival::Stack::one(264));
    realm.leave(&id);
    realm.checkpoint().write()?;
    let index = folder.join("level.rcnet");
    let original = fs::read(&index)?;
    let mut pending = realm.checkpoint();
    let profile = pending.state.explorers.remove(&id).unwrap();
    pending.state.explorers.insert([18; 32], profile);
    assert!(pending.write().is_err());
    assert_eq!(fs::read(&index)?, original);
    drop(realm);
    let mut reopened = Realm::open(&folder, "Harbor", None)?;
    reopened.join(id, "Harbor".into(), 2)?;
    let who = &reopened.explorers[&id];
    assert_eq!(who.gear.levels, 12);
    assert_eq!(
        who.pack.items.belt[5],
        Some(rustcraft_survival::Stack::one(264))
    );
    Ok(())
}

#[test]
fn a_missing_offline_inventory_or_ambiguous_cargo_cannot_be_committed() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let folder = dir.path().join("harbor");
    let mut realm = Realm::open(&folder, "Harbor", None)?;
    let id = [17; 32];
    realm.join(id, "Harbor".into(), 2)?;
    realm.explorers.get_mut(&id).unwrap().gear.levels = 12;
    realm.checkpoint().write()?;
    drop(realm);
    let file = folder.join("level.rcnet");
    let original = fs::read(&file)?;
    let mut header: serde_json::Value = serde_json::from_slice(&original[1..])?;
    let check = |version: u8, data: &str| -> Result<()> {
        let bytes = [&[version], data.as_bytes()].concat();
        fs::write(&file, &bytes)?;
        assert!(Checkpoint::decode(&bytes).is_err());
        assert!(Realm::open(&folder, "Harbor", None).is_err());
        assert_eq!(fs::read(&file)?, bytes);
        Ok(())
    };
    let profile = &mut header["explorers"][0][1];
    let gear = profile.as_object_mut().unwrap().remove("gear").unwrap();
    assert_eq!(gear["levels"], 12);
    check(super::VERSION, &header.to_string())?;
    header["explorers"][0][1]["gear"] = gear;
    for version in [super::VERSION, 3] {
        if version == 3 {
            header.as_object_mut().unwrap().remove("schema");
            header["version"] = version.into();
        }
        let body = header.to_string();
        Checkpoint::decode(&[&[version], body.as_bytes()].concat())?;
        for field in ["gear", "bed"] {
            let mut damaged = header.clone();
            damaged["explorers"][0][1]
                .as_object_mut()
                .unwrap()
                .remove(field)
                .unwrap();
            check(version, &damaged.to_string())?;
        }
        let duplicate = body.replacen(
            r#""life":{"#,
            r#""life":{"copper_cargo":{"1":{"id":264,"meta":0,"count":3},"1":{"id":1,"meta":0,"count":1}},"#,
            1,
        );
        check(version, &duplicate)?;
    }
    fs::write(&file, original)?;
    assert_eq!(
        Realm::open(&folder, "Harbor", None)?.explorers[&id]
            .gear
            .levels,
        12
    );
    Ok(())
}

#[test]
fn only_legacy_bows_get_the_old_final_use_on_restore() -> Result<()> {
    use rustcraft_survival::Stack;
    for tag in [0u64, 1 << 58, 1 << 19, 1 << 22, 1 << 24, 1 << 25] {
        for wear in [383, 384, 385] {
            let raw = tag | wear;
            let saved = serde_json::json!({"id":261, "count":1, "meta":raw});
            let bytes = postcard::to_allocvec(&(261u16, raw, 1u8))?;
            let valid = wear == 383 || wear == 384 && [0, 1 << 58].contains(&tag);
            let expected = valid.then_some(tag | 383);
            let from_save = serde_json::from_value::<Stack>(saved).ok();
            let from_checkpoint = v2_with_first_slot(&bytes)
                .ok()
                .and_then(|saved| saved.explorers[&[4; 32]].pack.items.belt[0]);
            assert_eq!(from_save.map(|s| s.meta), expected, "{raw}");
            assert_eq!(from_checkpoint, from_save, "{raw}");
            // Live packets have no inclusive-wear compatibility rule.
            assert_eq!(
                postcard::from_bytes::<Stack>(&bytes).ok().map(|s| s.meta),
                (wear == 383).then_some(raw)
            );
        }
    }
    Ok(())
}

#[test]
fn loading_old_binary_gear_preserves_enchantments_on_the_final_use() -> Result<()> {
    use rustcraft_survival::{Stack, wear_tool};
    // Efficiency V and Fortune III use the top part of the saved word. A historical
    // numeric wear value can be inclusive, but it cannot grant a spell.
    let spells = (5_u64 << 52) | (3_u64 << 61);
    for (damage, expected) in [(0, 0), (249, 249), (250, 249)] {
        let bytes = postcard::to_allocvec(&(257u16, spells | damage, 1u8))?;
        let stack = v2_with_first_slot(&bytes)?.explorers[&[4; 32]]
            .pack
            .items
            .belt[0]
            .unwrap();
        assert_eq!(postcard::from_bytes::<Stack>(&bytes).is_ok(), damage < 250);
        assert_eq!(stack.meta, spells | expected);
        assert_eq!(stack.spells().level(32), 5);
        assert_eq!(stack.spells().level(35), 3);
        assert_eq!(
            postcard::to_allocvec(&stack)?,
            postcard::to_allocvec(&(257u16, spells | expected, 1u8))?
        );
        let mut slot = Some(stack);
        wear_tool(&mut slot, (250 - expected) as u16);
        assert!(slot.is_none());
    }
    // The same wear with conflicting armor ranks on a pickaxe is invalid.
    // Neither the worn-item adapter nor the live packet can accept it.
    for damage in [0, 249, 250] {
        let fields = postcard::to_allocvec(&(257u16, (0x3333_u64 << 13) | damage, 1u8))?;
        assert!(v2_with_first_slot(&fields).is_err());
        assert!(postcard::from_bytes::<Stack>(&fields).is_err());
    }
    Ok(())
}

#[test]
fn checkpoints_keep_their_dimension_family_and_edits() -> Result<()> {
    use rustcraft_voxel::{Generator::*, World};
    for (home, nether, end) in [
        (Cages, CagesNether, NaturalEnd),
        (Tall, TallNether, TallEnd),
        (TallWilderness, TallNether, TallEnd),
        (CopperVeins, NetherOres, FurnishedEnd),
        (Trials, NetherOres, FurnishedEnd),
        (CopperVeinsWilderness, NetherOresWilderness, TallEnd),
        (Watersheds, RegionalNether, RegionalEnd),
        (
            WatershedsWilderness,
            RegionalNetherWilderness,
            RegionalEndWilderness,
        ),
        (Void, RegionalNetherWilderness, RegionalEndWilderness),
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
fn checkpoints_reject_mismatched_parked_dimensions() -> Result<()> {
    use rustcraft_voxel::{Generator::*, World};
    for (dim, g) in [
        (Dimension::Nether, NetherOres),
        (Dimension::Nether, NetherOresWilderness),
        (Dimension::End, FurnishedEnd),
        (Dimension::Nether, RegionalNether),
        (Dimension::Nether, RegionalNetherWilderness),
        (Dimension::End, RegionalEnd),
        (Dimension::End, RegionalEndWilderness),
    ] {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("realm");
        let map = root.path().join("home.rcworld");
        World::with_generator(2, Tall).save(&map)?;
        let mut realm = Realm::open(&folder, "2", Some(&map))?;
        realm.layers.get_mut(&dim).unwrap().world = World::with_generator(2, g);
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
        Generator::RegionalNether,
        Generator::RegionalNetherWilderness,
        Generator::RegionalEnd,
        Generator::RegionalEndWilderness,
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
fn pot_designs_survive_reload_in_bags_and_personal_storage() -> Result<()> {
    use rustcraft_survival::Stack;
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
    assert_eq!(reopened.explorers[&bag].pack.items.bag[26], Some(warm));
    assert_eq!(reopened.explorers[&personal].ender_slots()[26], Some(cold));
    Ok(())
}

// Replace one occupied slot in memory only. The v2 reader must consume the
// right number of bytes even for multi-byte tool and enchantment values.
fn v2_with_first_slot(fields: &[u8]) -> Result<Checkpoint> {
    let mut bytes = include_bytes!("../../../tests/fixtures/inhabited-v2.rcnet").to_vec();
    assert_eq!(&bytes[90..94], &[1, 5, 0, 3]);
    bytes.splice(91..94, fields.iter().copied());
    let saved = Checkpoint::decode(&bytes)?;
    assert_eq!((saved.tick, saved.life.time), (88, 23_000));
    Ok(saved)
}

fn v2_belt(id: u16) -> Result<Pack> {
    use rustcraft_survival::{Slot, Stack};
    let owner = [4; 32];
    let mut saved = v2_with_first_slot(&postcard::to_allocvec(&(id, 0u64, 64u8))?)?;
    let pack = &mut saved.explorers.get_mut(&owner).unwrap().pack;
    let stack = |count| Stack { id, meta: 0, count };
    assert_eq!(pack.items.belt[0], Some(stack(64)));
    assert!(stack(64).valid());
    assert!(!stack(65).valid());
    assert!(!stack(0).valid());
    let mut empty = Some(stack(0));
    assert!(!Pack::transfer(&mut empty, &mut pack.items.belt[0], false));
    assert_eq!(empty, Some(stack(0)));
    assert!(pack.click(Slot::Belt(0), true, false, None));
    assert!(pack.click(Slot::Bag(0), false, false, None));

    saved.version = super::VERSION;
    saved.schema = Some(super::Schema::current(BTreeMap::from([(
        Dimension::Overworld,
        [8; 32],
    )]))?);
    let mut restored = Checkpoint::decode(&saved.encode()?)?;
    let pack = restored.explorers.remove(&owner).unwrap().pack;
    assert_eq!(pack.items.belt[0], Some(stack(32)));
    assert_eq!(pack.items.bag[0], Some(stack(32)));
    assert!(pack.cursor.is_none());
    Ok(pack)
}

#[test]
fn v2_technical_stacks_remain_usable_without_becoming_palette_or_mining_rewards() -> Result<()> {
    use rustcraft_survival::{
        Stack, creative, harvest,
        life::{Aim, Command, Explorer, Life},
        placement,
    };
    use rustcraft_voxel::{Generator, World};
    let palette: Vec<_> = creative::search("")
        .map(|(_, s, _)| (s.id, s.meta))
        .collect();
    for (id, portable, soil, placed) in [
        (104, 361, Block::Farmland, Block::PumpkinStem0),
        (105, 362, Block::Farmland, Block::MelonStem0),
        (115, 372, Block::SoulSand, Block::NetherWart),
        (118, 380, Block::Stone, Block::Cauldron),
        (59, 295, Block::Farmland, Block::Wheat0),
        (83, 338, Block::Sand, Block::SugarCane),
        (92, 354, Block::Stone, Block::Cake),
        (62, 61, Block::Stone, Block::Furnace),
    ] {
        assert!(!palette.contains(&(id, 0)));
        assert!(palette.contains(&(portable, 0)));
        let mut actor = Explorer::default();
        actor.pack = v2_belt(id)?;
        let mut world = World::with_generator(47, Generator::Void);
        let mut life = Life::default();
        let cell = [0, 111, 0];
        world.set(0, 110, 0, soil);
        if id == 83 {
            world.set(1, 110, 0, Block::Water);
        }
        if id == 59 {
            world.set(-1, 111, 0, Block::Glowstone);
        }
        let mut aim = Aim {
            feet: [0.5, 110., 3.5],
            direction: [0., 0., -1.],
            slot: 0,
            can_place: false,
            hit: Some(([0, 110, 0], cell)),
        };
        let held = |count| {
            Some(Stack {
                count,
                ..Stack::one(id)
            })
        };
        let denied = life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
        assert_eq!(denied.changed, None, "stack {id}");
        assert_eq!(actor.pack.items.belt[0], held(32));
        assert_eq!(world.get(0, 111, 0), Block::Air);
        aim.can_place = true;
        actor.pack.items.belt[0] = held(0);
        let empty = life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
        assert_eq!(empty.changed, None, "empty stack {id}");
        assert_eq!(world.get(0, 111, 0), Block::Air);
        assert_eq!(actor.pack.items.belt[0], held(0));

        actor.pack.items.belt[0] = held(32);
        let used = life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
        assert_eq!(used.changed, Some(cell), "stack {id}");
        assert_eq!(actor.pack.items.belt[0], held(31));
        assert_eq!(actor.pack.items.bag[0], held(32));
        let actual = world.get(0, 111, 0);
        if id == 62 {
            // A stack carries no fuel. An unopened station has no inventory
            // entry for the periodic lit-state reconciliation to visit.
            assert!(life.furnace_at(cell).is_none());
            for _ in 0..21 {
                life.tick(&mut world, &[]);
            }
            assert_eq!(world.get(0, 111, 0).emission(), 0);
        }
        assert_eq!(actual, placed, "stack {id}");
        assert_eq!(placement::pick(actual), Some(Stack::one(portable)));
        let mined = harvest(actual.launch_id(), 257, false, true).unwrap();
        assert_eq!(mined.drop, (id != 92).then_some(Stack::one(portable)));
    }
    Ok(())
}

mod upgrade;
