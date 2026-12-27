//! Two real clients must agree on the held species, world patch and
//! entity. A later login gets its cage from the saved world alone.
use anyhow::Result;
use rustcraft_net::{
    Edit, Frame, Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{
    Stack, creative,
    eggs::EGGS,
    life::{Body, Command, Creature},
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
    let path = folder.join("room.rcvox");
    world.save(&path)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        name: "Hatchery".into(),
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
async fn hosts_share_egg_identity_changes_live_hatches_and_cages_after_restart() -> Result<()> {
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
    let p = [0, y, -2];
    let cage = select(&mut builder, 52, 0).await?;
    let place = builder
        .exchange(Input {
            edit: Some(Edit::Place(p)),
            ..face(&arrival.player, p, 0.)
        })
        .await?;
    assert_eq!(place.explorer.pack.items.belt[0], Some(cage));
    apply(&mut local, peer.exchange(Input::default()).await?);
    assert_eq!(local.get(0, y, -2), Block::EmptySpawner);
    // Reconfigure before the first attempt, so a mob in the way cannot
    // mask a later press. End with an animal in a suitable chamber.
    let mut last = None;
    for meta in [54, 61, 96, 91] {
        let egg = select(&mut builder, 383, meta).await?;
        let result = builder
            .exchange(Input {
                command: Some(Command::Use),
                ..face(&arrival.player, p, 0.5)
            })
            .await?;
        // Configuring a spawner consumes one egg even in Creative.
        // Hatching on open ground below must keep the remaining stack.
        assert_eq!(egg.count, 64);
        let remaining = Stack { count: 63, ..egg };
        assert_eq!(result.explorer.pack.items.belt[0], Some(remaining));
        let view = peer
            .exchange(Input {
                command: Some(Command::PickBlock),
                ..face(&observer.player, p, 0.5)
            })
            .await?;
        assert_eq!(view.peers[0].held, Some(remaining));
        assert_eq!(view.explorer.pack.items.belt[0], Some(Stack::one(52)));
        let expected = EGGS.iter().find(|egg| egg.meta == meta).unwrap();
        let occupant = rustcraft_survival::life::SpawnSpec::from_egg(*expected);
        assert_eq!(result.cages, view.cages);
        assert_eq!(
            view.cages,
            [rustcraft_survival::life::CageView { cell: p, occupant }]
        );
        apply(&mut local, view);
        let configured = Block::EmptySpawner;
        assert_eq!(local.get(0, y, -2), configured);
        assert_eq!(
            local
                .spawners_near(observer.player.feet)
                .collect::<Vec<_>>(),
            [(p, configured)]
        );
        last = Some(remaining);
    }

    let hatch = builder
        .exchange(Input {
            command: Some(Command::Use),
            ..face(&arrival.player, [2, y, 0], 0.)
        })
        .await?;
    assert_eq!(hatch.explorer.pack.items.belt[0], last);
    let id = hatch
        .entities
        .iter()
        .find(|e| matches!(e.body, Body::Creature(Creature::Sheep)) && e.at == [2.5, y as f32, 0.5])
        .unwrap()
        .id;
    let view = peer.exchange(Input::default()).await?;
    assert_eq!(view.peers[0].held, last);
    assert!(
        view.entities
            .iter()
            .any(|e| e.id == id && matches!(e.body, Body::Creature(Creature::Sheep)))
    );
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
    assert_eq!(view.cages[0].occupant.creature(), Some(Creature::Sheep));
    apply(&mut restored, view);
    assert_eq!(restored.get(0, y, -2), Block::EmptySpawner);
    let mut additional = false;
    for _ in 0..60 {
        let view = builder.exchange(Input::default()).await?;
        if view.entities.iter().any(|e| {
            e.id != id
                && matches!(e.body, Body::Creature(Creature::Sheep))
                && (e.at[0] - 0.5).abs() <= 5.
                && (e.at[2] + 1.5).abs() <= 5.
        }) {
            additional = true;
            break;
        }
    }
    assert!(additional, "the restored host must activate the cage");
    drop(builder);
    host.shutdown().await
}
