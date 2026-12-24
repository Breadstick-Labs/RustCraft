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
    let contact = shot.arrow_impact_age().expect("host confirmed log impact");
    assert!(velocity[0] > 2. && velocity[1] < 0.);
    let check = |frame: &Frame| {
        let observed = arrow(frame).unwrap();
        assert_eq!(observed.id, shot.id);
        assert_eq!(observed.at, shot.at);
        assert!(
            observed
                .arrow_impact_age()
                .is_some_and(|age| age >= contact)
        );
        assert_eq!(observed.arrow_sample(), Some((velocity, age)));
    };
    let before = watcher.exchange(Input::default()).await?;
    check(&before);
    for _ in 0..5 {
        check(&watcher.exchange(walk).await?);
    }
    let after = watcher.exchange(Input::default()).await?;
    assert!(after.player.feet[2] < before.player.feet[2]);
    assert!(arrow(&after).unwrap().arrow_impact_age() > arrow(&before).unwrap().arrow_impact_age());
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

mod range;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn skeleton_draw_release_and_flight_agree_across_both_views() -> Result<()> {
    use rustcraft_survival::life::{BOW_DRAW_TICKS, MobSignal};
    use std::collections::BTreeMap;
    let folder = tempfile::tempdir()?;
    let config = range::skeleton(folder.path()).await?;
    let host = RunningHost::start(config).await?;
    let target = || Target::direct(host.address, String::new());
    let (mut defender, _) = Client::connect(target(), "Target", &folder.path().join("a")).await?;
    let (mut watcher, _) = Client::connect(target(), "Observer", &folder.path().join("b")).await?;
    #[derive(Debug, PartialEq, Clone, Copy)]
    struct Shaft {
        id: u64,
        at: [f32; 3],
        velocity: [f32; 3],
        age: u32,
    }
    #[derive(Debug, PartialEq)]
    struct Pose {
        id: u64,
        at: [f32; 3],
        signal: MobSignal,
        yaw: Option<f32>,
        pitch: Option<f32>,
        arrow: Option<Shaft>,
    }
    let mut front = BTreeMap::new();
    let mut side = BTreeMap::new();
    let mut hp = 20;
    let mut hits = 0;
    let mut skip = false;
    for n in 0..39 {
        let watch = Input {
            movement: if n < 14 { [1, 0] } else { [0, 0] },
            ..Default::default()
        };
        // Skip side snapshots mid-draw and just after the launch. The host
        // must never hold back a tick to wait for either peer.
        let (a, b) = if skip || n == 10 {
            (defender.exchange(Input::default()).await?, None)
        } else {
            let (a, b) =
                tokio::try_join!(defender.exchange(Input::default()), watcher.exchange(watch))?;
            assert_eq!(b.explorer.vitals.health, 20);
            (a, Some(b))
        };
        if a.explorer.vitals.health < hp {
            assert!(range::shot(&a).is_none());
            hits += 1;
        }
        hp = a.explorer.vitals.health;
        skip = range::shot(&a).is_some_and(|e| e.arrow_sample().unwrap().1 == 0);
        for (history, f) in [(&mut front, Some(a)), (&mut side, b)] {
            let Some(f) = f else { continue };
            let e = range::archer(&f);
            let arrow = range::shot(&f).map(|shot| {
                let (velocity, age) = shot.arrow_sample().unwrap();
                Shaft {
                    id: shot.id,
                    at: shot.at,
                    velocity,
                    age,
                }
            });
            history.insert(
                f.simulation_clock,
                Pose {
                    id: e.id,
                    at: e.at,
                    signal: e.mob_signal(),
                    yaw: e.aim_yaw(),
                    pitch: e.aim_pitch(),
                    arrow,
                },
            );
        }
    }
    drop((defender, watcher));
    host.shutdown().await?;
    assert_eq!(hits, 1);
    let mut samples = 0;
    let mut last: Option<Shaft> = None;
    let mut start = None;
    for (t, pose) in &front {
        if let Some(other) = side.get(t) {
            assert_eq!(pose, other);
            samples += usize::from(pose.arrow.is_some());
        }
        if let MobSignal::Draw(n) = pose.signal {
            assert!(pose.yaw.is_some() && pose.pitch.is_some() && pose.arrow.is_none());
            let first = *t - u64::from(n);
            assert_eq!(*start.get_or_insert(first), first);
        }
        let Some(arrow) = pose.arrow else { continue };
        let release = start.unwrap() + u64::from(BOW_DRAW_TICKS);
        assert_eq!(*t, release + u64::from(arrow.age));
        if arrow.age == 0 {
            assert_eq!(pose.signal, MobSignal::Strike(0));
            assert!((1.2..2.).contains(&arrow.velocity[2]));
        }
        if let Some(mut expected) = last {
            while expected.age < arrow.age {
                for (p, v) in expected.at.iter_mut().zip(expected.velocity) {
                    *p += v;
                }
                expected.velocity = expected.velocity.map(|x| x * 0.99);
                expected.velocity[1] -= 0.05;
                expected.age += 1;
            }
            assert_eq!(expected, arrow);
        }
        last = Some(arrow);
    }
    assert!(samples >= 3);
    assert!(front.last_key_value().unwrap().1.arrow.is_none());
    assert!(side.last_key_value().unwrap().1.arrow.is_none());
    Ok(())
}
