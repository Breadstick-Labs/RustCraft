//! Real QUIC, browser and text clients, including a strict base-24 reader.
mod blocks;
mod garden;
mod joinery;
mod quarry;
mod shapes;
mod stonecutter;
mod switches;
mod timber;
mod walls;
use super::*;
use crate::{
    COLLECTION_PROTOCOL, EMERALD_PROTOCOL, PROTOCOL, Request, SCENE_PROTOCOL, VILLAGE_PROTOCOL,
    Welcome,
    client::{AgentClient, Client, Target},
    host::{Config, RunningHost},
};
use ed25519_dalek::SigningKey;
use futures_util::{SinkExt, StreamExt};
use rustcraft_survival::{Slot, Stack, creative, life::Body, progress::Mode};
use rustcraft_voxel::{Block, Generator, machines::Instrument};
use std::path::Path;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

async fn start(root: &Path, world: Option<World>, mode: Mode) -> Result<RunningHost> {
    let import = root.join("uplands.rcvox");
    if let Some(w) = &world {
        w.save(&import)?;
    }
    RunningHost::start_with_web(
        Config {
            bind: "127.0.0.1:0".parse()?,
            advertised: None,
            directory: None,
            name: "Mountain".into(),
            seed: "79".into(),
            folder: root.join("world"),
            import: world.map(|_| import),
            capacity: 4,
            code: String::new(),
            lan: false,
        },
        mode,
        true,
        Default::default(),
        Some("127.0.0.1:0".parse()?),
    )
    .await
}

async fn join(host: &RunningHost, protocol: u32) -> Result<(browser::Browser, Welcome)> {
    let mut req = format!("ws://{}", host.web_address.unwrap()).into_client_request()?;
    req.headers_mut()
        .insert("Origin", "https://rustcraft.breadsticklabs.com".parse()?);
    let (socket, _) = connect_async(req).await?;
    browser::authenticate_version(
        socket,
        &SigningKey::from_bytes(&[61; 32]),
        "Guest",
        "",
        protocol,
    )
    .await
}

async fn legacy(web: &mut browser::Browser, input: Input) -> Result<Frame> {
    web.send(Message::Binary(
        postcard::to_allocvec(&Request { input, chat: None })?.into(),
    ))
    .await?;
    let bytes = web.next().await.context("missing base frame")??.into_data();
    let (frame, tail): (Frame, _) = postcard::take_from_bytes(&bytes)?;
    assert!(tail.is_empty());
    assert!(
        frame
            .patches
            .iter()
            .flat_map(|p| &p.cells)
            .all(|&(_, s)| s < 938)
    );
    assert!(frame.notes.iter().all(|n| n.instrument != Instrument::Bit));
    Ok(frame)
}

fn command(c: Command) -> Input {
    Input {
        command: Some(c),
        ..Default::default()
    }
}

fn patch(frame: &Frame, [x, y, z]: [i32; 3]) -> Option<u16> {
    let c = ChunkPos::at(x, z);
    let index =
        (((y - frame.generator.min_y()) * 16 + z.rem_euclid(16)) * 16 + x.rem_euclid(16)) as u32;
    frame
        .patches
        .iter()
        .find(|p| (p.x, p.z) == (c.x, c.z))?
        .cells
        .iter()
        .find_map(|&(i, b)| (i == index).then_some(b))
}

#[tokio::test]
async fn emerald_admission_checks_the_overworld_before_join_even_while_away() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let legacy = World::with_generator(79, Generator::EmeraldHighlands);
    let host = start(root, Some(legacy), Mode::Survival).await?;
    assert_eq!(
        crate::previous_protocol(EMERALD_PROTOCOL),
        Some(VILLAGE_PROTOCOL)
    );
    for version in [
        PROTOCOL,
        COLLECTION_PROTOCOL,
        SCENE_PROTOCOL,
        VILLAGE_PROTOCOL,
    ] {
        let (_, rejection) = join(&host, version).await?;
        assert!(!rejection.protocol_rejected());
        assert!(matches!(rejection,Welcome::Rejected(s) if s.contains("Update RustCraft")));
    }
    let (_, unknown) = join(&host, PROTOCOL | (1 << 27)).await?;
    assert!(unknown.protocol_rejected());
    assert!(host.player_names().await.is_empty());
    let mut agent = AgentClient::connect(
        Target::direct(host.address, String::new()),
        "Reader",
        &root.join("reader"),
    )
    .await?;
    let text = agent.exchange(Some(&Default::default())).await?;
    let view: serde_json::Value = serde_json::from_str(&text)?;
    assert_eq!(view["screen"], "play");
    let (mut web, welcome) = join(&host, EMERALD_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(a) if a.generator==Generator::EmeraldHighlands));
    let request = || Request {
        input: Input::default(),
        chat: None,
    };
    assert!(
        browser::exchange_emerald(&mut web, request())
            .await?
            .explorer
            .journey
            .home_emeralds
    );
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|realm| {
        realm
            .explorers
            .get_mut(&id)
            .unwrap()
            .journey
            .teleported(Dimension::Nether);
        let layer = realm.layers.get_mut(&Dimension::Nether).unwrap();
        realm.online.get_mut(&id).unwrap().player = Player::at_spawn(&mut layer.world);
    })
    .await;
    drop((agent, web));
    host.shutdown().await?;
    let host = start(root, None, Mode::Survival).await?;
    assert!(
        matches!(join(&host,VILLAGE_PROTOCOL).await?.1,Welcome::Rejected(s) if s.contains("Update RustCraft"))
    );
    let (mut web, welcome) = join(&host, EMERALD_PROTOCOL).await?;
    assert!(matches!(welcome,Welcome::Ready(a) if a.generator==Generator::Nether));
    let f = browser::exchange_emerald(&mut web, request()).await?;
    assert!(f.explorer.journey.emerald_market(f.generator));
    drop(web);
    host.shutdown().await
}

#[tokio::test]
async fn emerald_ore_mined_in_place_replicates_and_keeps_its_reward_once() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let host = start(root, None, Mode::Survival).await?;
    let (mut miner, arrival) =
        Client::connect(Target::direct(host.address, String::new()), "Miner", root).await?;
    let mut world = World::with_generator(arrival.seed, arrival.generator);
    assert_eq!(arrival.seed, 79);
    host.console("give Miner 278 1").await?;
    // Take at least one tick at spawn before teleporting down to either mine.
    let spawn = miner.exchange(Input::default()).await?;
    assert_eq!(spawn.explorer.vitals.health, 20);
    assert_eq!(spawn.explorer.pack.items.belt[0], Some(Stack::one(278)));
    let mut saved = Default::default();
    let mut total = 0;
    for (site, grade) in [
        ([-269, 20, 30], Block::EmeraldOre),
        ([-246, 4, 41], Block::DeepslateEmeraldOre),
    ] {
        let [x, y, z] = site;
        assert_eq!(world.get(x, y, z), grade);
        host.with_realm(|realm| {
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            let w = &mut layer.world;
            assert_eq!(w.get(x, y, z), grade);
            assert_eq!(w.edited_block(site), None);
            layer.life.rules.spawn_animals = false;
            layer.life.rules.spawn_monsters = false;
            for dz in 0..=4 {
                w.set(x, y - 2, z + dz, Block::Stone);
                for dy in -1..=1 {
                    if dz != 0 || dy != 0 {
                        w.set(x, y + dy, z + dz, Block::Air);
                    }
                }
            }
            // As in Realm::teleport_to, clear the survival fall origin as
            // well as the player's motion before changing altitude.
            let (id, session) = realm.online.iter_mut().next().unwrap();
            realm.explorers.get_mut(id).unwrap().reset_fall();
            session.relocate([x as f32 + 0.5, y as f32 - 1., z as f32 + 3.5]);
        })
        .await;
        let arrived = miner.exchange(Input::default()).await?;
        assert_eq!(
            arrived.explorer.vitals.health, spawn.explorer.vitals.health,
            "{site:?}"
        );
        assert_eq!(arrived.explorer.pack.items.belt[0].unwrap().id, 278);
        let mut completed = false;
        for _ in 0..45 {
            let f = miner
                .exchange(Input {
                    edit: Some(Edit::Mine(site)),
                    ..Default::default()
                })
                .await?;
            if patch(&f, site) == Some(Block::Air.state_id()) {
                completed = true;
                break;
            }
        }
        assert!(completed);
        host.with_realm(|realm| {
            realm.online.values_mut().next().unwrap().relocate([
                x as f32 + 0.5,
                y as f32 - 1.,
                z as f32 + 0.5,
            ])
        })
        .await;
        total += 1;
        let mut picked = false;
        for _ in 0..35 {
            let f = miner.exchange(Input::default()).await?;
            if f.explorer.pack.items.belt[1]
                == Some(Stack {
                    count: total,
                    ..Stack::one(388)
                })
            {
                assert_eq!(
                    f.explorer.pack.items.belt[0].unwrap().damage(),
                    u16::from(total)
                );
                saved = (f.explorer.gear.levels, f.explorer.gear.progress);
                picked = true;
                break;
            }
        }
        assert!(picked);
    }
    assert_ne!(saved, (0, 0));
    drop(miner);
    host.shutdown().await?;
    let host = start(root, None, Mode::Survival).await?;
    let (mut miner, _) =
        Client::connect(Target::direct(host.address, String::new()), "Miner", root).await?;
    let f = miner.exchange(Input::default()).await?;
    assert_eq!(patch(&f, [-246, 4, 41]), Some(Block::Air.state_id()));
    assert_eq!(
        f.explorer.pack.items.belt[1],
        Some(Stack {
            count: 2,
            ..Stack::one(388)
        })
    );
    assert_eq!((f.explorer.gear.levels, f.explorer.gear.progress), saved);
    drop(miner);
    host.shutdown().await
}

#[tokio::test]
async fn emerald_legacy_peer_preserves_new_stacks_and_mixed_edits() -> Result<()> {
    use crate::client::Target;
    use Block::*;
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut world = World::with_generator(64, Generator::Uplands);
    for x in -2..=8 {
        for z in -2..=5 {
            for y in 114..=119 {
                world.set(x, y, z, if y == 114 { Stone } else { Air });
            }
        }
    }
    for (x, b) in [
        (0, NoteBlock),
        (1, DiamondBlock),
        (2, Chest),
        (3, EmeraldOre),
        (4, DeepslateEmeraldOre),
        (5, EmeraldBlock),
    ] {
        world.set(x, 116, 0, b);
    }
    world.set(0, 115, 0, EmeraldBlock);
    let host = start(root, Some(world), Mode::Creative).await?;
    let (mut old, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome,Welcome::Ready(a) if a.generator==Generator::Uplands));
    let (mut new, _) =
        Client::connect(Target::direct(host.address, String::new()), "Builder", root).await?;
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|realm| {
        for (key, peer) in &mut realm.online {
            peer.relocate([if key == &id { 5.5 } else { 0.5 }, 115., 3.5]);
        }
        assert!(realm.give(id, Stack::one(388)).is_err());
        realm
            .layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .life
            .drop_stack([5.5, 115., 3.5], Stack::one(388));
    })
    .await;
    host.console("give Builder 388 1").await?;
    let frame = legacy(&mut old, Input::default()).await?;
    assert!(
        frame
            .chat
            .iter()
            .any(|msg| msg.contains("Update RustCraft"))
    );
    assert_eq!(patch(&frame, [1, 116, 0]), Some(DiamondBlock.state_id()));
    assert_eq!(frame.peers[0].held, Some(Stack::one(388)));
    assert!(
        frame
            .entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(388)))
    );
    let current = new.exchange(Input::default()).await?;
    for (x, b) in [(3, EmeraldOre), (4, DeepslateEmeraldOre), (5, EmeraldBlock)] {
        assert_eq!(patch(&frame, [x, 116, 0]), Some(Stone.state_id()));
        assert_eq!(patch(&current, [x, 116, 0]), Some(b.state_id()));
    }
    let played = new.exchange(command(Command::Use)).await?;
    assert_eq!(played.notes.last().unwrap().instrument, Instrument::Bit);
    let heard = legacy(&mut old, command(Command::PickBlock)).await?;
    assert_eq!(heard.notes.last().unwrap().instrument, Instrument::Harp);
    assert!(heard.chat.is_empty());
    let miss = legacy(
        &mut old,
        Input {
            edit: Some(Edit::Mine([5, 116, 0])),
            ..Default::default()
        },
    )
    .await?;
    assert!(miss.explorer.pack.items.belt[0].is_none());
    let i = creative::PALETTE
        .iter()
        .position(|&(id, _)| id == 388)
        .unwrap() as u16;
    for cmd in [
        Command::Inventory,
        Command::CreativeSlot(i),
        Command::CreativeAssign(i, 0),
        Command::CreativePick(i, false),
        Command::CatalogSlot {
            slot: 0,
            index: Some(i),
            expected: None,
        },
        Command::Close,
    ] {
        let a = legacy(&mut old, command(cmd)).await?.explorer;
        assert_eq!(a.pack.items, Default::default());
        assert!(a.pack.cursor.is_none());
    }
    host.with_realm(|realm| {
        let layer = &realm.layers[&Dimension::Overworld];
        assert_eq!(layer.world.edited_block([5, 116, 0]), Some(EmeraldBlock));
        assert!(
            layer
                .life
                .entities
                .iter()
                .any(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(388)))
        );
        for peer in realm.online.values_mut() {
            peer.relocate([2.5, 115., 3.5]);
        }
    })
    .await;
    let open = command(Command::Use);
    assert!(legacy(&mut old, open).await?.chest.is_some());
    assert!(new.exchange(open).await?.chest.is_some());
    let stored = new
        .exchange(command(Command::QuickMove(Slot::Belt(0))))
        .await?;
    assert_eq!(stored.chest.unwrap()[0], Some(Stack::one(388)));
    for cmd in [
        Command::QuickMove(Slot::Chest(0)),
        Command::Click(Slot::Chest(0), false),
        Command::MoveStack(Slot::Chest(0), Slot::Belt(0)),
        Command::SwapBelt(Slot::Chest(0), 0),
    ] {
        let protected = legacy(&mut old, command(cmd)).await?;
        assert_eq!(protected.chest.unwrap()[0], Some(Stack::one(388)));
        assert_eq!(protected.explorer.pack.items, Default::default());
        assert!(protected.explorer.pack.cursor.is_none());
    }
    // Closing a protected window must not expose a different path via
    // Creative's instantaneous block break.
    legacy(&mut old, command(Command::Close)).await?;
    legacy(
        &mut old,
        Input {
            edit: Some(Edit::Mine([2, 116, 0])),
            ..Default::default()
        },
    )
    .await?;
    let reopened = legacy(&mut old, open).await?;
    assert_eq!(reopened.chest.unwrap()[0], Some(Stack::one(388)));
    let after = new
        .exchange(command(Command::QuickMove(Slot::Chest(0))))
        .await?;
    assert_eq!(after.explorer.pack.items.belt[0], Some(Stack::one(388)));
    drop((new, old));
    host.shutdown().await?;
    // Simulate the same identity returning with a newer client, using a
    // modern stack, then trying to downgrade again after another restart.
    let host = start(root, None, Mode::Creative).await?;
    let (mut web, joined) = join(&host, EMERALD_PROTOCOL).await?;
    assert!(matches!(joined, Welcome::Ready(_)));
    host.console("give Guest 144 5").await?;
    let got = browser::exchange_emerald(
        &mut web,
        Request {
            input: Input::default(),
            chat: None,
        },
    )
    .await?;
    assert!(!got.explorer.journey.home_emeralds);
    assert!(
        got.explorer
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .any(|s| s.id == 144 && s.count == 5)
    );
    drop(web);
    host.shutdown().await?;
    let host = start(root, None, Mode::Creative).await?;
    assert!(
        matches!(join(&host,PROTOCOL).await?.1,Welcome::Rejected(msg) if msg.contains("Update RustCraft"))
    );
    let (mut web, joined) = join(&host, EMERALD_PROTOCOL).await?;
    assert!(matches!(joined, Welcome::Ready(_)));
    let kept = browser::exchange_emerald(
        &mut web,
        Request {
            input: Input::default(),
            chat: None,
        },
    )
    .await?;
    assert_eq!(kept.explorer.pack.items, got.explorer.pack.items);
    drop(web);
    host.shutdown().await
}

#[tokio::test]
async fn legacy_player_can_pick_up_a_diamond_but_cannot_claim_an_emerald() -> Result<()> {
    use crate::client::Target;
    use Block::*;
    let dir = tempfile::tempdir()?;
    let mut world = World::with_generator(64, Generator::Uplands);
    for z in -1..=5 {
        for x in -1..=2 {
            for y in 114..=119 {
                world.set(x, y, z, if y == 114 { Stone } else { Air });
            }
        }
    }
    world.set(0, 116, 0, Furnace);
    let host = start(dir.path(), Some(world), Mode::Survival).await?;
    let (mut old, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut new, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Smith",
        dir.path(),
    )
    .await?;
    for id in [142, 143, 144, 388] {
        let denied = host
            .console(&format!("give Guest {id} 1"))
            .await
            .unwrap_err();
        assert!(denied.to_string().contains("emerald-capable"));
    }
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|realm| {
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .relocate([0.5, 115., 3.5]);
        let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
        for item in [142, 143, 144, 388, 264] {
            life.drop_stack([0.5, 115., 3.5], Stack::one(item));
        }
    })
    .await;
    // Wait beyond the normal pickup delay with all five drops in reach.
    let mut f = legacy(&mut old, Input::default()).await?;
    let start = f.simulation_clock;
    for _ in 0..14 {
        f = legacy(&mut old, Input::default()).await?;
    }
    assert!(f.simulation_clock >= start + 10);
    assert_eq!(f.explorer.pack.items.belt[0], Some(Stack::one(264)));
    for item in [142, 143, 144, 388] {
        assert!(
            f.entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(s) if s.id == item))
        );
    }
    let items = f.explorer.pack.items;
    assert_eq!(items.belt.iter().flatten().count(), 1);
    assert!(!items.bag.iter().flatten().any(|s| s.is_emerald()));
    for c in [
        Command::Inventory,
        Command::Click(Slot::CraftResult, false),
        Command::QuickMove(Slot::CraftResult),
        Command::Close,
    ] {
        let got = legacy(&mut old, command(c)).await?.explorer.pack;
        assert_eq!(got.items, items);
        assert!(got.cursor.is_none());
    }
    host.console("give Smith 143 1").await?;
    host.console("give Smith 263 1").await?;
    host.with_realm(|realm| {
        for peer in realm.online.values_mut() {
            peer.relocate([0.5, 115., 1.5]);
        }
    })
    .await;
    let open = command(Command::Use);
    assert!(legacy(&mut old, open).await?.furnace.is_some());
    assert!(new.exchange(open).await?.furnace.is_some());
    for i in [0, 1] {
        new.exchange(command(Command::QuickMove(Slot::Belt(i))))
            .await?;
    }
    let denied = legacy(&mut old, command(Command::QuickMove(Slot::SmeltInput))).await?;
    assert_eq!(denied.furnace.unwrap().input, Some(Stack::one(143)));
    host.with_realm(|realm| {
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        for _ in 0..200 {
            layer.life.tick(&mut layer.world, &[[0.5, 115., 1.5]]);
        }
    })
    .await;
    for c in [
        Command::TakeOutput(Slot::SmeltResult),
        Command::QuickMove(Slot::SmeltResult),
        Command::Click(Slot::SmeltResult, false),
        Command::MoveStack(Slot::SmeltResult, Slot::Belt(0)),
        Command::SwapBelt(Slot::SmeltResult, 1),
    ] {
        let got = legacy(&mut old, command(c)).await?;
        assert_eq!(got.furnace.unwrap().output, Some(Stack::one(388)));
        assert_eq!(got.explorer.pack.items, items);
        assert!(got.explorer.pack.cursor.is_none());
    }
    let claimed = new
        .exchange(command(Command::QuickMove(Slot::SmeltResult)))
        .await?;
    assert!(claimed.furnace.unwrap().output.is_none());
    assert!(
        claimed
            .explorer
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .any(|s| s.id == 388)
    );
    drop((old, new));
    host.shutdown().await
}
