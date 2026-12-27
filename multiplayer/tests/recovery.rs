//! Recover a privately hosted world into a separate directory. Both transports
//! use real signed sessions, inventory clicks and ray-checked placement.
use anyhow::{Context, Result, ensure};
use ed25519_dalek::SigningKey;
use rustcraft_net::{
    Frame, Hello, Input, PROTOCOL, Request, Welcome, backup_world,
    client::{Client, Target},
    host::{Config, RuleOptions, RunningHost},
    identity::private_join_code,
    restore_world, web_proof,
};
use rustcraft_survival::{Slot, Stack, life::Command, progress::Mode};
use rustcraft_voxel::{Block, World, player::Player};
use std::{fs, io::Write, path::Path, time::Duration};

#[path = "support/browser.rs"]
mod browser;
#[path = "support/server.rs"]
mod server;
use server::Server;

fn place(player: Player, [x, y, z]: [i32; 3]) -> Input {
    let aim = glam::Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5) - player.eye();
    Input {
        yaw: aim.x.atan2(-aim.z),
        pitch: aim.y.atan2(aim.x.hypot(aim.z)),
        command: Some(Command::Use),
        ..Default::default()
    }
}

async fn exchange(web: &mut browser::Browser, input: Input) -> Result<Frame> {
    browser::exchange(web, Request { input, chat: None }).await
}

fn committed_terrain(folder: &Path) -> Result<World> {
    let data = fs::read(folder.join("level.rcnet"))?;
    let state: serde_json::Value = serde_json::from_slice(&data[1..])?;
    let name = if state["generation"] == true {
        "level-a.rcvox"
    } else {
        "level-b.rcvox"
    };
    Ok(World::load(&folder.join(name))?)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn private_neighbors_keep_their_stacks_edits_and_identity_after_restore() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let original = root.join("home");
    let backup = root.join("backup");
    let restored = root.join("restored");
    let client = root.join("player");
    let key = SigningKey::from_bytes(&[7; 32]);
    let y = rustcraft_voxel::spawn(64)[1];
    let mut world = World::new(64);
    for x in -3..=3 {
        for z in -2..=2 {
            world.set(x, y - 1, z, Block::Dirt);
            for h in y..=y + 3 {
                world.set(x, h, z, Block::Air);
            }
        }
    }
    let course = root.join("platform.rcvox");
    world.save(&course)?;
    let code = private_join_code(&original)?;
    let cfg = Config {
        bind: "127.0.0.1:0".parse()?,
        name: "Recovery".into(),
        seed: "64".into(),
        folder: original.clone(),
        import: Some(course),
        capacity: 2,
        code: code.clone(),
        lan: false,
    };
    let start = async |cfg, options| {
        RunningHost::start_with_web(
            cfg,
            Mode::Survival,
            true,
            options,
            Some("127.0.0.1:0".parse()?),
        )
        .await
    };
    let host = start(
        cfg.clone(),
        RuleOptions {
            pvp: Some(false),
            spawn_monsters: Some(false),
            ..Default::default()
        },
    )
    .await?;
    let settings = host.settings;
    let fingerprint = host.fingerprint;
    let (mut native, spawn) =
        Client::connect(Target::direct(host.address, code.clone()), "Mill", &client).await?;
    let url = format!("ws://{}", host.web_address.unwrap());
    let (mut web, Welcome::Ready(arrival)) = browser::join(&url, &key, "Wright", &code).await?
    else {
        anyhow::bail!("browser rejected")
    };
    host.console("give Mill 5 9").await?;
    host.console("give Wright 4 7").await?;
    host.console("op Wright").await?;
    let (a, b) = tokio::try_join!(
        native.exchange(place(spawn.player, [-2, y, 0])),
        exchange(&mut web, place(arrival.player, [2, y, 0]))
    )?;
    let owners = (a.explorer.owner, b.explorer.owner);
    assert_ne!(owners.0, owners.1);
    for command in [
        Command::Inventory,
        Command::Click(Slot::Belt(0), true),
        Command::Click(Slot::Bag(0), false),
        Command::Close,
    ] {
        let input = Input {
            command: Some(command),
            ..Default::default()
        };
        tokio::try_join!(native.exchange(input), exchange(&mut web, input))?;
    }
    let (a, b) = tokio::try_join!(
        native.exchange(Input::default()),
        exchange(&mut web, Input::default())
    )?;
    let (a, b) = (a.explorer.pack.items, b.explorer.pack.items);
    assert_eq!(
        a.bag[0],
        Some(Stack {
            count: 4,
            ..Stack::one(5)
        })
    );
    assert_eq!(
        b.bag[0],
        Some(Stack {
            count: 3,
            ..Stack::one(4)
        })
    );
    assert!(backup_world(&original, &backup).is_err());
    drop(web);
    host.console("save-all").await?;
    drop(native);
    host.shutdown().await?;
    let snapshot = fs::read(original.join("level.rcnet"))?;
    backup_world(&original, &backup)?;
    assert!(!backup.join("player.key").exists());
    assert!(restore_world(&backup, &original).is_err());
    let credentials = fs::read(backup.join("host.key"))?;
    fs::write(backup.join("host.key"), &credentials[..10])?;
    assert!(restore_world(&backup, &restored).is_err());
    assert!(!restored.exists());
    fs::write(backup.join("host.key"), credentials)?;
    let invite = fs::read(backup.join("join-code"))?;
    fs::remove_file(backup.join("join-code"))?;
    assert!(restore_world(&backup, &restored).is_err());
    assert!(!restored.exists());
    fs::write(backup.join("join-code"), invite)?;
    restore_world(&backup, &restored)?;
    assert_eq!(fs::read(original.join("level.rcnet"))?, snapshot);
    for folder in [&original, &restored] {
        let mut world = committed_terrain(folder)?;
        assert_eq!(world.get(-2, y, 0), Block::Planks);
        assert_eq!(world.get(2, y, 0), Block::Cobblestone);
        assert_eq!(private_join_code(folder)?, code);
        let host = start(
            Config {
                folder: folder.clone(),
                seed: "999".into(),
                import: None,
                ..cfg.clone()
            },
            RuleOptions::default(),
        )
        .await?;
        assert_eq!(host.settings.rules, settings.rules);
        assert_eq!(host.settings.seed, 64);
        assert_eq!(host.settings.generator, settings.generator);
        assert_eq!(host.fingerprint, fingerprint);
        let (mut native, _) =
            Client::connect(Target::direct(host.address, code.clone()), "Mill", &client).await?;
        let url = format!("ws://{}", host.web_address.unwrap());
        let (mut web, welcome) = browser::join(&url, &key, "Wright", &code).await?;
        ensure!(matches!(welcome, Welcome::Ready(_)));
        let first = native.exchange(Input::default()).await?.explorer;
        let other = browser::exchange(
            &mut web,
            Request {
                input: Input::default(),
                chat: Some("/save-all".into()),
            },
        )
        .await?;
        ensure!(
            other
                .chat
                .iter()
                .any(|s| s.contains("World save requested"))
        );
        assert_eq!((first.owner, other.explorer.owner), owners);
        assert_eq!(first.pack.items, a);
        assert_eq!(other.explorer.pack.items, b);
        host.shutdown().await?;
    }
    Ok(())
}

fn refuse_private_start(folder: &Path) -> Result<()> {
    let mut command = Server::command();
    command
        .args(["--bind", "127.0.0.1:0", "--private", "--world"])
        .arg(folder);
    let (mut child, lines) = Server::spawn(&mut command)?;
    assert!(matches!(
        lines.recv_timeout(Duration::from_secs(12)),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
    ));
    ensure!(
        !child.0.wait()?.success(),
        "An invalid world started a server"
    );
    assert!(!folder.join("host.key").exists());
    assert!(!folder.join("join-code").exists());
    Ok(())
}

#[test]
fn rejected_private_start_does_not_create_invites() -> Result<()> {
    let root = tempfile::tempdir()?;
    let index = root.path().join("level.rcnet");
    fs::write(&index, [255, 1])?;
    refuse_private_start(root.path())?;
    assert_eq!(fs::read(&index)?, [255, 1]);
    Ok(())
}

#[test]
fn settings_report_saved_creation_rules_and_explicit_overrides_without_secrets() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("home");
    let run = |args: &[&str]| -> Result<String> {
        let mut command = Server::command();
        command
            .args(["--bind", "127.0.0.1:0", "--private", "--world"])
            .arg(&path)
            .args(args);
        let (mut child, lines) = Server::spawn(&mut command)?;
        let mut output = String::new();
        loop {
            let line = lines.recv_timeout(Duration::from_secs(15))?;
            output.push_str(&line);
            if line.contains("Type help") {
                break;
            }
        }
        child
            .0
            .stdin
            .take()
            .context("stdin")?
            .write_all(b"stop\n")?;
        child.wait_until_stopped()?;
        assert!(!output.contains(&private_join_code(&path)?));
        Ok(output)
    };
    let first = run(&["--seed", "64", "--creative", "--pvp", "false"])?;
    assert!(first.contains("seed=64 (override)") && first.contains("mode=Creative (override)"));
    assert!(
        first.contains("pvp=false (override)") && first.contains("difficulty=Normal (default)")
    );
    let next = run(&["--seed", "99", "--difficulty", "easy"])?;
    assert!(next.contains("seed=64 (saved)") && next.contains("mode=Creative (saved)"));
    assert!(next.contains("pvp=false (saved)") && next.contains("difficulty=Easy (override)"));
    let backup = root.path().join("export");
    let restored = root.path().join("fresh");
    assert!(
        Server::command()
            .arg("--world")
            .arg(&path)
            .arg("--backup-to")
            .arg(&backup)
            .status()?
            .success()
    );
    assert!(
        Server::command()
            .arg("--world")
            .arg(&restored)
            .arg("--restore-from")
            .arg(&backup)
            .status()?
            .success()
    );
    assert_eq!(private_join_code(&path)?, private_join_code(&restored)?);
    fs::remove_file(restored.join("host.key"))?;
    fs::remove_file(restored.join("join-code"))?;
    let before = fs::read(restored.join("level.rcnet"))?;
    refuse_private_start(&restored)?;
    assert_eq!(fs::read(restored.join("level.rcnet"))?, before);
    Ok(())
}
