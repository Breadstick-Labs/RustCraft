//! Check both wire readers against the same authoritative edits after a cold reopen.
use super::*;
use crate::{STAND_PROTOCOL, SWITCH_PROTOCOL, TIMBER_PROTOCOL};
use rustcraft_survival::ItemSet;

async fn reply(web: &mut browser::Browser, protocol: u32, input: Input) -> Result<Frame> {
    browser::exchange_version(web, Request { input, chat: None }, protocol).await
}

#[tokio::test]
async fn mounted_wood_requires_a_reader_that_can_represent_the_mount() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut world = World::with_generator(9, Generator::MasonVillages);
    world.set(16, 117, -17, Block::Stone);
    world.set(16, 116, -17, Block::BambooButtonCeilingWest);
    let host = start(dir.path(), Some(world), Mode::Survival).await?;
    let (_, web) = join(&host, TIMBER_PROTOCOL).await?;
    let (_, native) = Client::connect_version(
        Target::direct(host.address, String::new()),
        dir.path(),
        TIMBER_PROTOCOL,
    )
    .await?;
    for welcome in [web, native] {
        assert!(matches!(welcome,Welcome::Rejected(s) if s.contains("wooden buttons")));
    }
    assert!(host.player_names().await.is_empty());
    host.shutdown().await
}

#[tokio::test]
async fn old_peers_see_read_only_controls_on_both_transports() -> Result<()> {
    assert_eq!(SWITCH_PROTOCOL, STAND_PROTOCOL | (1 << 15));
    assert_eq!(
        crate::previous_protocol(SWITCH_PROTOCOL),
        Some(STAND_PROTOCOL)
    );
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut world = World::with_generator(510, Generator::Bamboo);
    let cells = [
        Block::CherryButtonWallSouth,
        Block::BambooPressurePlate,
        Block::LightWeightedPressurePlate,
        Block::HeavyWeightedPressurePlate,
        Block::WoodPlate,
    ];
    for x in -1..=6 {
        for z in -1..=5 {
            for y in 114..=119 {
                world.set(x, y, z, if y == 114 { Block::Stone } else { Block::Air });
            }
        }
    }
    let pos = |i: usize| [i as i32, 116, 0];
    for (i, b) in cells.into_iter().enumerate() {
        let [x, y, z] = pos(i);
        let [dx, dy, dz] = b.support().unwrap();
        world.set(x + dx, y + dy, z + dz, Block::Stone);
        world.set(x, y, z, b);
    }
    let check = |frame: &Frame, current| {
        assert_eq!(
            frame.explorer.item_set,
            if current {
                ItemSet::Current
            } else {
                ItemSet::Stillroom
            }
        );
        for (i, b) in cells.into_iter().enumerate() {
            let seen = if current {
                b
            } else {
                b.old_switch(true).unwrap_or(b)
            };
            assert_eq!(patch(frame, pos(i)), Some(seen.state_id()), "{b:?}");
        }
    };
    let host = start(root, Some(world), Mode::Creative).await?;
    let (mut web, welcome) = join(&host, STAND_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Sensor", root).await?;
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|r| {
        assert!(r.give(id, Stack::one(206)).is_err());
        assert!(
            r.give(
                id,
                Stack {
                    meta: 12,
                    ..Stack::one(72)
                }
            )
            .is_err()
        );
        for (&key, p) in &mut r.online {
            p.relocate([if key == id { 0.5 } else { 4.5 }, 115., 3.5]);
            let actor = r.explorers.get_mut(&key).unwrap();
            actor.reset_fall();
            actor.pack.items.belt[0] = Some(Stack::one(4));
        }
    })
    .await;
    check(
        &reply(&mut web, STAND_PROTOCOL, Input::default()).await?,
        false,
    );
    check(&native.exchange(Input::default()).await?, true);
    let slot = creative::search("Bamboo Pressure Plate").next().unwrap().0;
    for action in [Command::PickBlock, Command::Use, Command::Attack] {
        let f = reply(
            &mut web,
            STAND_PROTOCOL,
            Input {
                pitch: -0.032,
                ..command(action)
            },
        )
        .await?;
        assert_eq!(f.explorer.pack.items.belt[0], Some(Stack::one(4)));
    }
    let before = reply(&mut web, STAND_PROTOCOL, command(Command::Inventory)).await?;
    assert_eq!(before.explorer.station, Station::Pack);
    let after = reply(
        &mut web,
        STAND_PROTOCOL,
        command(Command::CreativeSlot(slot)),
    )
    .await?;
    assert_eq!(after.explorer.pack.items, before.explorer.pack.items);
    assert_eq!(
        reply(&mut web, STAND_PROTOCOL, command(Command::Close))
            .await?
            .explorer
            .station,
        Station::Closed
    );
    host.with_realm(|r| {
        assert_eq!(
            r.layers[&Dimension::Overworld].world.loaded_block(pos(0)),
            Some(cells[0])
        );
    })
    .await;
    drop((web, native));
    host.shutdown().await?;
    let resumed = start(root, None, Mode::Creative).await?;
    let (mut old, welcome) = Client::connect_version(
        Target::direct(resumed.address, String::new()),
        root,
        STAND_PROTOCOL,
    )
    .await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut web, welcome) = join(&resumed, SWITCH_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    check(&old.exchange(Input::default()).await?, false);
    check(
        &reply(&mut web, SWITCH_PROTOCOL, Input::default()).await?,
        true,
    );
    let opened = reply(&mut web, SWITCH_PROTOCOL, command(Command::Inventory)).await?;
    assert_eq!(opened.explorer.station, Station::Pack);
    let f = reply(
        &mut web,
        SWITCH_PROTOCOL,
        command(Command::CreativeSlot(slot)),
    )
    .await?;
    assert_eq!(f.explorer.pack.items.belt[0], creative::stack(slot.into()));
    drop((old, web));
    resumed.shutdown().await
}
