//! Across a column boundary a wire follows the neighboring wire, while a
//! rail remembers its slope as long as the solid riser remains.
use anyhow::Result;
use rustcraft_net::{
    Edit, Frame, Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{creative, life::Command, progress::Mode};
use rustcraft_voxel::{Block, ChunkPos, World, player, vehicles::RailPath};

fn apply(world: &mut World, frame: Frame) {
    for patch in frame.patches {
        let edits: Vec<_> = patch
            .cells
            .into_iter()
            .map(|(idx, b)| (idx, Block::from_state_id(b).unwrap()))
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

fn check(world: &mut World, y: i32, z: i32, connected: bool) {
    let low = [-1, y, z];
    let height = player::selection_bounds(world, low).unwrap().max[1];
    if z < 0 {
        let path = RailPath::in_world(world, low).unwrap();
        assert_eq!(world.get(0, y + 1, z).launch_id() == 66, connected);
        assert_eq!(world.get(0, y, z), Block::Stone);
        assert_eq!(path.rise(), Some([1, 0]));
        assert_eq!(height, 18);
    } else {
        assert_eq!(height, if connected { 16 } else { 1 });
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_remote_step_reacts_to_removal_rejoin_and_host_restart() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let seed = 64;
    let y = rustcraft_voxel::spawn(seed)[1];
    let mut world = World::new(seed);
    for x in -2..=2 {
        for z in -3..=3 {
            world.set(x, y - 1, z, Block::Stone);
            for h in y..=y + 3 {
                world.set(x, h, z, Block::Air);
            }
        }
    }
    let lanes = [(-2, Block::Rail, 66), (2, Block::RedstoneWire, 331)];
    for (z, b, _) in lanes {
        world.set(-1, y, z, b);
        world.set(0, y, z, Block::Stone);
        world.set(0, y + 1, z, b);
    }
    let path = folder.path().join("crossing.rcvox");
    world.save(&path)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Steps".into(),
        seed: seed.to_string(),
        folder: folder.path().join("host"),
        import: Some(path),
        capacity: 2,
        code: String::new(),
        lan: false,
    };
    let host = RunningHost::start_with_rules(config.clone(), Mode::Creative, true).await?;
    let target = || Target::direct(host.address, String::new());
    let observer = folder.path().join("observer");
    let (mut builder, arrival) =
        Client::connect(target(), "Builder", &folder.path().join("builder")).await?;
    let (mut peer, _) = Client::connect(target(), "Observer", &observer).await?;
    let mut local = World::with_generator(arrival.seed, arrival.generator);
    apply(&mut local, peer.exchange(Input::default()).await?);
    for (z, _, id) in lanes {
        check(&mut local, y, z, true);
        let high = [0, y + 1, z];
        let index = creative::PALETTE
            .iter()
            .position(|&key| key == (id, 0))
            .unwrap() as u16;
        for op in [
            Command::Inventory,
            Command::CreativeSlot(index),
            Command::Close,
        ] {
            builder
                .exchange(Input {
                    command: Some(op),
                    ..Default::default()
                })
                .await?;
        }
        for (edit, joined) in [(Edit::Mine(high), false), (Edit::Place(high), true)] {
            let aim = glam::Vec3::new(0.5, y as f32 + 1., z as f32 + 0.5) - arrival.player.eye();
            builder
                .exchange(Input {
                    yaw: aim.x.atan2(-aim.z),
                    pitch: aim.y.atan2(aim.x.hypot(aim.z)),
                    edit: Some(edit),
                    ..Default::default()
                })
                .await?;
            apply(&mut local, peer.exchange(Input::default()).await?);
            check(&mut local, y, z, joined);
        }
    }
    drop((peer, builder));
    host.shutdown().await?;
    let host = RunningHost::start(config).await?;
    let (mut peer, arrival) = Client::connect(
        Target::direct(host.address, String::new()),
        "Observer",
        &observer,
    )
    .await?;
    let mut restored = World::with_generator(arrival.seed, arrival.generator);
    apply(&mut restored, peer.exchange(Input::default()).await?);
    for (z, _, _) in lanes {
        check(&mut restored, y, z, true);
    }
    drop(peer);
    host.shutdown().await
}
