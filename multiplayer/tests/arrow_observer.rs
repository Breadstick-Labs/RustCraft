//! The host must send the same impact point and incoming vector after
//! movement and reload. Walking up to the shaft consumes it once.
use anyhow::Result;
use rustcraft_net::{
    Frame, Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::life::{Body, Command, Entity};
use rustcraft_voxel::{Block, World};

fn arrow(frame: &Frame) -> Option<&Entity> {
    let mut arrows = frame
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Thrown { item: 262, .. }));
    let shot = arrows.next();
    assert!(arrows.next().is_none());
    shot
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_lodged_pose_reaches_both_peers_and_survives_a_restart() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let seed = 64;
    let y = rustcraft_voxel::spawn(seed)[1];
    let mut world = World::new(seed);
    for x in -2..=13 {
        for z in -5..=3 {
            world.set(x, y - 1, z, Block::Stone);
            for h in y..=y + 4 {
                world.set(x, h, z, if x == 12 { Block::Log } else { Block::Air });
            }
        }
    }
    let path = folder.path().join("range.rcvox");
    world.save(&path)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Range".into(),
        seed: seed.to_string(),
        folder: folder.path().join("host"),
        import: Some(path),
        capacity: 2,
        code: String::new(),
        lan: false,
    };
    let archer = folder.path().join("archer");
    let observer = folder.path().join("observer");
    let host = RunningHost::start(config.clone()).await?;
    let target = || Target::direct(host.address, String::new());
    let (mut shooter, _) = Client::connect(target(), "Archer", &archer).await?;
    let (mut watcher, _) = Client::connect(target(), "Observer", &observer).await?;
    let walk = Input {
        movement: [0, 1],
        ..Default::default()
    };
    for _ in 0..7 {
        watcher.exchange(walk).await?;
    }
    watcher.exchange(Input::default()).await?;
    host.console("give Archer 261 1").await?;
    host.console("give Archer 262 1").await?;
    let pack = shooter
        .exchange(Input::default())
        .await?
        .explorer
        .pack
        .items;
    let aim = Input {
        slot: pack
            .belt
            .iter()
            .position(|s| s.is_some_and(|s| s.id == 261))
            .unwrap() as u8,
        yaw: std::f32::consts::FRAC_PI_2,
        ..Default::default()
    };
    shooter
        .exchange(Input {
            command: Some(Command::Use),
            ..aim
        })
        .await?;
    for _ in 0..21 {
        shooter.exchange(aim).await?;
    }
    shooter
        .exchange(Input {
            command: Some(Command::ReleaseWeapon),
            ..aim
        })
        .await?;
    for _ in 0..6 {
        shooter.exchange(aim).await?;
    }
    let state = shooter.exchange(aim).await?;
    let shot = arrow(&state).expect("shot on the log");
    let (velocity, age) = shot.arrow_sample().unwrap();
    assert_eq!(shot.at[0], 12.);
    assert!(velocity[0] > 2. && velocity[1] < 0.);
    let check = |frame: &Frame| {
        let observed = arrow(frame).unwrap();
        assert_eq!(observed.id, shot.id);
        assert_eq!(observed.at, shot.at);
        assert_eq!(observed.arrow_sample(), Some((velocity, age)));
    };
    let before = watcher.exchange(Input::default()).await?;
    check(&before);
    for _ in 0..5 {
        check(&watcher.exchange(walk).await?);
    }
    let after = watcher.exchange(Input::default()).await?;
    assert!(after.player.feet[2] < before.player.feet[2]);
    check(&after);
    drop((watcher, shooter));
    host.shutdown().await?;

    let host = RunningHost::start(config).await?;
    let target = || Target::direct(host.address, String::new());
    let (mut shooter, _) = Client::connect(target(), "Archer", &archer).await?;
    let (mut watcher, _) = Client::connect(target(), "Observer", &observer).await?;
    check(&watcher.exchange(Input::default()).await?);
    for _ in 0..90 {
        let frame = shooter
            .exchange(Input {
                movement: [0, 1],
                ..aim
            })
            .await?;
        if arrow(&frame).is_none() {
            break;
        }
    }
    let state = shooter.exchange(aim).await?;
    assert!(arrow(&state).is_none());
    assert!(arrow(&watcher.exchange(Input::default()).await?).is_none());
    let pack = state.explorer.pack.items;
    assert_eq!(
        pack.belt
            .iter()
            .chain(&pack.bag)
            .flatten()
            .filter(|s| s.id == 262)
            .map(|s| s.count)
            .sum::<u8>(),
        1
    );
    drop((watcher, shooter));
    host.shutdown().await
}
