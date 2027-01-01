//! Matching QUIC, browser and text clients on new and historical terrain.
mod blocks;
mod books;
mod bridge;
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
    PROTOCOL, Request, Welcome,
    client::{AgentClient, Client, Target},
    host::{Config, RunningHost},
};
use ed25519_dalek::SigningKey;
use rustcraft_survival::{Slot, Stack, creative, life::Body, progress::Mode};
use rustcraft_voxel::{Block, Generator, machines::Instrument};
use std::path::Path;
use tokio_tungstenite::{connect_async, tungstenite::client::IntoClientRequest};

async fn start(root: &Path, world: Option<World>, mode: Mode) -> Result<RunningHost> {
    let import = root.join("uplands.rcvox");
    if let Some(w) = &world {
        w.save(&import)?;
    }
    RunningHost::start_with_web(
        Config {
            bind: "127.0.0.1:0".parse()?,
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
    join_with_registry(
        host,
        protocol,
        rustcraft_survival::wire_fingerprint().to_vec(),
    )
    .await
}

async fn join_with_registry(
    host: &RunningHost,
    protocol: u32,
    registry: Vec<u8>,
) -> Result<(browser::Browser, Welcome)> {
    let mut req = format!("ws://{}", host.web_address.unwrap()).into_client_request()?;
    req.headers_mut()
        .insert("Origin", "https://rustcraft.breadsticklabs.com".parse()?);
    let (socket, _) = connect_async(req).await?;
    browser::authenticate_registry(
        socket,
        &SigningKey::from_bytes(&[61; 32]),
        "Guest",
        "",
        protocol,
        registry,
    )
    .await
}

async fn reply(web: &mut browser::Browser, input: Input) -> Result<Frame> {
    browser::exchange(web, Request { input, chat: None }).await
}

fn version_mismatch(welcome: Welcome) {
    let Welcome::Rejected(reason) = welcome else {
        panic!("incompatible client admitted");
    };
    assert!(reason.contains("version mismatch"), "{reason}");
}

async fn reject_both(host: &RunningHost, root: &Path, protocol: u32) -> Result<()> {
    let before = host
        .with_realm(|r| (r.explorers.len(), r.offline.len()))
        .await;
    version_mismatch(join(host, protocol).await?.1);
    let (_, welcome) = Client::connect_version(
        Target::direct(host.address, String::new()),
        &root.join("incompatible"),
        protocol,
    )
    .await?;
    version_mismatch(welcome);
    assert!(host.player_names().await.is_empty());
    host.with_realm(|r| {
        assert!(r.online.is_empty());
        assert_eq!((r.explorers.len(), r.offline.len()), before);
    })
    .await;
    Ok(())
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
async fn incompatible_registry_never_creates_an_explorer() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let host = start(
        root,
        Some(World::with_generator(79, Generator::EmeraldHighlands)),
        Mode::Survival,
    )
    .await?;
    let mut wrong = rustcraft_survival::wire_fingerprint();
    wrong[7] ^= 1;
    for registry in [wrong.to_vec(), vec![], vec![0; 33]] {
        let (_, rejected) = join_with_registry(&host, PROTOCOL, registry.clone()).await?;
        assert!(
            matches!(rejected, Welcome::Rejected(reason) if reason.contains("registry mismatch"))
        );
        for protocol in [
            PROTOCOL,
            crate::wire::COMPACT_PROTOCOL,
            crate::wire::AGENT_PROTOCOL,
        ] {
            let (_, rejected) = Client::connect_registry(
                Target::direct(host.address, String::new()),
                &root.join("incompatible"),
                protocol,
                registry.clone(),
            )
            .await?;
            assert!(
                matches!(rejected, Welcome::Rejected(reason) if reason.contains("registry mismatch"))
            );
        }
    }
    // An earlier hello uses an empty legacy ticket. Report revision first.
    version_mismatch(join_with_registry(&host, PROTOCOL - 1, vec![]).await?.1);
    host.with_realm(|r| {
        assert!(r.online.is_empty() && r.explorers.is_empty() && r.offline.is_empty());
    })
    .await;
    host.shutdown().await
}

#[tokio::test]
async fn emerald_home_and_nether_return_require_matching_clients() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let world = World::with_generator(79, Generator::EmeraldHighlands);
    let host = start(root, Some(world), Mode::Survival).await?;
    for version in [
        24,             // pre-preview graphics
        24 | (1 << 31), // pre-preview text
        PROTOCOL - 1,
        crate::wire::COMPACT_PROTOCOL - 1,
        crate::wire::AGENT_PROTOCOL - 1,
        PROTOCOL + 1,
        PROTOCOL ^ (1 << 8), // different block count
        PROTOCOL | (1 << 27),
        crate::wire::COMPACT_PROTOCOL ^ (1 << 8),
        crate::wire::AGENT_PROTOCOL ^ (1 << 8),
        crate::wire::AGENT_PROTOCOL | (1 << 7),
    ] {
        reject_both(&host, root, version).await?;
    }
    for native in [crate::wire::COMPACT_PROTOCOL, crate::wire::AGENT_PROTOCOL] {
        version_mismatch(join(&host, native).await?.1);
    }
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
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(a) if a.generator==Generator::EmeraldHighlands));
    assert!(
        reply(&mut web, Input::default())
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
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome,Welcome::Ready(a) if a.generator==Generator::Nether));
    let f = reply(&mut web, Input::default()).await?;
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
        ([195, 26, 4], Block::EmeraldOre),
        ([217, -3, 29], Block::DeepslateEmeraldOre),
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
    assert_eq!(patch(&f, [217, -3, 29]), Some(Block::Air.state_id()));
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
async fn emerald_edits_notes_and_shared_chest_survive_matching_rejoins() -> Result<()> {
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
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome,Welcome::Ready(a) if a.generator==Generator::Uplands));
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Builder", root).await?;
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|realm| {
        for (key, peer) in &mut realm.online {
            peer.relocate([if key == &id { 5.5 } else { 0.5 }, 115., 3.5]);
        }
        realm
            .layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .life
            .drop_stack([7.5, 115., 3.5], Stack::one(388));
    })
    .await;
    host.console("give Builder 388 1").await?;
    let frame = reply(&mut web, Input::default()).await?;
    assert_eq!(patch(&frame, [1, 116, 0]), Some(DiamondBlock.state_id()));
    assert_eq!(frame.peers[0].held, Some(Stack::one(388)));
    assert!(
        frame
            .entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(388)))
    );
    let current = native.exchange(Input::default()).await?;
    for (x, b) in [(3, EmeraldOre), (4, DeepslateEmeraldOre), (5, EmeraldBlock)] {
        assert_eq!(patch(&frame, [x, 116, 0]), Some(b.state_id()));
        assert_eq!(patch(&current, [x, 116, 0]), Some(b.state_id()));
    }
    let played = native.exchange(command(Command::Use)).await?;
    assert_eq!(played.notes.last().unwrap().instrument, Instrument::Bit);
    let heard = reply(&mut web, command(Command::PickBlock)).await?;
    assert_eq!(heard.notes.last().unwrap().instrument, Instrument::Bit);
    assert_eq!(heard.explorer.pack.items.belt[0], Some(Stack::one(144)));
    let i = creative::PALETTE
        .iter()
        .position(|&(id, _)| id == 388)
        .unwrap() as u16;
    reply(&mut web, command(Command::Inventory)).await?;
    let selected = reply(&mut web, command(Command::CreativeSlot(i))).await?;
    assert_eq!(
        selected.explorer.pack.items.belt[0],
        creative::stack(i.into())
    );
    reply(&mut web, command(Command::Close)).await?;
    host.with_realm(|realm| {
        let layer = &realm.layers[&Dimension::Overworld];
        assert_eq!(layer.world.edited_block([5, 116, 0]), Some(EmeraldBlock));
        for peer in realm.online.values_mut() {
            peer.relocate([2.5, 115., 3.5]);
        }
    })
    .await;
    let open = command(Command::Use);
    assert!(reply(&mut web, open).await?.chest.is_some());
    assert!(native.exchange(open).await?.chest.is_some());
    let stored = native
        .exchange(command(Command::QuickMove(Slot::Belt(0))))
        .await?;
    assert_eq!(stored.chest.unwrap()[0], Some(Stack::one(388)));
    let taken = reply(&mut web, command(Command::Click(Slot::Chest(0), false))).await?;
    assert_eq!(taken.explorer.pack.cursor, Some(Stack::one(388)));
    assert!(taken.chest.unwrap()[0].is_none());
    assert!(native.exchange(Input::default()).await?.chest.unwrap()[0].is_none());
    let returned = reply(&mut web, command(Command::Click(Slot::Chest(0), false))).await?;
    assert!(returned.explorer.pack.cursor.is_none());
    assert_eq!(returned.chest.unwrap()[0], Some(Stack::one(388)));
    let after = native
        .exchange(command(Command::QuickMove(Slot::Chest(0))))
        .await?;
    assert_eq!(after.explorer.pack.items.belt[0], Some(Stack::one(388)));
    drop((native, web));
    host.shutdown().await?;
    let host = start(root, None, Mode::Creative).await?;
    let (mut web, joined) = join(&host, PROTOCOL).await?;
    assert!(matches!(joined, Welcome::Ready(_)));
    host.console("give Guest 144 5").await?;
    let got = reply(&mut web, Input::default()).await?;
    assert_eq!(got.explorer.pack.items.belt[0], creative::stack(i.into()));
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
    let (mut web, joined) = join(&host, PROTOCOL).await?;
    assert!(matches!(joined, Welcome::Ready(_)));
    let kept = reply(&mut web, Input::default()).await?;
    assert_eq!(kept.explorer.pack.items, got.explorer.pack.items);
    drop(web);
    host.shutdown().await
}

#[tokio::test]
async fn browser_collects_diamond_and_emerald_drops_and_shares_native_furnace() -> Result<()> {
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
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut native, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Smith",
        dir.path(),
    )
    .await?;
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
    let mut f = reply(&mut web, Input::default()).await?;
    let start = f.simulation_clock;
    for _ in 0..14 {
        f = reply(&mut web, Input::default()).await?;
    }
    assert!(f.simulation_clock >= start + 10);
    let items = f.explorer.pack.items;
    assert_eq!(items.belt.iter().flatten().count(), 5);
    for item in [142, 143, 144, 388, 264] {
        assert!(items.belt.contains(&Some(Stack::one(item))));
        assert!(
            !f.entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(s) if s.id == item))
        );
    }
    for c in [
        Command::Inventory,
        Command::Click(Slot::CraftResult, false),
        Command::QuickMove(Slot::CraftResult),
        Command::Close,
    ] {
        let got = reply(&mut web, command(c)).await?.explorer.pack;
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
    assert!(reply(&mut web, open).await?.furnace.is_some());
    assert!(native.exchange(open).await?.furnace.is_some());
    for i in [0, 1] {
        native
            .exchange(command(Command::QuickMove(Slot::Belt(i))))
            .await?;
    }
    let loaded = reply(&mut web, Input::default()).await?;
    assert_eq!(loaded.furnace.unwrap().input, Some(Stack::one(143)));
    host.with_realm(|realm| {
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        for _ in 0..200 {
            layer.life.tick(&mut layer.world, &[[0.5, 115., 1.5]]);
        }
    })
    .await;
    let ready = reply(&mut web, Input::default()).await?;
    assert_eq!(ready.furnace.unwrap().output, Some(Stack::one(388)));
    let claimed = native
        .exchange(command(Command::QuickMove(Slot::SmeltResult)))
        .await?;
    assert!(claimed.furnace.unwrap().output.is_none());
    assert!(
        claimed
            .explorer
            .pack
            .items
            .belt
            .contains(&Some(Stack::one(388)))
    );
    let after = reply(&mut web, command(Command::QuickMove(Slot::SmeltResult))).await?;
    assert!(after.furnace.unwrap().output.is_none());
    assert_eq!(after.explorer.pack.items, items);
    drop((web, native));
    host.shutdown().await
}
