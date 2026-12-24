use super::*;

#[tokio::test]
async fn both_clients_see_shape_geometry_and_browser_crafts_and_rejoins() -> Result<()> {
    use crate::client::Target;
    use Block::*;
    use Command::*;
    use Slot::*;
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut w = World::with_generator(51, Generator::EmeraldHighlands);
    for x in -2..=9 {
        for z in -1..=5 {
            for y in 114..=119 {
                w.set(x, y, z, if y == 114 { Stone } else { Air });
            }
        }
    }
    let step = RedWoolStairs.stair().unwrap().block(0, true, false);
    let cases = [
        NoteBlock,
        EmeraldBlock,
        UpperBlueConcreteSlab,
        DoubleCyanWoolSlab,
        step,
        RedConcreteStairs,
        CraftingTable,
    ];
    for (x, b) in cases.into_iter().enumerate() {
        w.set(x as i32, 116, 0, b);
    }
    w.set(0, 115, 0, WhiteWoolSlab.slab().unwrap().double);
    let host = start(root, Some(w), Mode::Creative).await?;
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut builder, _) =
        Client::connect(Target::direct(host.address, String::new()), "Builder", root).await?;
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|r| {
        for (key, peer) in &mut r.online {
            peer.relocate([if key == &id { 5.5 } else { 0.5 }, 115., 3.5]);
        }
        r.give(id, Stack::one(388)).unwrap();
    })
    .await;
    let before = reply(&mut web, Input::default()).await?;
    let original = builder.exchange(Input::default()).await?;
    for (x, b) in cases.into_iter().enumerate() {
        let p = [x as i32, 116, 0];
        assert_eq!(patch(&before, p), Some(b.state_id()));
        assert_eq!(patch(&original, p), Some(b.state_id()));
    }
    let note = builder.exchange(command(Use)).await?;
    assert_eq!(note.notes.last().unwrap().instrument, Instrument::Guitar);
    let heard = reply(&mut web, Input::default()).await?;
    assert_eq!(heard.notes.last().unwrap().instrument, Instrument::Guitar);
    host.with_realm(|r| {
        let layer = &r.layers[&Dimension::Overworld];
        assert_eq!(
            layer.world.loaded_block([5, 116, 0]),
            Some(RedConcreteStairs)
        );
        r.online.get_mut(&id).unwrap().relocate([6.5, 115., 3.5]);
    })
    .await;
    let opened = reply(&mut web, command(Use)).await?;
    assert_eq!(opened.explorer.station, Station::Table([6, 116, 0]));
    host.with_realm(|r| {
        let a = r.explorers.get_mut(&id).unwrap();
        a.pack.grid.slots[..3].fill(Some(Stack::one(35)));
        assert_eq!(
            a.pack.grid.result(true),
            Some(Stack {
                count: 6,
                ..Stack::one(147)
            })
        );
    })
    .await;
    let made = reply(&mut web, command(QuickMove(CraftResult)))
        .await?
        .explorer;
    assert!(made.pack.grid.slots.iter().all(Option::is_none));
    assert_eq!(made.pack.items.belt[0], Some(Stack::one(388)));
    assert_eq!(
        made.pack.items.belt[1],
        Some(Stack {
            count: 6,
            ..Stack::one(147)
        })
    );
    assert!(made.pack.cursor.is_none());
    let again = reply(&mut web, command(QuickMove(CraftResult)))
        .await?
        .explorer;
    assert_eq!(again.pack.items, made.pack.items);
    reply(&mut web, command(Close)).await?;
    drop((builder, web));
    host.shutdown().await?;
    let host = start(root, None, Mode::Creative).await?;
    let (mut latest, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    host.console("give Guest 148 1").await?;
    let f = reply(&mut latest, Input::default()).await?;
    assert!(
        f.explorer
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .any(|s| s.id == 148)
    );
    assert_eq!(patch(&f, [5, 116, 0]), Some(RedConcreteStairs.state_id()));
    drop(latest);
    host.shutdown().await?;
    let host = start(root, None, Mode::Creative).await?;
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let restored = reply(&mut web, Input::default()).await?;
    assert_eq!(restored.explorer.pack.items, f.explorer.pack.items);
    drop(web);
    host.shutdown().await
}
