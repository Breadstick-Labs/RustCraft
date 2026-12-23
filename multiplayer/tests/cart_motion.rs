//! Drive a real host through two clients. The host receives movement intent
//! only, and returns both the rider's seat and the cart's entity position.
use anyhow::Result;
use rustcraft_net::{
    Frame, Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{
    creative,
    life::{Body, Command, Station},
    progress::Mode,
};
use rustcraft_voxel::{Block, World, vehicles::VehicleKind};

fn cart(f: &Frame, south: bool) -> [f32; 3] {
    f.entities
        .iter()
        .find(|e| matches!(e.body, Body::Vehicle(VehicleKind::Cart, _)) && (e.at[2] > 0.5) == south)
        .unwrap_or_else(|| {
            panic!(
                "missing cart on south side {south} at tick {}, player at {:?}",
                f.tick, f.player.feet
            )
        })
        .at
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn both_clients_see_stationary_boarding_slow_riding_and_a_faster_push() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let seed = 64;
    let y = rustcraft_voxel::spawn(seed)[1];
    let mut world = World::new(seed);
    for z in -48..=48 {
        world.set(0, y - 1, z, Block::Stone);
        world.set(0, y, z, Block::Rail);
        for h in 1..=3 {
            world.set(0, y + h, z, Block::Air);
        }
    }
    // A horizontal seated ray reaches the table to the rider's right.
    let table = [2, y + 1, -3];
    world.set(1, y + 1, -3, Block::Air);
    world.set(2, y, -3, Block::Stone);
    world.set(2, y + 1, -3, Block::CraftingTable);
    let path = folder.path().join("lane.rcvox");
    world.save(&path)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Cart test".into(),
        seed: seed.to_string(),
        folder: folder.path().join("host"),
        import: Some(path),
        capacity: 2,
        code: String::new(),
        lan: false,
    };
    let host = RunningHost::start_with_rules(config, Mode::Creative, true).await?;
    let target = || Target::direct(host.address, String::new());
    let (mut rider, arrival) =
        Client::connect(target(), "Rider", &folder.path().join("rider")).await?;
    let (mut walker, _) =
        Client::connect(target(), "Walker", &folder.path().join("walker")).await?;
    let index = creative::PALETTE
        .iter()
        .position(|&key| key == (328, 0))
        .unwrap() as u16;
    let aim = |south: bool| Input {
        yaw: if south { std::f32::consts::PI } else { 0. },
        pitch: (y as f32 + 0.1 - arrival.player.eye().y).atan2(3.),
        command: Some(Command::Use),
        ..Default::default()
    };
    for south in [true, false] {
        for command in [
            Command::Inventory,
            Command::CreativeSlot(index),
            Command::Close,
        ] {
            rider
                .exchange(Input {
                    command: Some(command),
                    ..Default::default()
                })
                .await?;
        }
        let frame = rider.exchange(aim(south)).await?;
        let expected = if south { 3.5 } else { -2.5 };
        assert_eq!(cart(&frame, south)[2], expected);
    }
    let start = rider.exchange(aim(false)).await?;
    assert!(start.explorer.mount.is_some());
    let rest = cart(&start, false);
    assert_eq!(start.player.feet, [rest[0], rest[1] + 0.45, rest[2]]);
    for _ in 0..6 {
        let idle = rider.exchange(Input::default()).await?;
        assert_eq!(cart(&idle, false), rest);
        assert_eq!(idle.player.feet, [rest[0], rest[1] + 0.45, rest[2]]);
    }
    assert_eq!(cart(&walker.exchange(Input::default()).await?, false), rest);
    for command in [Command::Use, Command::RepeatUse] {
        let stale = rider
            .exchange(Input {
                yaw: std::f32::consts::FRAC_PI_2,
                edit: Some(rustcraft_net::Edit::Place([100, 120, 100])),
                command: Some(command),
                ..Default::default()
            })
            .await?;
        assert_eq!(stale.explorer.station, Station::Closed);
        assert_eq!(stale.explorer.mount, start.explorer.mount);
        assert_eq!(stale.player.feet, start.player.feet);
    }
    // A legacy client can send descend and Use in the same packet.
    // Give priority to the interaction and keep the seat through Close.
    let opened = rider
        .exchange(Input {
            yaw: std::f32::consts::FRAC_PI_2,
            descend: true,
            command: Some(Command::Use),
            ..Default::default()
        })
        .await?;
    assert_eq!(opened.explorer.station, Station::Table(table));
    assert!(opened.explorer.mount.is_some());
    let mut ride = rider
        .exchange(Input {
            command: Some(Command::Close),
            ..Default::default()
        })
        .await?;
    assert_eq!(ride.explorer.station, Station::Closed);
    assert!(ride.explorer.mount.is_some());
    assert_eq!(ride.player.feet, start.player.feet);
    let witness = walker.exchange(Input::default()).await?;
    assert_eq!(witness.peers[0].feet, ride.player.feet);
    assert_eq!(witness.explorer.station, Station::Closed);
    for _ in 0..14 {
        let last = ride.tick;
        let z = cart(&ride, false)[2];
        ride = rider
            .exchange(Input {
                movement: [0, 1],
                ..Default::default()
            })
            .await?;
        let at = cart(&ride, false);
        let distance = z - at[2];
        assert!(distance > 0. && distance <= (ride.tick - last) as f32 * 0.0501);
        assert_eq!(ride.player.feet, [at[0], at[1] + 0.45, at[2]]);
    }
    let mut peer = walker.exchange(Input::default()).await?;
    assert!(cart(&peer, false)[2] <= cart(&ride, false)[2]);
    let before = cart(&peer, true);
    for _ in 0..14 {
        peer = walker
            .exchange(Input {
                movement: [0, -1],
                ..Default::default()
            })
            .await?;
        assert!(peer.explorer.mount.is_none());
    }
    let coast = walker.exchange(Input::default()).await?;
    let push_speed =
        (cart(&coast, true)[2] - cart(&peer, true)[2]) / (coast.tick - peer.tick) as f32;
    assert!(push_speed > 0.15 && push_speed < 0.4, "{push_speed}");
    let used = rider
        .exchange(Input {
            command: Some(Command::Use),
            ..Default::default()
        })
        .await?;
    assert!(used.explorer.mount.is_some());
    assert_eq!(used.player.feet[2], cart(&used, false)[2]);
    let end = rider
        .exchange(Input {
            descend: true,
            ..Default::default()
        })
        .await?;
    assert!(end.explorer.mount.is_none());
    assert!(cart(&end, true)[2] >= cart(&coast, true)[2]);
    assert!(cart(&end, false)[2] < cart(&ride, false)[2]);
    println!(
        "HOST idle {:?}, rider {:?}, pushed {:?} -> {:?}, coasting {:.3} blocks/s",
        rest,
        cart(&ride, false),
        before,
        cart(&end, true),
        push_speed * 20.
    );
    drop((rider, walker));
    host.shutdown().await
}
