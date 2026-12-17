//! Observe each color in flight and at rest through a real second QUIC connection.
use anyhow::Result;
use rustcraft_net::{
    Edit, Frame, Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{
    Stack, creative,
    life::{Body, Command},
    progress::Mode,
};
use rustcraft_voxel::{Block, ChunkPos, World, player::Player};

fn apply(world: &mut World, frame: Frame) {
    for patch in frame.patches {
        let edits: Vec<_> = patch
            .cells
            .into_iter()
            .map(|(idx, id)| (idx, Block::from_state_id(id).unwrap()))
            .collect();
        assert!(world.apply_edits(
            ChunkPos {
                x: patch.x,
                z: patch.z
            },
            &edits
        ));
    }
}

fn face(player: &Player, [x, y, z]: [i32; 3], height: f32) -> Input {
    let aim = glam::Vec3::new(x as f32 + 0.5, y as f32 + height, z as f32 + 0.5) - player.eye();
    Input {
        yaw: aim.x.atan2(-aim.z),
        pitch: aim.y.atan2(aim.x.hypot(aim.z)),
        ..Default::default()
    }
}

fn room(folder: &std::path::Path) -> Result<(Config, i32)> {
    let seed = 64;
    let y = rustcraft_voxel::spawn(seed)[1];
    let mut world = World::new(seed);
    for x in -7..=7 {
        for z in -7..=7 {
            world.set(x, y - 1, z, Block::Grass);
            for h in y..=y + 5 {
                world.set(x, h, z, Block::Air);
            }
        }
    }
    // Backstops leave one clear shaft above turf and one above water.
    world.set(0, y + 3, -3, Block::Stone);
    world.set(3, y + 3, 0, Block::Stone);
    world.set(2, y, 0, Block::Water);
    let path = folder.join("room.rcvox");
    world.save(&path)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Kiln".into(),
        seed: seed.to_string(),
        folder: folder.join("host"),
        import: Some(path),
        capacity: 2,
        code: String::new(),
        lan: false,
    };
    Ok((config, y))
}

async fn select(client: &mut Client, id: u16, meta: u16) -> Result<Stack> {
    let i = creative::PALETTE
        .iter()
        .position(|&key| key == (id, meta))
        .unwrap();
    for command in [
        Command::Inventory,
        Command::CreativeSlot(i as u16),
        Command::Close,
    ] {
        client
            .exchange(Input {
                command: Some(command),
                ..Default::default()
            })
            .await?;
    }
    Ok(creative::stack(i).unwrap())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pigments_survive_host_flight_placement_water_and_restart() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let (config, y) = room(folder.path())?;
    let host = RunningHost::start_with_rules(config.clone(), Mode::Creative, true).await?;
    let target = || Target::direct(host.address, String::new());
    let owner = folder.path().join("owner");
    let (mut builder, arrival) = Client::connect(target(), "Builder", &owner).await?;
    let (mut peer, observer) =
        Client::connect(target(), "Observer", &folder.path().join("observer")).await?;
    let mut local = World::with_generator(arrival.seed, arrival.generator);
    apply(&mut local, peer.exchange(Input::default()).await?);
    let mut last = None;
    for (x, z, meta, id) in (0..16)
        .flat_map(|m| [(0, -2, m, 252), (0, -2, m, 251)])
        .chain([(2, 0, 11, 252)])
    {
        let landing = [x, y, z];
        let falling = id == 252;
        let launched = if falling { [x, y + 3, z] } else { landing };
        let aim = if falling {
            face(&arrival.player, [x * 3 / 2, y + 3, z * 3 / 2], 0.5)
        } else {
            face(&arrival.player, landing, 0.)
        };
        let chosen = select(&mut builder, id, meta).await?;
        let placed = builder
            .exchange(Input {
                edit: Some(Edit::Place(launched)),
                ..aim
            })
            .await?;
        assert_eq!(placed.explorer.pack.items.belt[0], Some(chosen));
        let initial = Block::from_item(id, meta.into()).unwrap();
        assert_eq!(placed.placement.map(|(_, id)| id), Some(initial.state_id()));
        let result = if x == 2 {
            initial.hardened().unwrap()
        } else {
            initial
        };
        let mut seen = false;
        for _ in 0..40 {
            let view = peer.exchange(Input::default()).await?;
            assert_eq!(view.peers[0].held, Some(chosen));
            for e in &view.entities {
                if matches!(e.body, Body::FallingBlock { id: 252, .. }) {
                    assert_eq!(u16::from(e.fleece), meta);
                    seen = true;
                }
            }
            apply(&mut local, view);
            if local.get(x, y, z) == result {
                break;
            }
        }
        assert_eq!(seen, falling);
        assert_eq!(local.get(x, y, z), result);
        let view = peer
            .exchange(Input {
                command: Some(Command::PickBlock),
                ..face(&observer.player, landing, 0.5)
            })
            .await?;
        assert_eq!(
            view.explorer.pack.items.belt[0],
            rustcraft_survival::placement::pick(result)
        );
        apply(&mut local, view);
        last = Some(chosen);
        if (meta == 15 && id == 251) || x == 2 {
            continue;
        }
        builder
            .exchange(Input {
                edit: Some(Edit::Mine(landing)),
                ..face(&arrival.player, landing, 0.5)
            })
            .await?;
        apply(&mut local, peer.exchange(Input::default()).await?);
        assert_eq!(local.get(x, y, z), Block::Air);
    }
    drop((builder, peer));
    host.shutdown().await?;
    let host = RunningHost::start(config).await?;
    let (mut builder, welcome) = Client::connect(
        Target::direct(host.address, String::new()),
        "Builder",
        &owner,
    )
    .await?;
    let mut restored = World::with_generator(welcome.seed, welcome.generator);
    let view = builder.exchange(Input::default()).await?;
    assert_eq!(view.explorer.pack.items.belt[0], last);
    apply(&mut restored, view);
    assert_eq!(restored.get(0, y, -2), Block::BlackConcrete);
    assert_eq!(restored.get(2, y, 0), Block::BlueConcrete);
    drop(builder);
    host.shutdown().await
}
