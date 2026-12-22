//! Test both sides of the lush cave terrain boundary and retained plantings on older terrain.
use super::*;
use crate::{GARDEN_PROTOCOL, SWITCH_PROTOCOL};
use rustcraft_survival::ItemSet;

async fn reply(web: &mut browser::Browser, protocol: u32, input: Input) -> Result<Frame> {
    browser::exchange_version(web, Request { input, chat: None }, protocol).await
}

#[tokio::test]
async fn reef_terrain_admission_agrees_on_quic_and_websocket() -> Result<()> {
    use crate::{CORAL_PROTOCOL, GLOW_SQUID_PROTOCOL};
    for home in [Generator::Reefs, Generator::ReefsWilderness] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let host = start(root, Some(World::with_generator(79, home)), Mode::Survival).await?;
        let (_, refused) = join(&host, GLOW_SQUID_PROTOCOL).await?;
        assert!(matches!(refused,Welcome::Rejected(reason) if reason.contains("reef terrain")));
        let target = || Target::direct(host.address, String::new());
        let (_, refused) =
            Client::connect_version(target(), &root.join("old"), GLOW_SQUID_PROTOCOL).await?;
        assert!(matches!(refused,Welcome::Rejected(reason) if reason.contains("reef terrain")));
        let (mut web, ok) = join(&host, CORAL_PROTOCOL).await?;
        assert!(matches!(ok,Welcome::Ready(arrival) if arrival.generator==home));
        let (mut quic, _) = Client::connect(target(), "Diver", root).await?;
        for frame in [
            quic.exchange(Input::default()).await?,
            reply(&mut web, CORAL_PROTOCOL, Input::default()).await?,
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
    assert_eq!(GARDEN_PROTOCOL, SWITCH_PROTOCOL | (1 << 18));
    assert_eq!(
        crate::previous_protocol(GARDEN_PROTOCOL),
        Some(SWITCH_PROTOCOL)
    );
    for g in [Generator::LushCaves, Generator::LushCavesWilderness] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let host = start(root, Some(World::with_generator(64, g)), Mode::Creative).await?;
        eprintln!(
            "Garden QUIC {} WebSocket {}",
            host.address,
            host.web_address.unwrap()
        );
        let (_, refusal) = join(&host, SWITCH_PROTOCOL).await?;
        assert!(matches!(refusal,Welcome::Rejected(reason) if reason.contains("lush cave")));
        let (_, rejected) = Client::connect_version(
            Target::direct(host.address, String::new()),
            &root.join("old"),
            SWITCH_PROTOCOL,
        )
        .await?;
        assert!(matches!(rejected,Welcome::Rejected(reason) if reason.contains("lush cave")));
        let (mut web, ok) = join(&host, GARDEN_PROTOCOL).await?;
        assert!(matches!(ok,Welcome::Ready(arrival) if arrival.generator==g));
        let (mut native, _) =
            Client::connect(Target::direct(host.address, String::new()), "Fern", root).await?;
        for (frame, items) in [
            (native.exchange(Input::default()).await?, ItemSet::Current),
            (
                reply(&mut web, GARDEN_PROTOCOL, Input::default()).await?,
                ItemSet::Garden,
            ),
        ] {
            assert_eq!(frame.generator, g);
            assert_eq!(frame.explorer.item_set, items);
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
    let front = [0, 116, 1];
    for x in -1..=6 {
        for z in -1..=5 {
            for y in 114..=119 {
                terrain.set(x, y, z, if y == 114 { Block::Stone } else { Block::Air });
            }
        }
    }
    terrain.set(0, 116, 0, Block::MossBlock);
    let host = start(root, Some(terrain), Mode::Creative).await?;
    let (mut web, welcome) = join(&host, SWITCH_PROTOCOL).await?;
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
        for item in 182..=201 {
            assert!(realm.give(id, Stack::one(item)).is_err(), "granted {item}");
        }
    })
    .await;
    let former = reply(&mut web, SWITCH_PROTOCOL, Input::default()).await?;
    assert_eq!(former.explorer.item_set, ItemSet::Switches);
    assert_eq!(patch(&former, at), Some(Block::Grass.state_id()));
    let full = native.exchange(Input::default()).await?;
    assert_eq!(full.explorer.item_set, ItemSet::Current);
    assert_eq!(patch(&full, at), Some(Block::MossBlock.state_id()));
    for cmd in [
        Command::PickBlock,
        Command::Use,
        Command::RepeatUse,
        Command::Attack,
    ] {
        let frame = reply(&mut web, SWITCH_PROTOCOL, command(cmd)).await?;
        assert_eq!(frame.explorer.pack.items.belt[0], Some(Stack::one(4)));
    }
    host.with_realm(|r| {
        let world = &r.layers[&Dimension::Overworld].world;
        assert_eq!(world.loaded_block(at), Some(Block::MossBlock));
        assert_eq!(world.loaded_block(front), Some(Block::Air));
    })
    .await;
    drop((native, web));
    host.shutdown().await?;
    let resumed = start(root, None, Mode::Creative).await?;
    let (mut web, ok) = join(&resumed, GARDEN_PROTOCOL).await?;
    assert!(matches!(ok, Welcome::Ready(_)));
    let full = reply(&mut web, GARDEN_PROTOCOL, Input::default()).await?;
    assert_eq!(full.generator, Generator::Bamboo);
    assert_eq!(patch(&full, at), Some(Block::MossBlock.state_id()));
    check_garden_feedback(full, at);
    let (mut old, welcome) = Client::connect_version(
        Target::direct(resumed.address, String::new()),
        &root.join("guest"),
        SWITCH_PROTOCOL,
    )
    .await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let frame = old.exchange(Input::default()).await?;
    assert_eq!(patch(&frame, at), Some(Block::Grass.state_id()));
    drop((old, web));
    resumed.shutdown().await
}

fn check_garden_feedback(mut frame: Frame, at: [i32; 3]) {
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
    frame.legacy_view(ItemSet::Current, &mut false);
    assert_eq!(frame.devices.len(), 3);
    assert_eq!(frame.field_actions.len(), 4);
    frame.legacy_view(ItemSet::Switches, &mut false);
    assert_eq!(frame.devices.len(), 1);
    assert_eq!(frame.devices[0].sound, control);
    assert_eq!(frame.field_actions, [(42, Till)]);
}
