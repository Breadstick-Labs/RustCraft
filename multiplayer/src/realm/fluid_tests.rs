//! A depth change must cross the same revision, serialization and save
//! boundaries as a mined block, including at the negative chunk edge.
use super::*;
use rustcraft_survival::Stack;
use rustcraft_voxel::{
    Block::{self, *},
    Column,
};
use std::fs;

const HOST: Id = [37; 32];
const GUEST: Id = [38; 32];

fn receive(r: &Realm, id: Id, seen: &mut Baseline, world: &mut World) -> Result<usize> {
    let frame = r.frame(&id, seen)?;
    let decoded = Frame::from_scene(frame.decode_scene()?).unwrap();
    let mut count = 0;
    for patch in decoded.patches {
        let pos = ChunkPos {
            x: patch.x,
            z: patch.z,
        };
        let cells: Vec<_> = patch
            .cells
            .into_iter()
            .map(|(i, b)| (i, Block::from_state_id(b).unwrap()))
            .collect();
        count += cells.len();
        assert!(world.apply_edits(pos, &cells));
    }
    Ok(count)
}

fn remote(r: &Realm) -> World {
    let world = &r.layers[&Dimension::Overworld].world;
    World::with_generator(world.seed(), world.generator())
}

#[test]
fn the_swimming_pose_reaches_both_views_and_survives_a_low_tunnel_rejoin() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "7", None)?;
    r.join(HOST, "Diver".into(), 2)?;
    r.join(GUEST, "Observer".into(), 2)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 2..=14 {
        layer.world.set(x, 109, 8, Stone);
        for y in 110..=111 {
            for z in 7..=9 {
                let b = if z != 8 || x == 2 || x == 14 {
                    Stone
                } else if (6..=9).contains(&x) && y == 111 {
                    Log
                } else {
                    Water
                };
                layer.world.set(x, y, z, b);
            }
        }
    }
    r.online
        .get_mut(&HOST)
        .unwrap()
        .player
        .relocate([4.5, 110., 8.5]);
    r.online
        .get_mut(&GUEST)
        .unwrap()
        .player
        .relocate([5.5, 112., 7.5]);
    let views = |r: &Realm, swimming, guest_swimming| -> Result<()> {
        let read = |id| -> Result<Frame> {
            let host = r.frame(&id, &mut Baseline::default())?;
            Ok(Frame::from_scene(host.decode_scene()?).unwrap())
        };
        let diver = read(HOST)?;
        let observer = read(GUEST)?;
        assert_eq!(diver.player.swimming, swimming);
        assert_eq!(observer.peers[0].feet, diver.player.feet);
        assert_eq!(observer.peers[0].gesture.swimming, swimming);
        assert_eq!(observer.player.swimming, guest_swimming);
        assert_eq!(diver.peers[0].gesture.swimming, guest_swimming);
        Ok(())
    };
    views(&r, false, false)?;
    let forward = Input {
        yaw: std::f32::consts::FRAC_PI_2,
        movement: [0, 1],
        sprint: true,
        ..Input::default()
    };
    for _ in 0..15 {
        r.input(&HOST, forward)?;
        r.step();
    }
    r.input(&HOST, Input::default())?;
    r.step();
    views(&r, true, false)?;
    let feet = r.online[&HOST].player.feet;
    assert!((6.5..9.).contains(&feet[0]));
    assert_eq!(r.explorers[&HOST].vitals.air, 284);
    r.checkpoint().write()?;
    drop(r);

    let mut r = Realm::open(dir.path(), "ignored", None)?;
    let (hello, _) = r.join(HOST, "Diver".into(), 2)?;
    let hello: Arrival = postcard::from_bytes(&postcard::to_allocvec(&hello)?)?;
    assert_eq!(hello.player.feet, feet);
    assert!(hello.player.swimming);
    r.join(GUEST, "Observer".into(), 2)?;
    views(&r, true, false)?;
    // A visitor must fit at the diver's feet, including on the first
    // frame before the visitor has sent any movement.
    r.teleport_to(GUEST, HOST)?;
    assert_eq!(r.online[&GUEST].player.feet, feet);
    views(&r, true, true)?;
    for _ in 0..28 {
        for id in [HOST, GUEST] {
            r.input(
                &id,
                Input {
                    sprint: false,
                    ..forward
                },
            )?;
        }
        r.step();
    }
    assert!(r.online[&HOST].player.feet[0] > 10.3);
    assert!(r.online[&GUEST].player.feet[0] > 10.3);
    views(&r, false, false)?;
    // In open water the visitor has room to stand even if the target
    // has resumed a stroke.
    r.input(&HOST, forward)?;
    r.step();
    r.teleport_to(GUEST, HOST)?;
    views(&r, true, false)
}

#[test]
fn depth_changes_reach_a_guest_an_initial_view_and_a_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "7", None)?;
    r.join(HOST, "Miner".into(), 2)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in -2..=2 {
        for z in -2..=2 {
            layer.world.install(
                ChunkPos { x, z },
                Column::empty_for(layer.world.generator()),
            );
        }
    }
    let channels = [(0, 0), (7, 4)];
    for (mid, z) in channels {
        for x in mid - 2..=mid + 2 {
            layer.world.set(x, 109, z, Stone);
            for side in [z - 1, z + 1] {
                layer.world.set(x, 110, side, Stone);
            }
        }
        for x in [mid - 3, mid + 3] {
            layer.world.set(x, 110, z, Stone);
        }
        for x in [mid - 2, mid + 2] {
            assert!(layer.life.change(&mut layer.world, [x, 110, z], Lava));
        }
    }
    let feet = [0.5, 111., 4.5];
    layer.world.set(0, 110, 4, Stone);
    r.online.get_mut(&HOST).unwrap().player.relocate(feet);
    for _ in 0..120 {
        r.step();
    }
    let mut client = remote(&r);
    let mut seen = Baseline::default();
    assert!(receive(&r, HOST, &mut seen, &mut client)? > 16);
    assert_eq!(receive(&r, HOST, &mut seen, &mut client)?, 0);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for (mid, z) in channels {
        let b = client.edited_block([mid - 1, 110, z]).unwrap();
        assert_eq!(b, LavaFlow2);
        assert_eq!(b.fluid().unwrap().amount(), 6);
        assert!(layer.life.change(&mut layer.world, [mid - 2, 110, z], Air));
    }
    for _ in 0..30 {
        r.step();
    }
    assert_eq!(receive(&r, HOST, &mut seen, &mut client)?, 4);
    let check = |view: &World| {
        for (mid, z) in channels {
            let b = view.edited_block([mid - 1, 110, z]).unwrap();
            assert_eq!(b, LavaFlow6);
            assert_eq!(b.fluid().unwrap().amount(), 2);
            assert_eq!(view.edited_block([mid - 2, 110, z]), Some(Air));
        }
    };
    check(&client);
    r.join(GUEST, "Guest".into(), 2)?;
    r.online.get_mut(&GUEST).unwrap().player.relocate(feet);
    let mut late = remote(&r);
    receive(&r, GUEST, &mut Baseline::default(), &mut late)?;
    check(&late);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "ignored", None)?;
    r.join(GUEST, "Guest".into(), 2)?;
    let mut resumed = remote(&r);
    let mut cursor = Baseline::default();
    receive(&r, GUEST, &mut cursor, &mut resumed)?;
    check(&resumed);

    // The last removal must send an explicit air state even when it
    // restores the generated cell. Omitting it leaves a guest glowing.
    let mut original = remote(&r);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for (mid, z) in channels {
        assert_eq!(original.get(mid - 1, 110, z), Air);
        assert_eq!(resumed.get(mid - 1, 110, z), LavaFlow6);
        assert!(layer.life.change(&mut layer.world, [mid + 2, 110, z], Air));
    }
    for _ in 0..180 {
        r.step();
    }
    assert!(receive(&r, GUEST, &mut cursor, &mut resumed)? >= 8);
    assert_eq!(receive(&r, GUEST, &mut cursor, &mut resumed)?, 0);
    for (mid, z) in channels {
        for x in mid - 2..=mid + 2 {
            let p = [x, 110, z];
            assert_eq!(resumed.loaded_block(p), Some(Air));
            assert_eq!(resumed.edited_block(p), Some(Air));
        }
    }
    Ok(())
}

#[test]
fn interrupted_upgrade_preserves_the_old_index_and_all_saved_levels() -> Result<()> {
    use serde_json::json;
    let dir = tempfile::tempdir()?;
    let folder = dir.path();
    let mut r = Realm::open(folder, "64", None)?;
    r.join(HOST, "Miner".into(), 1)?;
    let stack = Some(Stack::one(325));
    r.explorers.get_mut(&HOST).unwrap().pack.items.belt[0] = stack;
    r.online
        .get_mut(&HOST)
        .unwrap()
        .player
        .relocate([0.5, 111., 4.5]);
    let p = [-1, 110, 0];
    let q = [16, 110, 0];
    for (dim, layer) in &mut r.layers {
        layer.world.set(-1, 110, 0, FlowingLava);
        layer.world.set(16, 110, 0, FlowingLava);
        layer.world.set(1, 110, 0, WetSlab);
        layer.world.set(2, 110, 0, Glass);
        let mut env = serde_json::to_value(&layer.life.environment)?;
        let delay = if *dim == Dimension::Nether { 10 } else { 30 };
        env["flow"] = json!([[p, 6], [q, 8]]);
        env["lava"] = json!([[delay, p], [delay, q]]);
        env["water"] = json!([[5, [1, 110, 0]]]);
        layer.life.environment = serde_json::from_value(env)?;
    }
    let seed = r.layers[&Dimension::Overworld].world.seed();
    r.checkpoint().write()?;
    drop(r);
    let index = fs::read(folder.join("level.rcnet"))?;
    let original = fs::read(folder.join("level-a.rcvox"))?;
    let read = || -> Result<Realm> {
        let mut r = Realm::open(folder, "ignored", None)?;
        for (dim, layer) in &r.layers {
            assert_eq!(layer.world.seed(), seed);
            assert_eq!(layer.world.edited_block(p), Some(LavaFlow6));
            assert_eq!(layer.world.edited_block(q), Some(FallingLava));
            assert_eq!(layer.world.edited_block([1, 110, 0]), Some(WetSlab));
            assert_eq!(layer.world.edited_block([2, 110, 0]), Some(Glass));
            let env = serde_json::to_value(&layer.life.environment)?;
            let delay = if *dim == Dimension::Nether { 10 } else { 30 };
            assert_eq!(env["lava"], json!([[delay, p], [delay, q]]));
            assert_eq!(env["water"], json!([[5, [1, 110, 0]]]));
            assert_eq!(env["flow"], json!([]));
        }
        r.join(HOST, "Miner".into(), 1)?;
        assert_eq!(r.explorers[&HOST].pack.items.belt[0], stack);
        let mut view = remote(&r);
        receive(&r, HOST, &mut Baseline::default(), &mut view)?;
        assert_eq!(view.edited_block(p), Some(LavaFlow6));
        assert_eq!(view.edited_block(q), Some(FallingLava));
        Ok(r)
    };
    let r = read()?;
    // Force an I/O failure on the last of the three new snapshots.
    let blocked = folder.join("end-a.rcvox");
    fs::create_dir(&blocked)?;
    assert!(r.checkpoint().write().is_err());
    drop(r);
    assert_eq!(fs::read(folder.join("level.rcnet"))?, index);
    assert_eq!(fs::read(folder.join("level-a.rcvox"))?, original);
    fs::remove_dir(&blocked)?;
    read()?.checkpoint().write()?;
    assert_ne!(fs::read(folder.join("level.rcnet"))?, index);
    assert_eq!(fs::read(folder.join("level-a.rcvox"))?, original);
    read()?;
    Ok(())
}

#[test]
fn reconnecting_during_cooling_keeps_the_deadline_and_never_saves_the_impact() -> Result<()> {
    use rustcraft_voxel::machines::DeviceSound;
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    let join = |r: &mut Realm| -> Result<()> {
        for (id, name, x) in [(HOST, "Builder", 1.5), (GUEST, "Guest", -2.5)] {
            r.join(id, name.into(), 2)?;
            r.online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([x, 111., 2.5]);
        }
        Ok(())
    };
    join(&mut r)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in -3..=2 {
        for z in -1..=3 {
            for y in 109..=111 {
                layer
                    .world
                    .set(x, y, z, if y == 111 && z > 0 { Air } else { Stone });
            }
        }
    }
    let wet = [-1, 110, 0];
    assert!(layer.life.change(&mut layer.world, wet, Water));
    assert!(layer.life.change(&mut layer.world, [-1, 111, 0], Lava));
    for _ in 0..29 {
        r.step();
    }
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "ignored", None)?;
    join(&mut r)?;
    let mut seen = Baseline::default();
    let mut w = remote(&r);
    receive(&r, GUEST, &mut seen, &mut w)?;
    assert_eq!(w.edited_block(wet), Some(Water));
    r.step();
    receive(&r, GUEST, &mut seen, &mut w)?;
    assert_eq!(w.edited_block(wet), Some(Stone));
    for id in [GUEST, HOST] {
        let frame = r.frame(&id, &mut Baseline::default())?;
        let effects = Frame::from_scene(frame.decode_scene()?).unwrap().devices;
        assert_eq!(effects.len(), 1);
        assert_eq!(effects[0].at, wet);
        assert_eq!(effects[0].sound, DeviceSound::CoolLava);
        assert_eq!(effects[0].tick, frame.simulation_clock);
    }
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "ignored", None)?;
    join(&mut r)?;
    assert_eq!(
        r.layers[&Dimension::Overworld].world.edited_block(wet),
        Some(Stone)
    );
    assert!(
        r.frame(&GUEST, &mut Baseline::default())?
            .devices
            .is_empty()
    );
    r.step();
    assert!(
        r.frame(&GUEST, &mut Baseline::default())?
            .devices
            .is_empty()
    );
    Ok(())
}

#[test]
fn source_and_fire_overrides_persist_across_dimensions_and_partial_configuration() -> Result<()> {
    use crate::RuleOptions;
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "64", None)?;
    realm.configure(RuleOptions {
        water_source_conversion: Some(false),
        lava_source_conversion: Some(true),
        fire_spread: Some(false),
        ..Default::default()
    });
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "ignored", None)?;
    for layer in realm.layers.values() {
        let rules = layer.life.rules;
        assert!(!rules.water_source_conversion && rules.lava_source_conversion);
        assert!(!rules.fire_spread);
    }
    realm.configure(RuleOptions {
        fire_spread: Some(true),
        ..Default::default()
    });
    for layer in realm.layers.values() {
        let rules = layer.life.rules;
        assert!(!rules.water_source_conversion && rules.lava_source_conversion);
        assert!(rules.fire_spread);
    }
    Ok(())
}
