//! Apiary terrain, bee ownership and multiplayer frames.
use super::*;
use rustcraft_survival::{
    Stack,
    life::{Body, Creature},
};
use rustcraft_voxel::{Block, Generator};

#[test]
fn fresh_terrain_has_apiaries_with_or_without_structures() -> Result<()> {
    assert_eq!(postcard::to_allocvec(&Creature::GlowSquid)?, [26]);
    assert_eq!(postcard::to_allocvec(&Creature::Bee)?, [27]);
    for (structures, expected) in [(true, Generator::CURRENT), (false, Generator::WILDERNESS)] {
        let root = tempfile::tempdir()?;
        let mut r =
            Realm::open_with_rules(root.path(), "3905553", None, Default::default(), structures)?;
        let id = [82; 32];
        let (arrival, _) = r.join(id, "Keeper".into(), 2)?;
        assert_eq!(arrival.generator, expected);
        assert!(arrival.generator.has_apiaries());
    }
    Ok(())
}

#[test]
fn apiary_all_poses_and_cages_reach_the_client_patch() -> Result<()> {
    let root = tempfile::tempdir()?;
    let p = super::coral_tests::previous_landscape(root.path(), 117)?;
    let mut r = Realm::open(root.path(), "117", Some(&p))?;
    let id = [156; 32];
    r.join(id, "Gardener".into(), 2)?;
    r.online.get_mut(&id).unwrap().relocate([8.5, 116., 8.5]);
    let blocks: Vec<_> = Block::ALL
        .iter()
        .copied()
        .filter(|b| b.bee_home() || *b == Block::BeeSpawner)
        .collect();
    assert_eq!(blocks.len(), 49);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for (i, b) in blocks.iter().copied().enumerate() {
        layer.world.set((i % 16) as i32, 114, (i / 16) as i32, b);
    }
    layer.revision += 1;
    layer.revisions.insert(ChunkPos::at(0, 0), layer.revision);
    let frame = r.frame(&id, &mut Baseline::default())?;
    let patch = frame.patches.iter().find(|p| p.x == 0 && p.z == 0).unwrap();
    for (i, b) in blocks.into_iter().enumerate() {
        assert!(
            patch
                .cells
                .contains(&((114 * 256 + i) as u32, b.state_id())),
            "{b:?}"
        );
    }
    Ok(())
}

#[test]
fn bee_attachments_round_trip_and_forged_hives_are_rejected() -> Result<()> {
    let root = tempfile::tempdir()?;
    let p = super::coral_tests::previous_landscape(root.path(), 49)?;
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
    let mut f = r.frame(&id, &mut Baseline::default())?;
    f.courting.push(bee);
    f.elixirs.creatures.push((
        bee,
        rustcraft_survival::life::Status {
            glowing: true,
            ..Default::default()
        },
    ));
    let f = super::hopper_tests::decode(&f)?.unwrap();
    assert_eq!(f.entities.iter().filter(|e| e.bee()).count(), 2);
    for id in [236, 603] {
        assert!(
            f.entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(s) if s.id == id))
        );
    }
    assert!(
        f.entities
            .iter()
            .any(|e| matches!(e.body, Body::Creature(Creature::Cow)))
    );
    assert!(f.courting.contains(&bee));
    assert!(f.elixirs.creature(bee).glowing);
    let forged = Stack {
        meta: (1 << 7) | (1 << 3),
        ..Stack::one(236)
    };
    let bad_level = Stack {
        meta: 7,
        ..Stack::one(237)
    };
    assert!(r.give(id, forged).is_err());
    assert!(r.give(id, bad_level).is_err());
    r.give(id, Stack::one(236))?;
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
    let p @ [x, y, z] = [-118, 102, 162];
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
fn apiary_sounds_round_trip_and_reject_invalid_tags() -> Result<()> {
    use rustcraft_voxel::{
        CopperSound,
        machines::{ApiarySound, DeviceSound},
    };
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
        assert_eq!(postcard::from_bytes::<DeviceSound>(&[25, i as u8])?, cue);
        assert!(cue.volume() > 0.);
    }
    assert!(postcard::from_bytes::<DeviceSound>(&[25, 255, 1]).is_err());
    Ok(())
}

#[test]
fn two_keepers_see_the_same_natural_colony_after_an_occupied_restart() -> Result<()> {
    let root = tempfile::tempdir()?;
    let home = [-118, 102, 162];
    let [x, y, z] = home;
    let keepers = [([91; 32], "Keeper"), ([92; 32], "Visitor")];
    let join = |r: &mut Realm| -> Result<()> {
        for (id, name) in keepers {
            r.join(id, name.into(), 2)?;
            r.online
                .get_mut(&id)
                .unwrap()
                .relocate([-115.5, 101., 165.5]);
        }
        Ok(())
    };
    let mut r = Realm::open(root.path(), "3905553", None)?;
    join(&mut r)?;
    let dim = Dimension::Overworld;
    let layer = r.layers.get_mut(&dim).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    layer.life.set_world_time(18000);
    assert_eq!(layer.world.get(x, y, z), Block::BeeNestSouth);
    layer.world.set(x + 2, y - 2, z + 3, Block::Stone);
    for dy in -1..=1 {
        layer.world.set(x + 2, y + dy, z + 3, Block::Air);
    }
    layer.world.set(x, y, z + 1, Block::Air);
    for _ in 0..603 {
        r.step();
    }
    assert_eq!(r.layers[&dim].life.bee_count(home), 3);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(root.path(), "0", None)?;
    join(&mut r)?;
    let layer = r.layers.get_mut(&dim).unwrap();
    assert_eq!(layer.life.bee_count(home), 3);
    assert_eq!(layer.world.get(x, y, z), Block::BeeNestSouth);
    layer.life.set_world_time(1000);
    r.step();
    assert_eq!(r.layers[&dim].life.bee_count(home), 0);
    let mut previous = None;
    for (id, _) in keepers {
        let frame = r.frame(&id, &mut Baseline::default())?;
        let frame = super::hopper_tests::decode(&frame)?.unwrap();
        let occupants: std::collections::BTreeSet<_> = frame
            .entities
            .iter()
            .filter(|e| e.bee())
            .map(|e| {
                let b = e.form.bee();
                (e.id, (b.angry, b.foraging, b.nectar, b.spent), e.health)
            })
            .collect();
        assert_eq!(occupants.len(), 3);
        if let Some(first) = previous.replace(occupants.clone()) {
            assert_eq!(first, occupants);
        }
    }
    Ok(())
}
