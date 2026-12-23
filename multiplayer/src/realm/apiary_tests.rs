//! Fresh terrain needs the new generator. Earlier worlds still admit
//! the preceding client, using its existing packet shape and capabilities.
use super::*;
use crate::{APIARY_PROTOCOL, COPPER_PROTOCOL, Patch};
use rustcraft_survival::{
    ItemSet, Stack,
    life::{Body, Creature},
};
use rustcraft_voxel::{Block, Generator};

pub(super) fn old_world(path: &std::path::Path, seed: u64) -> Result<std::path::PathBuf> {
    let p = path.join("prior.rcworld");
    World::with_generator(seed, Generator::LushCaves).save(&p)?;
    Ok(p)
}

#[test]
fn apiary_fresh_terrain_negotiates_without_changing_the_historical_prefix() -> Result<()> {
    assert_eq!(APIARY_PROTOCOL, COPPER_PROTOCOL | (1 << 9));
    assert_eq!(
        crate::previous_protocol(APIARY_PROTOCOL),
        Some(COPPER_PROTOCOL)
    );
    assert_eq!(crate::wire::item_set(COPPER_PROTOCOL), ItemSet::Copper);
    assert_eq!(crate::wire::item_set(APIARY_PROTOCOL), ItemSet::Chest);
    assert_eq!(postcard::to_allocvec(&Creature::GlowSquid)?, [26]);
    assert_eq!(postcard::to_allocvec(&Creature::Bee)?, [27]);
    for (structures, expected) in [(true, Generator::CURRENT), (false, Generator::WILDERNESS)] {
        let root = tempfile::tempdir()?;
        let mut r =
            Realm::open_with_rules(root.path(), "3905553", None, Default::default(), structures)?;
        let id = [82; 32];
        let (arrival, _) = r.join(id, "Keeper".into(), 2)?;
        assert_eq!(arrival.generator, expected);
        r.check_terrain(crate::TRIAL_PROTOCOL)?;
        assert_eq!(r.check_terrain(crate::VEIN_PROTOCOL).is_err(), structures);
        r.check_terrain(crate::wire::AGENT_PROTOCOL)?;
        assert!(r.check_terrain(crate::BLOCK_PROTOCOL).is_err());
        assert!(r.check_terrain(crate::HEIGHT_PROTOCOL).is_err());
        assert!(r.check_terrain(crate::CAGE_PROTOCOL).is_err());
        assert!(r.check_terrain(crate::NATURAL_PROTOCOL).is_err());
        assert!(r.check_terrain(crate::LANDMARK_PROTOCOL).is_err());
        assert!(r.check_terrain(crate::CHEST_PROTOCOL).is_err());
        assert!(r.check_terrain(APIARY_PROTOCOL).is_err());
        assert!(
            r.check_legacy(&id, ItemSet::Copper)
                .unwrap_err()
                .to_string()
                .contains("bee nest terrain")
        );
        r.check_legacy(&id, ItemSet::Current)?;
    }
    Ok(())
}

#[test]
fn natural_saves_admit_both_generations_of_clients() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("natural.rcvox");
    World::with_generator(64, Generator::Natural).save(&path)?;
    let realm = Realm::open(root.path(), "64", Some(&path))?;
    realm.check_terrain(crate::TRIAL_PROTOCOL)?;
    realm.check_terrain(crate::VEIN_PROTOCOL)?;
    realm.check_terrain(crate::BLOCK_PROTOCOL)?;
    realm.check_terrain(crate::NATURAL_PROTOCOL)?;
    realm.check_terrain(crate::CAGE_PROTOCOL)?;
    realm.check_terrain(crate::HEIGHT_PROTOCOL)?;
    assert!(realm.check_terrain(crate::LANDMARK_PROTOCOL).is_err());
    Ok(())
}

#[test]
fn apiary_all_poses_and_cages_are_read_only_to_the_copper_reader() -> Result<()> {
    let root = tempfile::tempdir()?;
    let p = old_world(root.path(), 117)?;
    let mut r = Realm::open(root.path(), "117", Some(&p))?;
    let id = [156; 32];
    r.join(id, "Gardener".into(), 2)?;
    r.check_legacy(&id, ItemSet::Copper)?;
    let at = [-1, 114, 16];
    let face = [-1, 114, 15];
    let aim = Aim {
        feet: [-0.5, 113., 13.],
        slot: 0,
        hit: Some((at, face)),
        direction: [0., 0., 1.],
        can_place: true,
    };
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(359));
    let mut w = World::with_generator(117, Generator::LushCaves);
    let life = Life::default();
    let mut count = 0;
    for &block in Block::ALL
        .iter()
        .filter(|b| b.bee_home() || **b == Block::BeeSpawner)
    {
        count += 1;
        w.set(at[0], at[1], at[2], block);
        for protocol in [COPPER_PROTOCOL, APIARY_PROTOCOL] {
            let set = crate::wire::item_set(protocol);
            let show = set.supports_apiary();
            actor.item_set = set;
            for cmd in [
                Command::Attack,
                Command::Use,
                Command::RepeatUse,
                Command::PickBlock,
            ] {
                let (mine, op) = legacy::action(&life, &actor, &w, &aim, true, Some(cmd));
                assert_eq!((mine, op.is_some()), (show, show), "{block:?}");
            }
            let reverse = Aim {
                hit: Some((face, at)),
                ..aim
            };
            assert_eq!(
                legacy::action(&life, &actor, &w, &reverse, false, Some(Command::Use))
                    .1
                    .is_some(),
                show
            );
            let mut frame = r
                .frame(&id, &mut Baseline::default())?
                .with_protocol(protocol);
            frame.patches = vec![Patch {
                x: -1,
                z: 1,
                cells: vec![(0, block.state_id())],
            }];
            frame.placement = Some((1, block.state_id()));
            let mut warned = false;
            frame.legacy_view(set, &mut warned);
            let seen = if show {
                block
            } else if block == Block::BeeSpawner {
                Block::Spawner
            } else {
                Block::Planks
            };
            assert_eq!(frame.patches[0].cells[0].1, seen.state_id());
            assert_eq!(frame.placement.is_some(), show);
            assert_eq!(warned, !show);
        }
    }
    assert_eq!(count, 49);
    Ok(())
}

#[test]
fn apiary_previous_reader_never_receives_a_bee_or_its_private_attachments() -> Result<()> {
    let root = tempfile::tempdir()?;
    let p = old_world(root.path(), 49)?;
    let mut r = Realm::open(root.path(), "49", Some(&p))?;
    let id = [95; 32];
    r.join(id, "Mason".into(), 2)?;
    let feet = [2.5, 111., 5.5];
    r.online.get_mut(&id).unwrap().relocate(feet);
    let life = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.entity(feet, Body::Creature(Creature::Bee), 10);
    life.entity(feet, Body::Young(Creature::Bee), 10);
    life.entity(feet, Body::Creature(Creature::Cow), 10);
    life.entity(feet, Body::Drop(Stack::one(236)), 1);
    life.entity(feet, Body::Drop(Stack::one(603)), 1);
    let bee = life.entities[0].id;
    for protocol in [APIARY_PROTOCOL, COPPER_PROTOCOL] {
        let items = crate::wire::item_set(protocol);
        let show = items.supports_apiary();
        r.set_item_set(id, items);
        let mut f = r
            .frame(&id, &mut Baseline::default())?
            .with_protocol(protocol);
        f.courting.push(bee);
        f.elixirs.creatures.push((
            bee,
            rustcraft_survival::life::Status {
                glowing: true,
                ..Default::default()
            },
        ));
        f.legacy_view(items, &mut false);
        assert_eq!(
            f.entities.iter().filter(|e| e.bee()).count(),
            if show { 2 } else { 0 }
        );
        assert_eq!(
            f.entities
                .iter()
                .any(|e| matches!(e.body,Body::Drop(s) if s.id==236)),
            show
        );
        assert!(
            f.entities
                .iter()
                .any(|e| matches!(e.body,Body::Drop(s) if s.id==603))
        );
        assert!(
            f.entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Creature::Cow)))
        );
        assert_eq!(f.courting.contains(&bee), show);
        assert_eq!(f.elixirs.creatures.iter().any(|(id, _)| *id == bee), show);
        assert!(super::hopper_tests::decode(&f)?.is_some());
    }
    let forged = Stack {
        meta: (1 << 7) | (1 << 3),
        ..Stack::one(236)
    };
    let bad_level = Stack {
        meta: 7,
        ..Stack::one(237)
    };
    for tier in [ItemSet::Copper, ItemSet::Current] {
        r.set_item_set(id, tier);
        assert!(r.give(id, forged).is_err());
        assert!(r.give(id, bad_level).is_err());
        assert_eq!(r.give(id, Stack::one(236)).is_ok(), tier.supports_apiary());
    }
    Ok(())
}

#[test]
fn apiary_cross_layer_teleport_and_offline_owner_survive_an_aborted_duplicate_save() -> Result<()> {
    let root = tempfile::tempdir()?;
    let id = [91; 32];
    let buddy = [92; 32];
    let mut r = Realm::open(root.path(), "3905553", None)?;
    let (welcome, _) = r.join(id, "Keeper".into(), 2)?;
    assert_eq!(welcome.seed, 3905553);
    r.join(buddy, "Smith".into(), 2)?;
    let p @ [x, y, z] = [-1730, 78, 704];
    let aim = Aim {
        feet: [x as f32 + 0.5, y as f32 - 1., z as f32 + 3.],
        slot: 0,
        hit: Some((p, [x, y, z + 1])),
        direction: [0., 0., -1.],
        can_place: true,
    };
    let held = {
        let actor = r.explorers.get_mut(&id).unwrap();
        actor.mode = rustcraft_survival::progress::Mode::Creative;
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        assert_eq!(layer.world.get(x, y, z), Block::BeeNestSouth);
        assert_eq!(
            layer
                .life
                .act(&mut layer.world, actor, aim, true, None)
                .changed,
            Some(p)
        );
        let Body::Drop(stack) = layer.life.entities.pop().unwrap().body else {
            panic!()
        };
        assert_eq!(stack.hive_bees(), Some(3));
        actor.pack.items.bag[26] = Some(stack);
        stack
    };
    r.explorers
        .get_mut(&buddy)
        .unwrap()
        .journey
        .teleported(Dimension::Nether);
    r.teleport_to(id, buddy)?;
    assert_eq!(r.explorers[&id].journey.dimension, Dimension::Nether);
    r.leave(&id);
    r.checkpoint().write()?;
    r.explorers.get_mut(&buddy).unwrap().pack.items.belt[0] = Some(held);
    assert!(
        r.checkpoint()
            .write()
            .unwrap_err()
            .to_string()
            .contains("bee home custody")
    );
    drop(r);
    let mut restored = Realm::open(root.path(), "0", None)?;
    assert_eq!(restored.explorers[&id].journey.dimension, Dimension::Nether);
    assert_eq!(restored.explorers[&id].pack.items.bag[26], Some(held));
    assert_ne!(restored.explorers[&buddy].pack.items.belt[0], Some(held));
    restored.join(id, "Keeper".into(), 2)?;
    restored.join(buddy, "Smith".into(), 2)?;
    restored
        .explorers
        .get_mut(&buddy)
        .unwrap()
        .journey
        .teleported(Dimension::Overworld);
    restored.teleport_to(id, buddy)?;
    restored.checkpoint().write()?;
    Ok(())
}

#[test]
fn apiary_sounds_and_invalid_appearances_stay_out_of_all_older_frames() -> Result<()> {
    use rustcraft_voxel::{
        CopperSound,
        machines::{ApiarySound, DeviceEvent, DeviceSound},
    };
    let root = tempfile::tempdir()?;
    let p = old_world(root.path(), 52)?;
    let mut r = Realm::open(root.path(), "52", Some(&p))?;
    let id = [109; 32];
    r.join(id, "Orchard".into(), 2)?;
    let at = [0.5, 113., 6.5];
    r.online.get_mut(&id).unwrap().relocate(at);
    let life = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.entity(at, Body::Young(Creature::Bee), 10);
    life.entity(at, Body::Creature(Creature::Bee), 10);
    life.entity(at, Body::Creature(Creature::Cow), 10);
    let taps = [
        ApiarySound::Enter,
        ApiarySound::Exit,
        ApiarySound::Shear,
        ApiarySound::Work,
        ApiarySound::Drip,
    ];
    let click = DeviceSound::Lever(true);
    let copper = DeviceSound::CopperFall(CopperSound::Copper);
    assert_eq!(postcard::to_allocvec(&click)?, [0, 1]);
    assert_eq!(postcard::to_allocvec(&DeviceSound::CoralFall(true))?[0], 22);
    assert_eq!(postcard::to_allocvec(&copper)?[0], 23);
    assert_eq!(
        postcard::to_allocvec(&DeviceSound::CopperHinge {
            hatch: true,
            open: false
        })?[0],
        24
    );
    for (i, v) in taps.into_iter().enumerate() {
        let cue = DeviceSound::Apiary(v);
        assert_eq!(postcard::to_allocvec(&cue)?, [25, i as u8]);
        assert_eq!(cue.legacy(), None);
        assert!(cue.volume() > 0.);
    }
    assert!(postcard::from_bytes::<DeviceSound>(&[25, 255, 1]).is_err());
    for protocol in std::iter::successors(Some(APIARY_PROTOCOL), |&tier| {
        crate::previous_protocol(tier)
    }) {
        let items = crate::wire::item_set(protocol);
        let show = items.supports_apiary();
        let mut f = r
            .frame(&id, &mut Baseline::default())?
            .with_protocol(protocol);
        for e in &mut f.entities {
            if e.bee() {
                e.fleece = 255;
            }
        }
        f.devices = taps
            .into_iter()
            .map(DeviceSound::Apiary)
            .chain([click, copper])
            .map(|sound| DeviceEvent {
                at: [0, 113, 6],
                sound,
                tick: 19,
            })
            .collect();
        f.legacy_view(items, &mut false);
        assert_eq!(
            f.entities.iter().filter(|e| e.bee()).count(),
            if show { 2 } else { 0 }
        );
        assert!(
            f.entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Creature::Cow)))
        );
        assert_eq!(
            f.devices
                .iter()
                .filter(|e| matches!(e.sound, DeviceSound::Apiary(_)))
                .count(),
            if show { 5 } else { 0 }
        );
        assert_eq!(f.devices.iter().filter(|e| e.sound == click).count(), 1);
        assert_eq!(
            f.devices.iter().any(|e| e.sound == copper),
            items.supports_copper()
        );
    }
    Ok(())
}
