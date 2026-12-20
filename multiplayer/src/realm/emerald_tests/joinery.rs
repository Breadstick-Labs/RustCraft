//! One authoritative landscape, two simultaneous registry tiers.
use super::*;
use crate::{ELIXIR_PROTOCOL, JOINERY_PROTOCOL};
use rustcraft_survival::ItemSet;

async fn reply(web: &mut browser::Browser, protocol: u32, input: Input) -> Result<Frame> {
    browser::exchange_version(web, Request { input, chat: None }, protocol).await
}

#[tokio::test]
async fn joinery_admission_and_snapshot_agree_across_both_transports() -> Result<()> {
    assert_eq!(JOINERY_PROTOCOL, ELIXIR_PROTOCOL | (1 << 17));
    assert_eq!(
        crate::previous_protocol(JOINERY_PROTOCOL),
        Some(ELIXIR_PROTOCOL)
    );
    for g in [Generator::Bamboo, Generator::BambooWilderness] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let host = start(root, Some(World::with_generator(64, g)), Mode::Creative).await?;
        eprintln!(
            "028 QUIC {} WebSocket {}",
            host.address,
            host.web_address.unwrap()
        );
        let (_, refusal) = join(&host, ELIXIR_PROTOCOL).await?;
        assert!(matches!(refusal,Welcome::Rejected(reason) if reason.contains("bamboo")));
        let (_, rejected) = Client::connect_version(
            Target::direct(host.address, String::new()),
            &root.join("old"),
            ELIXIR_PROTOCOL,
        )
        .await?;
        assert!(matches!(rejected,Welcome::Rejected(reason) if reason.contains("bamboo")));
        let (mut web, ok) = join(&host, JOINERY_PROTOCOL).await?;
        assert!(matches!(ok,Welcome::Ready(arrival) if arrival.generator==g));
        let (mut native, _) =
            Client::connect(Target::direct(host.address, String::new()), "Board", root).await?;
        for (frame, items) in [
            (native.exchange(Input::default()).await?, ItemSet::Current),
            (
                reply(&mut web, JOINERY_PROTOCOL, Input::default()).await?,
                ItemSet::Joinery,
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
async fn joinery_legacy_palette_and_mixed_recipients_cannot_change_foreign_cells() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut world = World::with_generator(64, Generator::Quarry);
    let at = [0, 116, 0];
    let b = Block::from_item(85, 12).unwrap().with_waterlogged(true);
    for x in -1..=6 {
        for z in -1..=5 {
            for y in 114..=119 {
                world.set(x, y, z, if y == 114 { Block::Stone } else { Block::Air });
            }
        }
    }
    world.set(0, 116, 0, b);
    let host = start(root, Some(world), Mode::Creative).await?;
    eprintln!(
        "028 QUIC {} WebSocket {}",
        host.address,
        host.web_address.unwrap()
    );
    let (mut web, old) = join(&host, ELIXIR_PROTOCOL).await?;
    assert!(matches!(old, Welcome::Ready(_)));
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Gate", root).await?;
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|realm| {
        for (&key, p) in &mut realm.online {
            p.relocate([if key == id { 0.5 } else { 4.5 }, 115., 3.5]);
            let a = realm.explorers.get_mut(&key).unwrap();
            a.reset_fall();
            a.pack.items.belt[0] = Some(Stack::one(4));
        }
        let door = Stack::one(324);
        assert!(realm.give(id, Stack { count: 2, ..door }).is_err());
        realm.give(id, door).unwrap();
        realm.give(id, door).unwrap();
    })
    .await;
    let former = reply(&mut web, ELIXIR_PROTOCOL, Input::default()).await?;
    assert_eq!(former.explorer.item_set, ItemSet::Elixirs);
    assert_eq!(patch(&former, at), Some(Block::Fence.state_id()));
    assert_eq!(
        former
            .explorer
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .filter(|&&s| s == Stack::one(324))
            .count(),
        2
    );
    let full = native.exchange(Input::default()).await?;
    assert_eq!(patch(&full, at), Some(b.state_id()));
    for cmd in [Command::PickBlock, Command::Use, Command::Attack] {
        let frame = reply(&mut web, ELIXIR_PROTOCOL, command(cmd)).await?;
        assert_eq!(frame.explorer.pack.items.belt[0], Some(Stack::one(4)));
    }
    host.with_realm(|r| {
        assert_eq!(
            r.layers[&Dimension::Overworld].world.loaded_block(at),
            Some(b)
        );
    })
    .await;
    drop((native, web));
    host.shutdown().await?;
    let resumed = start(root, None, Mode::Creative).await?;
    eprintln!(
        "028 resumed QUIC {} WebSocket {}",
        resumed.address,
        resumed.web_address.unwrap()
    );
    let (mut web, ok) = join(&resumed, JOINERY_PROTOCOL).await?;
    assert!(matches!(ok, Welcome::Ready(_)));
    let full = reply(&mut web, JOINERY_PROTOCOL, Input::default()).await?;
    assert_eq!(patch(&full, at), Some(b.state_id()));
    drop(web);
    resumed.shutdown().await
}
