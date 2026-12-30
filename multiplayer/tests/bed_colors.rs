//! Exercise two independent QUIC clients. The observer reconstructs beds
//! using only authoritative patch IDs, then picks the same portable stack.
use anyhow::Result;
use rustcraft_net::{
    Edit, Frame, Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{Slot, Stack, creative, life::Command, placement, progress::Mode};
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

fn cells(meta: u64, y: i32) -> [[i32; 3]; 2] {
    let [x, z] = [[0, -1], [1, 0], [0, 1], [-1, 0]][meta as usize % 4];
    [[2 * x, y, 2 * z], [3 * x, y, 3 * z]]
}

fn check(world: &mut World, y: i32, item: Stack) -> Block {
    let [foot, head] = cells(item.meta, y);
    let base = world.get(foot[0], y, foot[2]);
    let pillow = world.get(head[0], y, head[2]);
    assert!(
        pillow.is_bed_head(),
        "{item:?} {foot:?} {base:?} {pillow:?}"
    );
    assert_eq!(base.bed_partner(foot), Some((head, pillow)));
    assert_eq!(pillow.bed_partner(head), Some((foot, base)));
    assert_eq!(placement::pick(base), Some(item));
    assert_eq!(placement::pick(pillow), Some(item));
    base
}

fn room(folder: &std::path::Path, stock: bool) -> Result<(Config, i32)> {
    let seed = 64;
    let y = rustcraft_voxel::spawn(seed)[1];
    let mut world = World::new(seed);
    for x in -3..=3 {
        for z in -3..=3 {
            world.set(x, y - 1, z, Block::Stone);
            for h in y..=y + 3 {
                world.set(x, h, z, Block::Air);
            }
        }
    }
    // A survival player can harvest these without moving from spawn.
    if stock {
        world.set(1, y, 0, Block::BedFootEast);
        world.set(2, y, 0, Block::BedHeadEast);
        world.set(-1, y - 1, 0, Block::Dirt);
        world.set(-1, y, 0, Block::Flower);
    }
    let path = folder.join("room.rcvox");
    world.save(&path)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        name: "Quilts".into(),
        seed: seed.to_string(),
        folder: folder.join("host"),
        import: Some(path),
        capacity: 2,
        code: String::new(),
        lan: false,
    };
    Ok((config, y))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn colored_pairs_and_picked_items_reach_a_peer_and_survive_restart() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let (config, y) = room(folder.path(), false)?;
    let host = RunningHost::start_with_rules(config.clone(), Mode::Creative, true).await?;
    let target = || Target::direct(host.address, String::new());
    let observer = folder.path().join("observer");
    let (mut builder, arrival) =
        Client::connect(target(), "Builder", &folder.path().join("builder")).await?;
    let (mut peer, other) = Client::connect(target(), "Observer", &observer).await?;
    let mut local = World::with_generator(arrival.seed, arrival.generator);
    apply(&mut local, peer.exchange(Input::default()).await?);
    for meta in 0..16 {
        let item = Stack {
            meta,
            ..Stack::one(355)
        };
        let index = creative::PALETTE
            .iter()
            .position(|&key| key == (355, meta as u16))
            .unwrap() as u16;
        for cmd in [
            Command::Inventory,
            Command::CreativeSlot(index),
            Command::Close,
        ] {
            builder
                .exchange(Input {
                    command: Some(cmd),
                    ..Default::default()
                })
                .await?;
        }
        let [foot, head] = cells(meta, y);
        let placed = builder
            .exchange(Input {
                edit: Some(Edit::Place(foot)),
                ..face(&arrival.player, foot, 0.)
            })
            .await?;
        assert_eq!(placed.explorer.pack.items.belt[0], Some(item));
        let aim = if meta % 2 == 0 { foot } else { head };
        let view = peer
            .exchange(Input {
                command: Some(Command::PickBlock),
                ..face(&other.player, aim, 0.5)
            })
            .await?;
        assert_eq!(view.peers[0].held, Some(item));
        assert_eq!(view.explorer.pack.items.belt[0], Some(item));
        apply(&mut local, view);
        let base = check(&mut local, y, item);
        assert_eq!(placed.placed().map(|p| p.state), Some(base.state_id()));
        if meta == 15 {
            break;
        }
        builder
            .exchange(Input {
                edit: Some(Edit::Mine(aim)),
                ..face(&arrival.player, aim, 0.5)
            })
            .await?;
        apply(&mut local, peer.exchange(Input::default()).await?);
        for [x, y, z] in [foot, head] {
            assert_eq!(local.get(x, y, z), Block::Air);
        }
    }
    drop((builder, peer));
    host.shutdown().await?;
    let host = RunningHost::start(config).await?;
    let (mut peer, arrival) = Client::connect(
        Target::direct(host.address, String::new()),
        "Observer",
        &observer,
    )
    .await?;
    let mut restored = World::with_generator(arrival.seed, arrival.generator);
    let view = peer.exchange(Input::default()).await?;
    let item = Stack {
        meta: 15,
        ..Stack::one(355)
    };
    assert_eq!(view.explorer.pack.items.belt[0], Some(item));
    apply(&mut restored, view);
    check(&mut restored, y, item);
    drop(peer);
    host.shutdown().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn survival_player_can_dye_a_harvested_bed_and_place_it_for_a_peer() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let (config, y) = room(folder.path(), true)?;
    let host = RunningHost::start(config).await?;
    let target = || Target::direct(host.address, String::new());
    let (mut builder, arrival) =
        Client::connect(target(), "Builder", &folder.path().join("builder")).await?;
    let mut frame = builder.exchange(Input::default()).await?;
    for (slot, x, id) in [(0, 1, 355), (1, -1, 37)] {
        let cell = [x, y, 0];
        let mine = Input {
            edit: Some(Edit::Mine(cell)),
            ..face(&arrival.player, cell, 0.45)
        };
        for _ in 0..100 {
            frame = builder.exchange(mine).await?;
            if frame.explorer.pack.items.belt[slot].is_some() {
                break;
            }
        }
        assert_eq!(frame.explorer.pack.items.belt[slot], Some(Stack::one(id)));
    }
    let click = |slot| Command::Click(slot, false);
    for cmd in [
        Command::Inventory,
        click(Slot::Belt(1)),
        click(Slot::Grid(0)),
        Command::TakeOutput(Slot::CraftResult),
        click(Slot::Grid(0)),
        click(Slot::Belt(0)),
        click(Slot::Grid(1)),
    ] {
        if matches!(cmd, Command::TakeOutput(Slot::CraftResult)) {
            // One dandelion produces exactly the dye needed for this bed.
            assert_eq!(
                frame.explorer.pack.grid.result(false),
                Some(Stack {
                    meta: 11,
                    ..Stack::one(351)
                })
            );
        }
        frame = builder
            .exchange(Input {
                command: Some(cmd),
                ..Default::default()
            })
            .await?;
    }
    let yellow = Stack {
        meta: 4,
        ..Stack::one(355)
    };
    assert_eq!(frame.explorer.pack.grid.result(false), Some(yellow));
    for cmd in [
        Command::TakeOutput(Slot::CraftResult),
        click(Slot::Belt(0)),
        Command::Close,
    ] {
        frame = builder
            .exchange(Input {
                command: Some(cmd),
                ..Default::default()
            })
            .await?;
    }
    assert_eq!(frame.explorer.pack.items.belt[0], Some(yellow));
    assert_eq!(frame.explorer.pack.items.belt[1], None);
    assert_eq!(frame.explorer.pack.cursor, None);
    let (mut peer, view) =
        Client::connect(target(), "Observer", &folder.path().join("observer")).await?;
    let mut local = World::with_generator(view.seed, view.generator);
    apply(&mut local, peer.exchange(Input::default()).await?);
    let foot = cells(yellow.meta, y)[0];
    let placed = builder
        .exchange(Input {
            edit: Some(Edit::Place(foot)),
            ..face(&arrival.player, foot, 0.)
        })
        .await?;
    assert_eq!(placed.explorer.pack.items.belt[0], None);
    apply(&mut local, peer.exchange(Input::default()).await?);
    assert_eq!(check(&mut local, y, yellow), Block::YellowBedFootNorth);
    drop((builder, peer));
    host.shutdown().await
}
