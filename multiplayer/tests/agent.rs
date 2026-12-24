//! Full text protocol against a real QUIC host, alongside the graphical player's protocol.
use anyhow::{Context, Result};
use rustcraft_net::{
    Input,
    agent::Action,
    client::{AgentClient, Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::progress::Mode;
use rustcraft_voxel::{Block, World};
use serde_json::{Value, json};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn config(root: &Path) -> Config {
    Config {
        bind: "127.0.0.1:0".parse().unwrap(),
        advertised: None,
        directory: None,
        lan: false,
        name: "Workshop".into(),
        seed: "64".into(),
        folder: root.join("world"),
        import: None,
        capacity: 3,
        code: "Workshop-pass".into(),
    }
}

async fn play(client: &mut AgentClient, args: Value) -> Result<Value> {
    let action: Action = serde_json::from_value(args)?;
    let view = client.exchange(Some(&action)).await?;
    Ok(serde_json::from_str(&view)?)
}

#[tokio::test]
async fn a_text_player_replaces_a_saved_pin_only_after_verifying_the_host() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let cfg = config(tmp.path());
    let host = RunningHost::start(cfg.clone()).await?;
    let target = || Target::direct(host.address, cfg.code.clone());
    let profile = tmp.path().join("player");
    let pins = profile.join("trusted-hosts");
    std::fs::create_dir_all(&pins)?;
    let saved = pins.join(hex::encode(host.address.to_string()));
    std::fs::write(&saved, [1; 32])?;
    assert!(
        AgentClient::connect(target(), "Lin", &profile)
            .await
            .is_err()
    );
    for pin in ["invalid".to_owned(), hex::encode([2; 32])] {
        assert!(
            AgentClient::connect_checked(target(), "Lin", &profile, &pin)
                .await
                .is_err()
        );
        assert_eq!(std::fs::read(&saved)?, [1; 32]);
    }
    assert!(host.player_names().await.is_empty());
    let pin = hex::encode(host.fingerprint);
    let mut client = AgentClient::connect_checked(target(), "Lin", &profile, &pin).await?;
    assert_eq!(std::fs::read(saved)?, host.fingerprint);
    assert_eq!(play(&mut client, json!({})).await?["screen"], "play");
    drop(client);
    host.shutdown().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn harvest_craft_and_store_with_only_relative_aim_and_visible_slots() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut cfg = config(root);
    let seed = 64;
    let mut map = World::new(seed);
    let y = rustcraft_voxel::spawn(seed)[1];
    for x in -3..=3 {
        for z in -3..=3 {
            map.set(x, y - 1, z, Block::Dirt);
            for h in y..=y + 4 {
                map.set(x, h, z, Block::Air);
            }
        }
    }
    map.set(0, y, -1, Block::Log);
    map.set(0, y, -2, Block::Chest);
    let path = root.join("scene.rcvox");
    map.save(&path)?;
    cfg.import = Some(path);
    let host = RunningHost::start(cfg.clone()).await?;
    let target = || Target::direct(host.address, cfg.code.clone());
    let mut builder = AgentClient::connect(target(), "Builder", &root.join("builder")).await?;
    let first = play(&mut builder, json!({"turn":-30,"tilt":-32})).await?;
    assert_eq!(first["crosshair"]["name"], "Log", "{first}");
    assert_eq!(first["crosshair"]["reachable"], true);
    for key in [
        "seed", "player", "feet", "clock", "tick", "entities", "peers", "patches", "explorer",
        "chest", "slots",
    ] {
        assert!(first.get(key).is_none(), "{key}");
    }
    play(&mut builder, json!({"action":"mine"})).await?;
    // Drops become collectible after ten ticks.
    let picked_up = play(&mut builder, json!({"ticks":12})).await?;
    assert!(picked_up["belt"][0].is_string(), "{picked_up}");
    let inventory = play(&mut builder, json!({"action":"inventory"})).await?;
    assert_eq!(inventory["screen"], "inventory");
    assert!(inventory.get("view").is_none());
    for target in ["belt1", "grid1"] {
        play(&mut builder, json!({"action":"click","target":target})).await?;
    }
    let crafted = play(&mut builder, json!({"action":"click","target":"result"})).await?;
    let planks = &crafted["slots"]["belt1"];
    assert!(
        planks.as_str().is_some_and(|s| s.ends_with("×4")),
        "{crafted}"
    );
    play(&mut builder, json!({"action":"close"})).await?;
    let open = play(&mut builder, json!({"action":"use","tilt":10})).await?;
    assert_eq!(open["screen"], "chest", "{open}");
    play(&mut builder, json!({"action":"click","target":"belt1"})).await?;
    let stored = play(
        &mut builder,
        json!({"action":"click","target":"chest2","secondary":true}),
    )
    .await?;
    assert!(stored["slots"]["chest2"].is_string(), "{stored}");
    assert!(stored["cursor"].as_str().unwrap().ends_with("×3"));
    play(&mut builder, json!({"action":"click","target":"belt1"})).await?;
    let closed = play(&mut builder, json!({"action":"close"})).await?;
    assert!(closed.get("slots").is_none());
    assert!(
        play(&mut builder, json!({"action":"click","target":"chest2"})).await?["error"].is_string()
    );
    drop(builder);
    host.shutdown().await?;
    // A normal client with the same identity resumes the very same character.
    let host = RunningHost::start(cfg.clone()).await?;
    let (mut desktop, _) = Client::connect(
        Target::direct(host.address, cfg.code),
        "Builder",
        &root.join("builder"),
    )
    .await?;
    let frame = desktop.exchange(Input::default()).await?;
    let held = frame.explorer.pack.items.belt[0].context("Missing crafted planks")?;
    assert_eq!((held.id, held.count), (5, 3));
    drop(desktop);
    host.shutdown().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_agents_share_admission_and_chat_with_a_desktop_player() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let cfg = config(root);
    let host = RunningHost::start(cfg.clone()).await?;
    let target = || Target::direct(host.address, cfg.code.clone());
    let a = root.join("one");
    let b = root.join("two");
    assert!(
        AgentClient::connect(Target::direct(host.address, String::new()), "One", &a)
            .await
            .is_err()
    );
    let (mut one, mut two) = tokio::try_join!(
        AgentClient::connect(target(), "One", &a),
        AgentClient::connect(target(), "Two", &b)
    )?;
    assert!(AgentClient::connect(target(), "Copy", &a).await.is_err());
    let (mut desktop, _) = Client::connect(target(), "Three", &root.join("three")).await?;
    assert!(
        AgentClient::connect(target(), "Full", &root.join("extra"))
            .await
            .is_err()
    );
    assert_eq!(host.player_names().await.len(), 3);
    host.console("op One").await?;
    for denied in [
        json!({"action":"chat","text":" /give One 1 64"}),
        json!({"action":"fly"}),
        json!({"action":"choose","index":1}),
        json!({"forward":2}),
        json!({"slot":0}),
        json!({"ticks":201}),
    ] {
        assert!(play(&mut one, denied).await?["error"].is_string());
    }
    let (first, second) = tokio::try_join!(
        play(&mut one, json!({"action":"chat","text":"Hello!"})),
        play(&mut two, json!({"forward":1,"ticks":5,"slot":4}))
    )?;
    assert!(first["belt"].as_array().unwrap().iter().all(Value::is_null));
    assert_eq!(second["slot"], 4);
    assert!(second["chat"].to_string().contains("Hello!"));
    let frame = desktop
        .exchange_chat(Input::default(), Some("Welcome".into()))
        .await?;
    assert_eq!(frame.peers.len(), 2);
    assert!(frame.chat.iter().any(|s| s.contains("Hello!")));
    let positions: Vec<_> = frame.peers.iter().map(|p| p.feet).collect();
    assert_ne!(positions[0], positions[1]);
    assert!(one.exchange(None).await?.is_empty());
    assert!(
        play(&mut one, json!({})).await?["chat"]
            .to_string()
            .contains("Welcome")
    );
    let help = play(&mut one, json!({"action":"chat","text":"/help"})).await?;
    let commands = help["chat"].to_string();
    assert!(commands.contains("/tell") && !commands.contains("/give"));
    let sent = play(&mut one, json!({"action":"chat","text":"/w Two private"})).await?;
    assert!(sent["chat"].to_string().contains("To Two: private"));
    assert!(
        play(&mut two, json!({})).await?["chat"]
            .to_string()
            .contains("From One: private")
    );
    let later = desktop.exchange(Input::default()).await?;
    assert!(!later.chat.iter().any(|s| s.contains("private")));
    assert_eq!(
        positions,
        later.peers.iter().map(|p| p.feet).collect::<Vec<_>>()
    );
    drop((one, two, desktop));
    host.shutdown().await
}

#[tokio::test]
async fn creative_palette_uses_the_same_choices_as_the_native_client() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let cfg = config(tmp.path());
    let host = RunningHost::start_with_rules(cfg.clone(), Mode::Creative, true).await?;
    let mut agent =
        AgentClient::connect(Target::direct(host.address, cfg.code), "Art", tmp.path()).await?;
    play(&mut agent, json!({"action":"inventory"})).await?;
    let found = play(&mut agent, json!({"action":"search","text":"red wool"})).await?;
    let choices = found["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 3);
    for (choice, name) in choices
        .iter()
        .zip(["Red Wool", "Red Wool Slab", "Red Wool Stairs"])
    {
        assert_eq!(choice["name"], name);
    }
    let chosen = play(
        &mut agent,
        json!({"action":"choose","slot":5,"index":found["choices"][0]["index"]}),
    )
    .await?;
    assert!(chosen["belt"][4].as_str().unwrap().starts_with("Red Wool"));
    assert!(chosen.get("health").is_none());
    drop(agent);
    host.shutdown().await
}

fn cli(args: &[&str], data: &str) -> Result<Vec<Value>> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rustcraft-agent"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child.stdin.take().unwrap().write_all(data.as_bytes())?;
    let output = child.wait_with_output()?;
    assert!(output.status.success());
    String::from_utf8(output.stdout)?
        .lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

#[tokio::test]
async fn solo_reopens_a_loopback_profile_without_replacing_the_keys() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let cfg = config(tmp.path());
    let profile = tmp.path().join("network");
    let host = RunningHost::start(cfg.clone()).await?;
    let target = Target::direct(host.address, cfg.code);
    let mut client = AgentClient::connect(target, "Agent", &profile).await?;
    assert_eq!(play(&mut client, json!({"slot":7})).await?["slot"], 7);
    drop(client);
    host.shutdown().await?;
    let player = std::fs::read(profile.join("player.key"))?;
    let cert = std::fs::read(cfg.folder.join("host.key"))?;
    let args = ["--profile", tmp.path().to_str().unwrap()];
    let out = cli(&args, "{}\n{\"action\":\"chat\",\"text\":\"/stop\"}\n{}\n")?;
    assert_eq!(out[0]["slot"], 7);
    assert_eq!(out[2]["screen"], "play");
    assert_eq!(std::fs::read(profile.join("player.key"))?, player);
    assert_eq!(std::fs::read(cfg.folder.join("host.key"))?, cert);
    Ok(())
}

#[test]
fn json_lines_recover_and_save_on_eof() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let args = ["--profile", tmp.path().to_str().unwrap()];
    let input = format!(
        "bad\n{}\n[]\n{{\"seed\":42}}\n{{\"slot\":7}}\n",
        "a".repeat(9000)
    );
    let out = cli(&args, &input)?;
    assert_eq!(out.len(), 5);
    assert!(out[..4].iter().all(|v| v["error"].is_string()));
    assert_eq!(out[4]["slot"], 7);
    let profile = tmp.path().join("network");
    let original = std::fs::read(profile.join("player.key"))?;
    assert_eq!(cli(&args, "{}\n")?[0]["slot"], 7);
    assert_eq!(std::fs::read(profile.join("player.key"))?, original);
    assert!(!tmp.path().join("world/host.key").exists());
    assert!(!profile.join("trusted-hosts").exists());
    Ok(())
}

#[test]
fn incomplete_mcp_handshakes_and_notifications_never_start_a_player() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let profile = tmp.path().join("unused");
    let out = cli(
        &["--mcp", "--profile", profile.to_str().unwrap()],
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","method":"initialize","id":1,"params":{}}
{"jsonrpc":"2.0","method":"tools/call","id":2,"params":{"name":"play"}}
{"jsonrpc":"2.0","method":"initialize","id":3,"params":{"protocolVersion":"unknown","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}
{"jsonrpc":"2.0","method":"tools/call","id":4,"params":{"name":"play"}}
{"jsonrpc":"2.0","method":"ping","id":5}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","method":"tools/call","params":{"name":"play"}}
{"jsonrpc":"2.0","method":"tools/list","id":6}
"#,
    )?;
    assert_eq!(out.len(), 6);
    assert_eq!(out[0]["error"]["code"], -32602);
    assert_eq!(out[1]["error"]["code"], -32002);
    assert_eq!(out[2]["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(out[3]["error"]["code"], -32002);
    assert_eq!(out[4]["result"], json!({}));
    assert_eq!(out[5]["result"]["tools"][0]["name"], "play");
    assert!(!profile.exists());
    Ok(())
}

#[test]
fn mcp_discovery_notification_and_tool_calls() -> Result<()> {
    let out = cli(
        &["--mcp", "--temporary"],
        r#"{"jsonrpc":"2.0","method":"initialize","id":1,"params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","method":"tools/list","id":2}
{"jsonrpc":"2.0","method":"tools/call","id":"look","params":{"name":"play","arguments":{}}}
{"jsonrpc":"2.0","method":"tools/call","id":4,"params":{"name":"play","arguments":{"teleport":true}}}
"#,
    )?;
    assert_eq!(out.len(), 4);
    assert_eq!(out[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(out[1]["result"]["tools"][0]["name"], "play");
    assert_eq!(out[2]["id"], "look");
    let obs: Value =
        serde_json::from_str(out[2]["result"]["content"][0]["text"].as_str().unwrap())?;
    assert_eq!(obs["screen"], "play");
    assert_eq!(out[3]["result"]["isError"], true);
    Ok(())
}
