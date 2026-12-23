//! Matching native and browser clients share edits on historical terrain.
use super::*;
use rustcraft_survival::ItemSet;

#[tokio::test]
async fn reef_terrain_admission_agrees_on_quic_and_websocket() -> Result<()> {
    for home in [Generator::Reefs, Generator::ReefsWilderness] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let host = start(root, Some(World::with_generator(79, home)), Mode::Survival).await?;
        let target = || Target::direct(host.address, String::new());
        let (mut web, ok) = join(&host, PROTOCOL).await?;
        assert!(matches!(ok,Welcome::Ready(arrival) if arrival.generator==home));
        let (mut quic, _) = Client::connect(target(), "Diver", root).await?;
        for frame in [
            quic.exchange(Input::default()).await?,
            reply(&mut web, Input::default()).await?,
        ] {
            assert_eq!(frame.generator, home);
            assert!(frame.explorer.item_set.supports_corals());
        }
        drop((quic, web));
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn garden_admission_and_snapshot_agree_across_both_transports() -> Result<()> {
    for g in [Generator::LushCaves, Generator::LushCavesWilderness] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let host = start(root, Some(World::with_generator(64, g)), Mode::Creative).await?;
        let (mut web, ok) = join(&host, PROTOCOL).await?;
        assert!(matches!(ok,Welcome::Ready(arrival) if arrival.generator==g));
        let (mut native, _) =
            Client::connect(Target::direct(host.address, String::new()), "Fern", root).await?;
        for frame in [
            native.exchange(Input::default()).await?,
            reply(&mut web, Input::default()).await?,
        ] {
            assert_eq!(frame.generator, g);
            assert_eq!(frame.explorer.item_set, ItemSet::Current);
        }
        drop((native, web));
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn garden_sessions_keep_new_plants_on_older_terrain_through_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut terrain = World::with_generator(17, Generator::Bamboo);
    let at = [0, 116, 0];
    for x in -1..=6 {
        for z in -1..=5 {
            for y in 114..=119 {
                terrain.set(x, y, z, if y == 114 { Block::Stone } else { Block::Air });
            }
        }
    }
    terrain.set(0, 116, 0, Block::MossBlock);
    let host = start(root, Some(terrain), Mode::Creative).await?;
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Garden", root).await?;
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|realm| {
        for (&key, p) in &mut realm.online {
            p.relocate([if key == id { 0.5 } else { 4.5 }, 115., 3.5]);
            let a = realm.explorers.get_mut(&key).unwrap();
            a.reset_fall();
            a.pack.items.belt[0] = Some(Stack::one(4));
        }
    })
    .await;
    for frame in [
        reply(&mut web, Input::default()).await?,
        native.exchange(Input::default()).await?,
    ] {
        assert_eq!(frame.explorer.item_set, ItemSet::Current);
        assert_eq!(patch(&frame, at), Some(Block::MossBlock.state_id()));
    }
    let picked = reply(&mut web, command(Command::PickBlock)).await?;
    assert_eq!(picked.explorer.pack.items.belt[0], Some(Stack::one(186)));
    let placed = reply(&mut web, command(Command::Use)).await?;
    let front = [0, 116, 1];
    assert_eq!(patch(&placed, front), Some(Block::MossBlock.state_id()));
    let seen = native.exchange(Input::default()).await?;
    assert_eq!(patch(&seen, front), Some(Block::MossBlock.state_id()));
    drop((native, web));
    host.shutdown().await?;
    let resumed = start(root, None, Mode::Creative).await?;
    let (mut web, ok) = join(&resumed, PROTOCOL).await?;
    assert!(matches!(ok, Welcome::Ready(_)));
    let full = reply(&mut web, Input::default()).await?;
    assert_eq!(full.generator, Generator::Bamboo);
    assert_eq!(patch(&full, at), Some(Block::MossBlock.state_id()));
    assert_eq!(patch(&full, front), Some(Block::MossBlock.state_id()));
    check_garden_feedback(full, at)?;
    let (mut native, _) = Client::connect(
        Target::direct(resumed.address, String::new()),
        "Garden",
        root,
    )
    .await?;
    let frame = native.exchange(Input::default()).await?;
    for p in [at, front] {
        assert_eq!(patch(&frame, p), Some(Block::MossBlock.state_id()));
    }
    drop((native, web));
    resumed.shutdown().await
}

fn check_garden_feedback(mut frame: Frame, at: [i32; 3]) -> Result<()> {
    use rustcraft_survival::life::FieldAction::*;
    use rustcraft_voxel::{
        GardenSound,
        machines::{DeviceEvent, DeviceSound::*},
        wood::Sound,
    };
    let control = WoodButton(Sound::Cherry, true);
    frame.devices = [control, Dripleaf(true), GardenFall(GardenSound::Moss)]
        .into_iter()
        .map(|sound| DeviceEvent {
            at,
            tick: 42,
            sound,
        })
        .collect();
    frame.field_actions = [Till, ClipVine, PickBerries, Flatten]
        .into_iter()
        .map(|a| (42, a))
        .collect();
    let restored: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
    assert_eq!(restored.devices, frame.devices);
    assert_eq!(restored.field_actions, frame.field_actions);
    Ok(())
}
