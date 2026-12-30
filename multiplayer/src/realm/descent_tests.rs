//! Replay physical inputs through the host, on both sides of a midair save.
use super::{Baseline, Dimension, Frame, Id, Input, Realm};
use anyhow::Result;
use rustcraft_voxel::Block;

const A: Id = [42; 32];

fn fall(reload: bool) -> Result<Vec<([f32; 3], u8)>> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "77", None)?;
    realm.join(A, "Traveler".into(), 1)?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for y in 111..=125 {
        layer.world.set(8, y, 8, Block::Air);
    }
    layer.world.set(8, 109, 8, Block::Stone);
    layer.world.set(8, 110, 8, Block::SnowLayer2);
    let mut predicted = realm.online[&A].player;
    predicted.relocate([8.5, 120.125, 8.5]);
    realm.online.get_mut(&A).unwrap().player = predicted;
    realm.explorers.get_mut(&A).unwrap().vitals.food = 10;
    let mut frames = vec![];
    for step in 1..=36 {
        let controls = Input::default();
        let wire = postcard::to_allocvec(&controls)?;
        realm.input(&A, postcard::from_bytes(&wire)?)?;
        let world = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
        controls.step_player(world, &mut predicted, &realm.explorers[&A]);
        realm.step();
        let host = realm.frame(&A, &mut Baseline::default())?;
        let frame: Frame = postcard::from_bytes(&postcard::to_allocvec(&host)?)?;
        assert_eq!(frame.player.feet, predicted.feet);
        let p = host.player;
        // Checkpoint-only fields must consume zero bytes in positional frames.
        assert_eq!(
            postcard::to_allocvec(&p)?,
            postcard::to_allocvec(&(p.feet, p.yaw, p.pitch, p.slot))?
        );
        assert!(serde_json::to_value(&frame.explorer)?["last_height"].is_null());
        let hp = frame.explorer.vitals.health;
        if predicted.grounded() {
            assert_eq!(predicted.feet[1], 110.125);
            assert_eq!(hp, 13);
        } else {
            assert_eq!(hp, 20);
        }
        frames.push((frame.player.feet, hp));
        if reload && step == 10 {
            assert_eq!(
                serde_json::to_value(&host.explorer)?["last_height"],
                120.125
            );
            realm.checkpoint().write()?;
            drop(realm);
            realm = Realm::open(dir.path(), "ignored", None)?;
            realm.join(A, "Traveler".into(), 1)?;
        }
    }
    assert!(predicted.grounded());
    Ok(frames)
}

#[test]
fn checkpoints_keep_the_fall_and_frames_agree_with_the_input_replay() -> Result<()> {
    assert_eq!(fall(false)?, fall(true)?);
    Ok(())
}

#[test]
fn a_lethal_fall_requires_a_connected_attacker_even_across_dimensions() -> Result<()> {
    use rustcraft_survival::progress::Goal;
    let attacker = [43; 32];
    for presence in [None, Some(Dimension::Overworld), Some(Dimension::Nether)] {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "77", None)?;
        realm.join(A, "Traveler".into(), 2)?;
        realm.join(attacker, "Rival".into(), 2)?;
        let owner = realm.explorers[&attacker].owner;
        let feet = [8.5, 120., 8.5];
        realm.online.get_mut(&A).unwrap().player.relocate(feet);
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = false;
        for y in 110..=125 {
            layer.world.set(8, y, 8, Block::Air);
        }
        layer.world.set(8, 109, 8, Block::Stone);
        let victim = realm.explorers.get_mut(&A).unwrap();
        victim.vitals.food = 10;
        assert!(
            layer
                .life
                .hit_player_from(victim, feet, 15, false, Some(owner))
        );
        realm.step();
        assert!(!realm.explorers[&A].journal.has(Goal::Adventure));
        if let Some(dim) = presence {
            realm
                .explorers
                .get_mut(&attacker)
                .unwrap()
                .journey
                .dimension = dim;
        } else {
            realm.leave(&attacker);
        }
        for _ in 0..36 {
            realm.step();
            if realm.explorers[&A].vitals.health == 0 {
                break;
            }
        }
        assert_eq!(realm.explorers[&A].vitals.health, 0);
        for id in [A, attacker] {
            assert_eq!(
                realm.explorers[&id].journal.has(Goal::Adventure),
                presence.is_some(),
                "{presence:?}, {id:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn levitation_predicts_from_the_wire_across_a_midair_rejoin() -> Result<()> {
    use rustcraft_survival::alchemy::Effect;
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "77", None)?;
    realm.join(A, "Traveler".into(), 1)?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    layer.world.set(8, 109, 8, Block::Stone);
    for y in 110..=125 {
        layer.world.set(8, y, 8, Block::Air);
    }
    let mut predicted = realm.online[&A].player;
    predicted.relocate([8.5, 110., 8.5]);
    realm.online.get_mut(&A).unwrap().player = predicted;
    realm.explorers.get_mut(&A).unwrap().levitate(20);
    for tick in 0..30 {
        let host = realm.frame(&A, &mut Baseline::default())?;
        let frame = Frame::from_scene(host.decode_scene()?).unwrap();
        assert_eq!(frame.player.feet, predicted.feet);
        // Start each prediction with a freshly decoded server pose.
        predicted = frame.player;
        assert_eq!(
            frame.explorer.gear.active(Effect::Levitation),
            (tick < 20).then_some(0)
        );
        if tick == 20 {
            assert!(predicted.feet[1] > 110.6);
        }
        let input = Input::default();
        realm.input(&A, input)?;
        let world = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
        input.step_player(world, &mut predicted, &frame.explorer);
        realm.step();
        if tick == 9 {
            realm.checkpoint().write()?;
            drop(realm);
            realm = Realm::open(dir.path(), "ignored", None)?;
            realm.join(A, "Traveler".into(), 1)?;
        }
    }
    assert!(predicted.grounded());
    assert!(predicted.launch_velocity().is_none());
    Ok(())
}

#[test]
fn only_the_followed_swimmer_keeps_grace_across_a_checkpoint() -> Result<()> {
    use rustcraft_survival::{
        alchemy::Effect,
        life::{Body, Creature},
    };
    const B: Id = [43; 32];
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "77", None)?;
    for (id, name, x) in [(A, "Swimmer", 8.5), (B, "Observer", 11.5)] {
        realm.join(id, name.into(), 2)?;
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 111., 12.5]);
    }
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 0..16 {
        for z in 0..16 {
            layer.world.set(x, 109, z, Block::Stone);
            for y in 110..119 {
                layer
                    .world
                    .set(x, y, z, if y < 114 { Block::Water } else { Block::Air });
            }
        }
    }
    layer
        .life
        .entity([7.5, 111., 11.5], Body::Creature(Creature::Dolphin), 10);
    let remaining = |realm: &Realm, id: Id| -> Result<u16> {
        let host = realm.frame(&id, &mut Baseline::default())?;
        // The actual network packet includes the scene's side tables.
        let view = Frame::from_scene(host.decode_scene()?).unwrap();
        Ok(view
            .explorer
            .gear
            .effects
            .iter()
            .find(|d| d.effect == Effect::DolphinsGrace)
            .map_or(0, |d| d.ticks))
    };
    let mut seen = 0;
    for t in 0..8 {
        let mut expected = realm.online[&A].player;
        let controls = Input {
            movement: [0, 1],
            sprint: true,
            ..Input::default()
        };
        controls
            .step_player(
                &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world,
                &mut expected,
                &realm.explorers[&A],
            )
            .unwrap();
        realm.input(&A, controls)?;
        realm.input(&B, Input::default())?;
        realm.step();
        assert_eq!(realm.online[&A].player.feet, expected.feet, "tick {t}");
        let left = remaining(&realm, A)?;
        assert_eq!(remaining(&realm, B)?, 0);
        if t == 0 {
            assert_eq!(left, 100);
        }
        seen = left;
    }
    assert!(seen >= 93);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "ignored", None)?;
    realm.join(B, "Observer".into(), 2)?;
    realm.join(A, "Swimmer".into(), 2)?;
    assert_eq!(remaining(&realm, A)?, seen);
    assert_eq!(remaining(&realm, B)?, 0);
    for t in 1..=seen + 1 {
        realm.input(&A, Input::default())?;
        realm.input(&B, Input::default())?;
        realm.step();
        if t == 1 || t >= seen - 1 {
            assert_eq!(remaining(&realm, A)?, seen.saturating_sub(t));
            assert_eq!(remaining(&realm, B)?, 0);
        }
    }
    Ok(())
}
