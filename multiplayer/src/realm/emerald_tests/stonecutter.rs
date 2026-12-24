//! Signed clients use the same cutter with private inputs and inventories.
use super::*;
use crate::agent::{Action, Verb};
use rustcraft_survival::stonecutting::{Cut, Target as Destination};

const SITE: [i32; 3] = [130, 72, 92];
fn stack(id: u16, count: u8) -> Stack {
    Stack {
        count,
        ..Stack::one(id)
    }
}
fn visit(west: bool) -> Input {
    Input {
        yaw: if west {
            -std::f32::consts::FRAC_PI_2
        } else {
            std::f32::consts::PI
        },
        pitch: -0.86,
        ..command(Command::Use)
    }
}
fn choose(input: Stack, result: Stack) -> Input {
    command(Command::Cut(Cut {
        station: SITE,
        input,
        result,
        target: Destination::Cursor,
    }))
}
#[track_caller]
fn restored(frame: &Frame, stone: u8, slabs: u8) {
    let a = &frame.explorer;
    assert_eq!(a.station, Station::Closed);
    assert!(a.pack.cursor.is_none() && a.pack.grid.slots.iter().all(Option::is_none));
    let all = |id| {
        a.pack
            .items
            .belt
            .iter()
            .chain(&a.pack.items.bag)
            .flatten()
            .filter(|s| s.id == id)
            .map(|s| u16::from(s.count))
            .sum::<u16>()
    };
    assert_eq!((all(1), all(44)), (u16::from(stone), u16::from(slabs)));
}

#[tokio::test]
async fn the_village_saw_preserves_each_clients_private_work_across_restart() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let host = start(
        root,
        Some(World::with_generator(15, Generator::MasonVillages)),
        Mode::Survival,
    )
    .await?;
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(a) if a.generator==Generator::MasonVillages));
    let (mut client, arrival) =
        Client::connect(Target::direct(host.address, String::new()), "Mason", root).await?;
    let mut mirror = World::with_generator(arrival.seed, arrival.generator);
    assert_eq!(mirror.get(130, 72, 92), Block::Stonecutter);
    let web_id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|r| {
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        assert_eq!(layer.world.get(130, 72, 92), Block::Stonecutter);
        assert_eq!(layer.world.edited_block(SITE), None);
        use rustcraft_survival::life::{Body, Creature};
        layer
            .life
            .entity([130.5, 72., 95.5], Body::Creature(Creature::Horse), 28);
        for (&key, peer) in &mut r.online {
            let a = r.explorers.get_mut(&key).unwrap();
            a.reset_fall();
            let guest = key == web_id;
            peer.relocate(if guest {
                [130.5, 72., 91.5]
            } else {
                [131.5, 72., 92.5]
            });
            a.pack.items.belt[0] = Some(stack(1, if guest { 7 } else { 5 }));
        }
    })
    .await;
    let open = Station::Stonecutter(SITE);
    assert_eq!(client.exchange(visit(true)).await?.explorer.station, open);
    assert_eq!(reply(&mut web, visit(false)).await?.explorer.station, open);
    let insert = command(Command::QuickMove(Slot::Belt(0)));
    let guest = reply(&mut web, insert).await?;
    let native = client.exchange(insert).await?;
    for frame in [&native, &guest] {
        assert!(!frame.horses.animals.is_empty());
    }
    let mine = stack(1, 5);
    let pairs = stack(44, 2);
    assert_eq!(native.explorer.pack.grid.slots[0], Some(mine));
    assert_eq!(guest.explorer.pack.grid.slots[0], Some(stack(1, 7)));
    for bad in [
        choose(mine, stack(44, 64)),
        choose(stack(1, 7), pairs),
        choose(mine, Stack::one(149)),
    ] {
        let frame = client.exchange(bad).await?;
        assert_eq!(frame.explorer.pack.grid.slots[0], Some(mine));
        assert!(frame.explorer.pack.cursor.is_none());
    }
    for _ in 0..2 {
        let frame = client.exchange(choose(mine, pairs)).await?;
        assert_eq!(frame.explorer.pack.grid.slots[0], Some(stack(1, 4)));
        assert_eq!(frame.explorer.pack.cursor, Some(pairs));
    }
    let guest = reply(&mut web, choose(stack(1, 7), pairs)).await?;
    assert_eq!(guest.explorer.pack.grid.slots[0], Some(stack(1, 6)));
    assert_eq!(guest.explorer.pack.cursor, Some(pairs));
    restored(&reply(&mut web, command(Command::Close)).await?, 6, 2);
    // Leave QUIC mid-cut with material in both cursor and cutter input.
    drop((client, web));
    host.shutdown().await?;
    let host = start(root, None, Mode::Survival).await?;
    let (mut client, arrival) =
        Client::connect(Target::direct(host.address, String::new()), "Mason", root).await?;
    assert_eq!(arrival.generator, Generator::MasonVillages);
    let after = client.exchange(Input::default()).await?;
    assert!(!after.horses.animals.is_empty());
    restored(&after, 4, 2);
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    restored(&reply(&mut web, Input::default()).await?, 6, 2);
    host.with_realm(|r| {
        r.explorers
            .get_mut(&web_id)
            .unwrap()
            .journey
            .teleported(Dimension::Nether);
        let layer = r.layers.get_mut(&Dimension::Nether).unwrap();
        r.online.get_mut(&web_id).unwrap().player = Player::at_spawn(&mut layer.world);
    })
    .await;
    drop((client, web));
    host.shutdown().await?;
    let host = start(root, None, Mode::Survival).await?;
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome,Welcome::Ready(a) if a.generator==Generator::Nether));
    restored(&reply(&mut web, Input::default()).await?, 6, 2);
    drop(web);
    host.shutdown().await
}

async fn text(client: &mut AgentClient, a: Action) -> Result<serde_json::Value> {
    Ok(serde_json::from_str(&client.exchange(Some(&a)).await?)?)
}

#[tokio::test]
async fn text_player_chooses_a_quantity_from_authoritative_slots() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let host = start(
        root,
        Some(World::with_generator(15, Generator::MasonVillages)),
        Mode::Survival,
    )
    .await?;
    let mut agent =
        AgentClient::connect(Target::direct(host.address, String::new()), "Carver", root).await?;
    host.with_realm(|r| {
        let (id, peer) = r.online.iter_mut().next().unwrap();
        let a = r.explorers.get_mut(id).unwrap();
        a.pack.items.belt[0] = Some(stack(1, 3));
        a.reset_fall();
        peer.relocate([131.5, 72., 92.5]);
        peer.player.yaw = 0.;
        peer.player.pitch = 0.;
    })
    .await;
    let f = text(
        &mut agent,
        Action {
            action: Verb::Use,
            turn: -90.,
            tilt: -49.,
            ..Default::default()
        },
    )
    .await?;
    assert_eq!(f["screen"], "stonecutter", "{f}");
    assert!(f["slots"].get("grid1").is_none());
    assert!(f["slots"].get("result").is_none());
    let click = |name: &str| Action {
        action: Verb::Click,
        target: name.into(),
        ..Default::default()
    };
    text(&mut agent, click("belt1")).await?;
    let f = text(&mut agent, click("input")).await?;
    assert_eq!(f["choices"].as_array().unwrap().len(), 11);
    assert_eq!(f["choices"][1]["name"], "Stone Slab ×2");
    assert_eq!(f["choices"][1]["index"], 2);
    let f = text(
        &mut agent,
        Action {
            action: Verb::Choose,
            index: Some(2),
            ..Default::default()
        },
    )
    .await?;
    assert_eq!(f["slots"]["input"], "Stone ×2");
    assert_eq!(f["cursor"], "Stone Slab ×2");
    text(
        &mut agent,
        Action {
            action: Verb::Close,
            ..Default::default()
        },
    )
    .await?;
    drop(agent);
    host.shutdown().await
}

#[tokio::test]
async fn stonecutters_on_older_terrain_can_be_used_shared_and_crafted() -> Result<()> {
    use crate::client::Target;
    use Block::*;
    use Command::*;
    use Slot::{Belt, CraftResult};
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut w = World::with_generator(42, Generator::EmeraldHighlands);
    for x in -2..=10 {
        for z in -1..=5 {
            for y in 114..=119 {
                w.set(x, y, z, if y == 114 { Stone } else { Air });
            }
        }
    }
    let saws = [
        Stonecutter,
        StonecutterEast,
        StonecutterSouth,
        StonecutterWest,
    ];
    for (x, b) in saws.into_iter().enumerate() {
        w.set(x as i32, 116, 0, b);
    }
    for (x, b) in [
        (4, Block::Chest),
        (5, CraftingTable),
        (6, UpperBlueConcreteSlab),
        (7, NoteBlock),
    ] {
        w.set(x, 116, 0, b);
    }
    w.set(7, 115, 0, WhiteWoolSlab.slab().unwrap().double);
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    let host = start(root, Some(w), Mode::Creative).await?;
    let (mut web, joined) = join(&host, PROTOCOL).await?;
    assert!(matches!(joined, Welcome::Ready(_)));
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Maker", root).await?;
    let cutter = Stack::one(149);
    host.with_realm(|r| {
        for (&key, peer) in &mut r.online {
            peer.relocate([if key == id { 0.5 } else { 7.5 }, 115., 3.5]);
        }
        r.layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .life
            .drop_stack([2.5, 115., 3.5], cutter);
    })
    .await;
    host.console("give Maker 149 1").await?;
    let original = native.exchange(Input::default()).await?;
    let note = native.exchange(command(Use)).await?;
    assert_eq!(note.notes.last().unwrap().instrument, Instrument::Guitar);
    let f = reply(&mut web, Input::default()).await?;
    assert_eq!(f.peers[0].held, Some(cutter));
    assert!(
        f.entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s==cutter))
    );
    assert_eq!(f.notes.last().unwrap().instrument, Instrument::Guitar);
    assert_eq!(
        patch(&f, [6, 116, 0]),
        Some(UpperBlueConcreteSlab.state_id())
    );
    for (x, b) in saws.into_iter().enumerate() {
        let pos = [x as i32, 116, 0];
        assert_eq!(patch(&f, pos), Some(b.state_id()));
        assert_eq!(patch(&original, pos), Some(b.state_id()));
    }
    let opened = reply(
        &mut web,
        Input {
            pitch: -0.1,
            ..command(Use)
        },
    )
    .await?;
    assert_eq!(opened.explorer.station, Station::Stonecutter([0, 116, 0]));
    reply(&mut web, command(Close)).await?;
    host.with_realm(|r| {
        for peer in r.online.values_mut() {
            peer.relocate([4.5, 115., 3.5]);
        }
    })
    .await;
    assert!(reply(&mut web, command(Use)).await?.chest.is_some());
    assert!(native.exchange(command(Use)).await?.chest.is_some());
    let store = native.exchange(command(QuickMove(Belt(0)))).await?;
    assert_eq!(store.chest.unwrap()[0], Some(cutter));
    let taken = reply(&mut web, command(QuickMove(Slot::Chest(0)))).await?;
    assert!(taken.chest.unwrap()[0].is_none());
    assert!(
        taken
            .explorer
            .pack
            .items
            .belt
            .iter()
            .chain(&taken.explorer.pack.items.bag)
            .any(|s| *s == Some(cutter))
    );
    assert!(native.exchange(Input::default()).await?.chest.unwrap()[0].is_none());
    reply(&mut web, command(Close)).await?;
    host.with_realm(|r| r.online.get_mut(&id).unwrap().relocate([5.5, 115., 3.5]))
        .await;
    let f = reply(&mut web, command(Use)).await?;
    assert_eq!(f.explorer.station, Station::Table([5, 116, 0]));
    host.with_realm(|r| {
        let grid = &mut r.explorers.get_mut(&id).unwrap().pack.grid;
        grid.slots[1] = Some(Stack::one(265));
        grid.slots[3..6].fill(Some(Stack::one(1)));
        assert_eq!(grid.result(true), Some(cutter));
    })
    .await;
    let made = reply(&mut web, command(TakeOutput(CraftResult))).await?;
    assert!(made.explorer.pack.grid.slots.iter().all(Option::is_none));
    assert_eq!(made.explorer.pack.cursor, Some(cutter));
    let closed = reply(&mut web, command(Close)).await?;
    assert!(closed.explorer.pack.cursor.is_none());
    let count = |f: &Frame| {
        let items = &f.explorer.pack.items;
        items
            .belt
            .iter()
            .chain(&items.bag)
            .flatten()
            .filter(|s| s.id == cutter.id)
            .map(|s| u16::from(s.count))
            .sum::<u16>()
    };
    assert_eq!(count(&closed), 2);
    drop((web, native));
    host.shutdown().await?;
    let host = start(root, None, Mode::Creative).await?;
    let (mut latest, joined) = join(&host, PROTOCOL).await?;
    assert!(matches!(joined, Welcome::Ready(_)));
    let restored = reply(&mut latest, Input::default()).await?;
    assert_eq!(restored.explorer.pack.items, closed.explorer.pack.items);
    host.console("give Guest 149 1").await?;
    let given = reply(&mut latest, Input::default()).await?;
    assert_eq!(count(&given), 3);
    drop(latest);
    host.shutdown().await
}

#[test]
fn material_save_guard_keeps_the_previous_wire_shape() -> Result<()> {
    let item = stack(149, 6);
    let bytes = postcard::to_allocvec(&item)?;
    assert_eq!(bytes, postcard::to_allocvec(&(149_u16, 0_u64, 6_u8))?);
    assert_eq!(postcard::from_bytes::<Stack>(&bytes)?, item);
    Ok(())
}
