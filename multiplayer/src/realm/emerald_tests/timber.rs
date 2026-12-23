//! Both transports agree on woodland materials, including on older terrain.
use super::*;
use rustcraft_survival::ItemSet;

#[tokio::test]
async fn woodlands_require_a_matching_generator_before_either_transport_joins() -> Result<()> {
    for generator in [Generator::Woodlands, Generator::WoodlandsWilderness] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let host = start(
            root,
            Some(World::with_generator(97, generator)),
            Mode::Survival,
        )
        .await?;
        let (mut web, welcome) = join(&host, PROTOCOL).await?;
        assert!(matches!(welcome, Welcome::Ready(_)));
        let (mut native, _) = Client::connect(
            Target::direct(host.address, String::new()),
            "Forester",
            root,
        )
        .await?;
        for frame in [
            reply(&mut web, Input::default()).await?,
            native.exchange(Input::default()).await?,
        ] {
            assert_eq!(frame.generator, generator);
            assert!(frame.explorer.item_set.supports_timber());
        }
        drop((native, web));
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn timber_and_original_oak_are_available_on_a_mason_world() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut world = World::with_generator(24, Generator::MasonVillages);
    let p = [0, 115, 0];
    let b = Block::StrippedDarkOakWoodZ;
    world.set(p[0], p[1], p[2], b);
    let host = start(root, Some(world), Mode::Creative).await?;
    let (mut native, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Forester",
        root,
    )
    .await?;
    let (mut web, greeting) = join(&host, PROTOCOL).await?;
    assert!(matches!(greeting, Welcome::Ready(_)));
    let (i, ..) = creative::search("").find(|(_, s, _)| s.id == 153).unwrap();
    let f = native.exchange(command(Command::Inventory)).await?;
    assert_eq!(f.explorer.station, Station::Pack);
    assert_eq!(f.explorer.item_set, ItemSet::Current);
    let after = native.exchange(command(Command::CreativeSlot(i))).await?;
    assert_eq!(after.explorer.pack.items.belt[0], creative::stack(i.into()));
    let (oak, original, _) = creative::search("")
        .find(|(_, s, _)| s.id == 5 && s.meta == 0)
        .unwrap();
    let given = native.exchange(command(Command::CreativeSlot(oak))).await?;
    assert_eq!(given.explorer.pack.items.belt[0], Some(original));
    assert_eq!(patch(&f, p), Some(b.state_id()));
    let f = reply(&mut web, Input::default()).await?;
    assert_eq!(patch(&f, p), Some(b.state_id()));
    drop((native, web));
    host.shutdown().await
}
