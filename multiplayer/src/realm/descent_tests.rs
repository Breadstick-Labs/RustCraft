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
    layer.world.set(8, 110, 8, Block::SnowLayer);
    let mut predicted = realm.online[&A].player;
    predicted.relocate([8.5, 120.0625, 8.5]);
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
            assert_eq!(predicted.feet[1], 110.0625);
            assert_eq!(hp, 13);
        } else {
            assert_eq!(hp, 20);
        }
        frames.push((frame.player.feet, hp));
        if reload && step == 10 {
            assert_eq!(
                serde_json::to_value(&host.explorer)?["last_height"],
                120.0625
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
        let village = (&host, &host.collections, &host.leads, &host.village);
        let horses = ((village, host.explorer.journey.home_emeralds), &host.horses);
        let scene = ((horses, &host.fish), &host.village.orders);
        let bytes = postcard::to_allocvec(&(scene, &host.elixirs))?;
        let frame = Frame::with_elixirs(postcard::from_bytes(&bytes)?).unwrap();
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
