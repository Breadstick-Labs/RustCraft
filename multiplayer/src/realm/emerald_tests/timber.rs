//! Both handshakes must reject worlds that would desynchronize the
//! joining client. Edits to an older generator have a per-peer projection.
use super::*;
use crate::{FISH_PROTOCOL, TIMBER_PROTOCOL};
use rustcraft_survival::ItemSet;

#[tokio::test]
async fn woodlands_require_a_matching_generator_before_either_transport_joins() -> Result<()> {
    assert_eq!(TIMBER_PROTOCOL, FISH_PROTOCOL | (1 << 22));
    assert_eq!(
        crate::previous_protocol(TIMBER_PROTOCOL),
        Some(FISH_PROTOCOL)
    );
    for generator in [Generator::Woodlands, Generator::WoodlandsWilderness] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let host = start(
            root,
            Some(World::with_generator(97, generator)),
            Mode::Survival,
        )
        .await?;
        let (_, denied) = join(&host, FISH_PROTOCOL).await?;
        assert!(matches!(denied, Welcome::Rejected(s) if s.contains("woodland")));
        let (denied_client, result) = Client::connect_version(
            Target::direct(host.address, String::new()),
            root,
            FISH_PROTOCOL,
        )
        .await?;
        assert!(matches!(result, Welcome::Rejected(s) if s.contains("woodland")));
        drop(denied_client);
        assert!(host.player_names().await.is_empty());
        let (mut web, welcome) = join(&host, TIMBER_PROTOCOL).await?;
        assert!(matches!(welcome, Welcome::Ready(_)));
        let (mut native, _) = Client::connect(
            Target::direct(host.address, String::new()),
            "Forester",
            root,
        )
        .await?;
        let f = browser::exchange_version(
            &mut web,
            Request {
                input: Input::default(),
                chat: None,
            },
            TIMBER_PROTOCOL,
        )
        .await?;
        assert!(f.explorer.item_set.supports_timber());
        assert!(
            native
                .exchange(Input::default())
                .await?
                .explorer
                .item_set
                .supports_timber()
        );
        drop((native, web));
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn prior_fishing_client_in_a_mason_world_can_see_but_not_take_new_materials() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut world = World::with_generator(24, Generator::MasonVillages);
    let p = [0, 115, 0];
    let b = Block::StrippedDarkOakWoodZ;
    world.set(p[0], p[1], p[2], b);
    let host = start(root, Some(world), Mode::Creative).await?;
    let (mut prior, _) = Client::connect_version(
        Target::direct(host.address, String::new()),
        root,
        FISH_PROTOCOL,
    )
    .await?;
    let (mut web, greeting) = join(&host, TIMBER_PROTOCOL).await?;
    assert!(matches!(greeting, Welcome::Ready(_)));
    let (i, ..) = creative::search("").find(|(_, s, _)| s.id == 153).unwrap();
    let f = prior.exchange(command(Command::Inventory)).await?;
    assert_eq!(f.explorer.station, Station::Pack);
    assert_eq!(f.explorer.item_set, ItemSet::Fish);
    let before = &f.explorer.pack.items;
    let after = prior.exchange(command(Command::CreativeSlot(i))).await?;
    assert_eq!(&after.explorer.pack.items, before);
    let (oak, original, _) = creative::search("")
        .find(|(_, s, _)| s.id == 5 && s.meta == 0)
        .unwrap();
    let given = prior.exchange(command(Command::CreativeSlot(oak))).await?;
    assert_eq!(given.explorer.pack.items.belt[0], Some(original));
    assert_eq!(patch(&f, p), Some(Block::Log.state_id()));
    let f = browser::exchange_version(
        &mut web,
        Request {
            input: Input::default(),
            chat: None,
        },
        TIMBER_PROTOCOL,
    )
    .await?;
    assert_eq!(patch(&f, p), Some(b.state_id()));
    drop((prior, web));
    host.shutdown().await
}
