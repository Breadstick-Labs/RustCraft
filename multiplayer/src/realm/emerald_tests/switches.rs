//! Check native and browser clients against the same edits after a cold reopen.
use super::*;
use rustcraft_survival::ItemSet;

#[tokio::test]
async fn switch_edits_and_creative_choices_persist_on_both_transports() -> Result<()> {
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
    let check = |frame: &Frame| {
        assert_eq!(frame.explorer.item_set, ItemSet::Current);
        for (i, b) in cells.into_iter().enumerate() {
            assert_eq!(patch(frame, pos(i)), Some(b.state_id()), "{b:?}");
        }
    };
    let host = start(root, Some(world), Mode::Creative).await?;
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Sensor", root).await?;
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|r| {
        for (&key, p) in &mut r.online {
            p.relocate([if key == id { 0.5 } else { 4.5 }, 115., 3.5]);
            let actor = r.explorers.get_mut(&key).unwrap();
            actor.reset_fall();
            actor.pack.items.belt[0] = Some(Stack::one(4));
        }
    })
    .await;
    check(&reply(&mut web, Input::default()).await?);
    check(&native.exchange(Input::default()).await?);
    let slot = creative::search("Bamboo Pressure Plate").next().unwrap().0;
    let before = reply(&mut web, command(Command::Inventory)).await?;
    assert_eq!(before.explorer.station, Station::Pack);
    let after = reply(&mut web, command(Command::CreativeSlot(slot))).await?;
    assert_eq!(
        after.explorer.pack.items.belt[0],
        creative::stack(slot.into())
    );
    assert_eq!(
        reply(&mut web, command(Command::Close))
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
    let (mut native, welcome) = Client::connect_version(
        Target::direct(resumed.address, String::new()),
        root,
        PROTOCOL,
    )
    .await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut web, welcome) = join(&resumed, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    check(&native.exchange(Input::default()).await?);
    let restored = reply(&mut web, Input::default()).await?;
    check(&restored);
    assert_eq!(restored.explorer.pack.items, after.explorer.pack.items);
    drop((native, web));
    resumed.shutdown().await
}
