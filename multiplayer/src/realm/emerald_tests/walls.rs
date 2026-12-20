//! Real signed clients. Wall geometry cannot be projected safely to a
//! fence, so an old session pauses only placement while it is connected.
use super::*;
use crate::{CUTTER_PROTOCOL, WALL_PROTOCOL};

const HERE: [i32; 3] = [0, 116, 1];
async fn exchange(web: &mut browser::Browser, input: Input) -> Result<Frame> {
    browser::exchange_version(web, Request { input, chat: None }, WALL_PROTOCOL).await
}
async fn cutter(web: &mut browser::Browser, input: Input) -> Result<Frame> {
    browser::exchange_version(web, Request { input, chat: None }, CUTTER_PROTOCOL).await
}

#[tokio::test]
async fn older_cutter_reader_keeps_its_inventory_and_cannot_claim_or_receive_a_wall_state()
-> Result<()> {
    assert_eq!(
        crate::previous_protocol(WALL_PROTOCOL),
        Some(CUTTER_PROTOCOL)
    );
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut w = World::with_generator(51, Generator::MasonVillages);
    for x in -1..=7 {
        for z in -1..=6 {
            for y in 114..=119 {
                w.set(x, y, z, if y == 114 { Block::Stone } else { Block::Air });
            }
        }
    }
    w.set(0, 116, 0, Block::Stone);
    w.set(5, 116, 0, Block::Stonecutter);
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    let host = start(root, Some(w), Mode::Survival).await?;
    let (mut old, welcome) = join(&host, CUTTER_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut prior, welcome) = Client::connect_version(
        Target::direct(host.address, String::new()),
        &root.join("prior"),
        CUTTER_PROTOCOL,
    )
    .await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    for _ in 0..2 {
        let f = prior.exchange(Input::default()).await?;
        assert_eq!(f.explorer.item_set, rustcraft_survival::ItemSet::Cutters);
    }
    drop(prior);
    let (mut new, _) =
        Client::connect(Target::direct(host.address, String::new()), "Mason", root).await?;
    let wall = Stack {
        id: 150,
        meta: 1,
        count: 1,
    };
    host.with_realm(|r| {
        assert!(r.give(id, wall).is_err());
        for (&key, p) in &mut r.online {
            let e = r.explorers.get_mut(&key).unwrap();
            e.reset_fall();
            let guest = key == id;
            p.relocate([if guest { 5.5 } else { 0.5 }, 115., 3.5]);
            e.pack.items.belt[0] = Some(if guest { Stack::one(4) } else { wall });
        }
    })
    .await;
    let f = cutter(
        &mut old,
        Input {
            pitch: -0.1,
            ..command(Command::Use)
        },
    )
    .await?;
    assert_eq!(f.explorer.item_set, rustcraft_survival::ItemSet::Cutters);
    assert_eq!(f.explorer.station, Station::Stonecutter([5, 116, 0]));
    assert_eq!(f.peers[0].held, Some(wall));
    let f = cutter(&mut old, command(Command::QuickMove(Slot::Belt(0)))).await?;
    assert_eq!(f.explorer.pack.grid.slots[0], Some(Stack::one(4)));
    let cut = |result| {
        command(Command::Cut(rustcraft_survival::stonecutting::Cut {
            station: [5, 116, 0],
            input: Stack::one(4),
            result,
            target: rustcraft_survival::stonecutting::Target::Cursor,
        }))
    };
    let f = cutter(&mut old, cut(wall)).await?;
    assert_eq!(f.explorer.pack.grid.slots[0], Some(Stack::one(4)));
    assert!(f.explorer.pack.cursor.is_none());
    let f = cutter(&mut old, cut(Stack::one(67))).await?;
    assert_eq!(f.explorer.pack.cursor, Some(Stack::one(67)));
    cutter(&mut old, command(Command::Close)).await?;
    let use_wall = Input {
        pitch: -0.1,
        ..command(Command::Use)
    };
    let f = new.exchange(use_wall).await?;
    assert!(
        f.chat.iter().any(|s| s.contains("Wall placement paused")),
        "{:?}",
        f.chat
    );
    assert_eq!(f.explorer.pack.items.belt[0], Some(wall));
    let prior = cutter(&mut old, Input::default()).await?;
    assert!(
        prior
            .patches
            .iter()
            .flat_map(|p| &p.cells)
            .all(|&(_, s)| s < Block::BrickWall.state_id())
    );
    host.with_realm(|r| {
        assert_eq!(
            r.layers[&Dimension::Overworld].world.loaded_block(HERE),
            Some(Block::Air)
        )
    })
    .await;
    drop(old);
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while host.player_names().await.len() != 1 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await?;
    let f = new.exchange(use_wall).await?;
    assert_eq!(f.explorer.pack.items.belt[0], None);
    assert_eq!(f.explorer.item_set, rustcraft_survival::ItemSet::Current);
    assert_eq!(patch(&f, HERE), Some(Block::CobblestoneWall.state_id()));
    let (_, denied) = join(&host, CUTTER_PROTOCOL).await?;
    assert!(matches!(denied,Welcome::Rejected(s) if s.contains("masonry walls")));
    drop(new);
    host.shutdown().await?;
    let host = start(root, None, Mode::Survival).await?;
    let (_, denied) = join(&host, CUTTER_PROTOCOL).await?;
    assert!(matches!(denied,Welcome::Rejected(s) if s.contains("masonry walls")));
    assert!(host.player_names().await.is_empty());
    let (mut current, welcome) = join(&host, WALL_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let f = exchange(&mut current, Input::default()).await?;
    assert_eq!(patch(&f, HERE), Some(Block::CobblestoneWall.state_id()));
    assert!(f.explorer.pack.items.belt.contains(&Some(Stack::one(67))));
    drop(current);
    host.shutdown().await
}

#[tokio::test]
async fn wet_and_dry_wall_states_cross_chunk_borders_and_survive_server_reload() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut w = World::with_generator(51, Generator::EmeraldHighlands);
    let cells: Vec<_> = Block::ALL
        .iter()
        .copied()
        .filter(|b| b.launch_id() == 150)
        .enumerate()
        .map(|(i, b)| ([8 + i as i32, 115, 1], b))
        .collect();
    assert_eq!(cells.len(), 18);
    for (p, b) in &cells {
        w.set(p[0], p[1], p[2], *b);
    }
    w.set(15, 114, 4, Block::Stone);
    for first in [true, false] {
        let host = start(
            root,
            first.then(|| {
                let mut first = World::with_generator(51, Generator::EmeraldHighlands);
                std::mem::swap(&mut first, &mut w);
                first
            }),
            Mode::Creative,
        )
        .await?;
        let (_, reject) = join(&host, CUTTER_PROTOCOL).await?;
        assert!(matches!(reject,Welcome::Rejected(s) if s.contains("masonry walls")));
        let (mut web, welcome) = join(&host, WALL_PROTOCOL).await?;
        assert!(matches!(welcome, Welcome::Ready(_)));
        let (mut quic, _) =
            Client::connect(Target::direct(host.address, String::new()), "Wall", root).await?;
        host.with_realm(|r| {
            for peer in r.online.values_mut() {
                peer.relocate([15.5, 115., 4.5]);
            }
        })
        .await;
        for f in [
            exchange(&mut web, Input::default()).await?,
            quic.exchange(Input::default()).await?,
        ] {
            for &(p, b) in &cells {
                assert_eq!(patch(&f, p), Some(b.state_id()), "first={first} at {p:?}");
            }
        }
        drop((web, quic));
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn moving_a_guest_clear_of_a_widening_post_allows_the_same_build_across_a_seam() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut w = World::with_generator(51, Generator::MasonVillages);
    for x in 14..=17 {
        for z in -1..=3 {
            w.set(x, 114, z, Block::Stone);
        }
    }
    for z in -1..=1 {
        w.set(15, 116, z, Block::BrickWall);
    }
    w.set(16, 116, -1, Block::Stone);
    let guest = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    let host = start(root, Some(w), Mode::Survival).await?;
    let (mut web, welcome) = join(&host, WALL_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut builder, _) =
        Client::connect(Target::direct(host.address, String::new()), "Builder", root).await?;
    let wall = Stack::one(150);
    host.with_realm(|r| {
        for (&id, peer) in &mut r.online {
            let actor = r.explorers.get_mut(&id).unwrap();
            actor.reset_fall();
            if id == guest {
                // Against the old narrow run, just inside the projected T.
                peer.relocate([14.97, 115., 0.5]);
            } else {
                peer.relocate([16.5, 115., 2.5]);
                actor.pack.items.belt[0] = Some(wall);
            }
        }
    })
    .await;
    let input = Input {
        pitch: -0.1,
        ..command(Command::Use)
    };
    let f = builder.exchange(input).await?;
    assert_eq!(f.explorer.pack.items.belt[0], Some(wall));
    let before = exchange(&mut web, Input::default()).await?;
    assert_ne!(
        patch(&before, [16, 116, 0]),
        Some(Block::BrickWall.state_id())
    );
    host.with_realm(|r| {
        assert_eq!(
            r.layers[&Dimension::Overworld]
                .world
                .loaded_block([16, 116, 0]),
            Some(Block::Air)
        );
        r.online
            .get_mut(&guest)
            .unwrap()
            .relocate([14.95, 115., 0.5]);
    })
    .await;
    let f = builder.exchange(input).await?;
    assert_eq!(f.explorer.pack.items.belt[0], None);
    let after = exchange(&mut web, Input::default()).await?;
    for frame in [f, after] {
        assert_eq!(
            patch(&frame, [16, 116, 0]),
            Some(Block::BrickWall.state_id())
        );
    }
    drop((web, builder));
    host.shutdown().await
}
