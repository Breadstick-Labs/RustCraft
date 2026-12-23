use super::*;
use crate::SHAPE_PROTOCOL;

async fn exchange(web: &mut browser::Browser, input: Input) -> Result<Frame> {
    let f = browser::exchange_emerald(web, Request { input, chat: None }).await?;
    assert!(
        f.patches
            .iter()
            .flat_map(|p| &p.cells)
            .all(|&(_, s)| s < 941)
    );
    assert!(f.notes.iter().all(|n| n.instrument != Instrument::Guitar));
    Ok(f)
}

#[tokio::test]
async fn emerald_client_gets_only_known_geometry_and_cannot_claim_new_crafts() -> Result<()> {
    use crate::client::Target;
    use Block::*;
    use Command::*;
    use Slot::*;
    assert_eq!(
        crate::previous_protocol(SHAPE_PROTOCOL),
        Some(EMERALD_PROTOCOL)
    );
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
        (0, NoteBlock, NoteBlock),
        (1, EmeraldBlock, EmeraldBlock),
        (2, UpperBlueConcreteSlab, UpperSlab),
        (3, DoubleCyanWoolSlab, DoubleSlab),
        (4, step, UpperCobbleStairsNorth),
        (5, RedConcreteStairs, CobbleStairs),
        (6, CraftingTable, CraftingTable),
    ];
    for (x, b, _) in cases {
        w.set(x, 116, 0, b);
    }
    w.set(0, 115, 0, WhiteWoolSlab.slab().unwrap().double);
    let host = start(root, Some(w), Mode::Creative).await?;
    let (mut web, welcome) = join(&host, EMERALD_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut builder, _) =
        Client::connect(Target::direct(host.address, String::new()), "Builder", root).await?;
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|r| {
        for (key, peer) in &mut r.online {
            peer.relocate([if key == &id { 5.5 } else { 0.5 }, 115., 3.5]);
        }
        assert!(r.give(id, Stack::one(148)).is_err());
        r.give(id, Stack::one(388)).unwrap();
    })
    .await;
    let before = exchange(&mut web, Input::default()).await?;
    let original = builder.exchange(Input::default()).await?;
    for (x, b, shown) in cases {
        assert_eq!(patch(&before, [x, 116, 0]), Some(shown.state_id()));
        assert_eq!(patch(&original, [x, 116, 0]), Some(b.state_id()));
    }
    assert!(before.chat.iter().any(|s| s.contains("Update RustCraft")));
    let note = builder.exchange(command(Use)).await?;
    assert_eq!(note.notes.last().unwrap().instrument, Instrument::Guitar);
    let heard = exchange(&mut web, command(PickBlock)).await?;
    assert_eq!(heard.notes.last().unwrap().instrument, Instrument::Harp);
    assert!(heard.chat.is_empty());
    let blocked = exchange(
        &mut web,
        Input {
            edit: Some(Edit::Mine([5, 116, 0])),
            ..Default::default()
        },
    )
    .await?;
    assert_eq!(blocked.explorer.pack.items.belt[0], Some(Stack::one(388)));
    assert!(blocked.explorer.pack.items.belt[1].is_none());
    host.with_realm(|r| {
        let layer = &r.layers[&Dimension::Overworld];
        assert_eq!(
            layer.world.loaded_block([5, 116, 0]),
            Some(RedConcreteStairs)
        );
        r.online.get_mut(&id).unwrap().relocate([6.5, 115., 3.5]);
    })
    .await;
    let opened = exchange(&mut web, command(Use)).await?;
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
    for cmd in [
        Click(CraftResult, false),
        Click(CraftResult, true),
        QuickMove(CraftResult),
        MoveStack(CraftResult, Bag(0)),
        TakeOutput(CraftResult),
        SwapBelt(CraftResult, 0),
    ] {
        let a = exchange(&mut web, command(cmd)).await?.explorer;
        assert_eq!(a.pack.grid.slots[..3], [Some(Stack::one(35)); 3]);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(388)));
        assert!(a.pack.cursor.is_none());
    }
    let a = exchange(&mut web, command(QuickMove(Grid(0))))
        .await?
        .explorer;
    assert!(a.pack.grid.slots[0].is_none());
    exchange(&mut web, command(Close)).await?;
    drop((builder, web));
    host.shutdown().await?;
    let host = start(root, None, Mode::Creative).await?;
    let (mut latest, welcome) = join(&host, SHAPE_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    host.console("give Guest 148 1").await?;
    let f = browser::exchange_emerald(
        &mut latest,
        Request {
            input: Input::default(),
            chat: None,
        },
    )
    .await?;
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
    let (_, rejected) = join(&host, EMERALD_PROTOCOL).await?;
    assert!(matches!(rejected, Welcome::Rejected(s) if s.contains("saved inventory")));
    assert!(host.player_names().await.is_empty());
    host.shutdown().await
}
