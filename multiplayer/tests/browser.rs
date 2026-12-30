//! Exercise browser and native transports against one real authority.
use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::SigningKey;
use rustcraft_net::{
    Frame, Hello, Input, PROTOCOL, Request, Welcome,
    client::{Client, Target},
    host::{Config, RunningHost},
    web_proof,
};
use std::{fs, io::Write, net::SocketAddr, sync::Arc, time::Duration};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::{client_async, connect_async, tungstenite::client::IntoClientRequest};

#[path = "support/browser.rs"]
mod browser;
use browser::Browser;
#[path = "support/server.rs"]
mod server;
use server::Server;

async fn join(url: &str, key: &SigningKey, code: &str) -> Result<(Browser, Welcome)> {
    browser::join(url, key, "Browser", code).await
}

async fn frame(web: &mut Browser, text: &str) -> Result<Frame> {
    browser::exchange(
        web,
        Request {
            input: Input::default(),
            chat: Some(text.into()),
        },
    )
    .await
}

#[tokio::test]
async fn pipelined_quic_and_browser_clicks_keep_order_beside_an_agent() -> Result<()> {
    use futures_util::{SinkExt, StreamExt};
    use rustcraft_net::{agent::Action, client::AgentClient};
    use rustcraft_survival::{
        life::{Command, Station},
        progress::Mode,
    };
    use tokio_tungstenite::tungstenite::Message;

    let dir = tempfile::tempdir()?;
    let host = RunningHost::start_with_web(
        Config {
            bind: "127.0.0.1:0".parse()?,
            name: "Input queue".into(),
            seed: "64".into(),
            folder: dir.path().join("save"),
            import: None,
            capacity: 3,
            code: String::new(),
            lan: false,
        },
        Mode::Survival,
        true,
        Default::default(),
        Some("127.0.0.1:0".parse()?),
    )
    .await?;
    let target = || Target::direct(host.address, String::new());
    let (mut native, _) = Client::connect(target(), "Native", &dir.path().join("native")).await?;
    let url = format!("ws://{}", host.web_address.unwrap());
    let (mut web, welcome) = join(&url, &SigningKey::from_bytes(&[8; 32]), "").await?;
    welcome.into_arrival()?;
    let mut agent = AgentClient::connect(target(), "Agent", &dir.path().join("agent")).await?;
    let (mut tx, mut rx) = native.split();
    for seq in 1..=8 {
        let input = Input {
            yaw: seq as f32 / 8.,
            command: match seq {
                5 | 7 => Some(Command::Inventory),
                6 | 8 => Some(Command::Close),
                _ => None,
            },
            ..Default::default()
        };
        tx.send(input, None).await?;
        let bytes = postcard::to_allocvec(&Request { input, chat: None })?;
        web.send(Message::Binary(bytes.into())).await?;
    }
    let view = agent.exchange(Some(&Action::default())).await?;
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&view)?["screen"],
        "play"
    );
    for browser in [false, true] {
        let mut covered = 0;
        let mut previous = 0;
        let mut opened = 0;
        while covered < 8 {
            let frame = if browser {
                let msg = tokio::time::timeout(Duration::from_secs(8), web.next())
                    .await?
                    .context("missing browser reply")??;
                Frame::from_web_packet(&msg.into_data())?
            } else {
                rx.receive().await?
            };
            assert!(frame.tick > previous);
            assert!((previous + 1..=frame.tick).contains(&frame.resolved.sampled_at));
            previous = frame.tick;
            covered += frame.acknowledged;
            assert_eq!(frame.resolved.through, u64::from(covered));
            assert!(covered <= 8);
            assert_eq!(frame.player.yaw, f32::from(covered) / 8.);
            let pack = matches!(frame.explorer.station, Station::Pack);
            assert_eq!(pack, matches!(covered, 5 | 7));
            opened += usize::from(pack);
        }
        assert_eq!(opened, 2);
    }
    drop((native, web, agent));
    host.shutdown().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_tosses_form_one_pile_on_both_transports() -> Result<()> {
    use rustcraft_survival::{
        creative,
        life::{Body, Command},
        progress::Mode,
    };
    let dir = tempfile::tempdir()?;
    let course = dir.path().join("uplands.rcvox");
    rustcraft_voxel::World::with_generator(64, rustcraft_voxel::Generator::Uplands)
        .save(&course)?;
    let host = RunningHost::start_with_web(
        Config {
            bind: "127.0.0.1:0".parse()?,
            name: "Ground items".into(),
            seed: "64".into(),
            folder: dir.path().join("save"),
            import: Some(course),
            capacity: 2,
            code: String::new(),
            lan: false,
        },
        Mode::Creative,
        true,
        Default::default(),
        Some("127.0.0.1:0".parse()?),
    )
    .await?;
    let (mut native, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Builder",
        &dir.path().join("player"),
    )
    .await?;
    let url = format!("ws://{}", host.web_address.unwrap());
    let (mut web, welcome) = join(&url, &SigningKey::from_bytes(&[8; 32]), "").await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let block = creative::stack(0).unwrap();
    let piles = |frame: Frame| {
        frame
            .entities
            .into_iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if s.id == block.id => Some((e.id, s.count)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let command = |cmd| Input {
        pitch: -1.54,
        command: Some(cmd),
        ..Default::default()
    };
    for cmd in [Command::Inventory, Command::CreativeSlot(0), Command::Close] {
        native.exchange(command(cmd)).await?;
    }
    for count in 1..=5 {
        let current = piles(native.exchange(command(Command::Toss)).await?);
        assert_eq!(current.iter().map(|p| p.1).sum::<u8>(), count);
    }
    let mut result = Vec::new();
    for _ in 0..24 {
        result = piles(native.exchange(Input::default()).await?);
        if result.len() == 1 {
            break;
        }
    }
    assert!(matches!(result.as_slice(), [(_, 5)]), "{result:?}");
    let request = || Request {
        input: Input::default(),
        chat: None,
    };
    let snapshot = browser::exchange(&mut web, request()).await?;
    assert!(snapshot.collections.is_empty());
    assert_eq!(piles(snapshot), result);
    let mut transfer = None;
    for _ in 0..45 {
        let f = native.exchange(Input::default()).await?;
        if !f.collections.is_empty() {
            assert_eq!(f.collections.len(), 1);
            transfer = Some(f.collections[0]);
            break;
        }
    }
    let mut receipt = transfer.context("native client never received the transfer")?;
    assert!(
        matches!(receipt.kind, rustcraft_survival::life::Collected::Item {
        stack, entity, complete: true
    } if stack.count == 5 && entity == result[0].0)
    );
    receipt.local = !receipt.local;
    let snapshot = browser::exchange(&mut web, request()).await?;
    assert_eq!(snapshot.collections, [receipt]);
    assert!(piles(snapshot).is_empty());
    drop((web, native));
    host.shutdown().await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_world_shares_invites_chat_permissions_and_players() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let cfg = Config {
        bind: "127.0.0.1:0".parse()?,
        name: "Bridge".into(),
        seed: "64".into(),
        folder: dir.path().join("save"),
        import: None,
        capacity: 3,
        code: "private-demo".into(),
        lan: false,
    };
    let host = RunningHost::start_with_web(
        cfg,
        Default::default(),
        true,
        Default::default(),
        Some("127.0.0.1:0".parse()?),
    )
    .await?;
    let url = format!("ws://{}", host.web_address.unwrap());
    assert!(connect_async(&url).await.is_err());
    for origin in [
        "https://rustcraft.breadsticklabs.com.example.org",
        "https://rustcraft.breadsticklabs.com:8123",
        "http://rustcraft.breadsticklabs.com",
    ] {
        let mut request = url.as_str().into_client_request()?;
        request.headers_mut().insert("Origin", origin.parse()?);
        assert!(
            matches!(
                connect_async(request).await,
                Err(tokio_tungstenite::tungstenite::Error::Http(response)) if response.status() == 403
            ),
            "{origin}"
        );
    }
    let key = SigningKey::from_bytes(&[4; 32]);
    assert!(matches!(
        join(&url, &key, "").await?.1,
        Welcome::Rejected(_)
    ));
    let (mut native, arrival) = Client::connect(
        Target::direct(host.address, "private-demo".into()),
        "Desktop",
        &dir.path().join("user"),
    )
    .await?;
    let (mut web, welcome) = join(&url, &key, "private-demo").await?;
    let Welcome::Ready(spawn) = welcome else {
        panic!("web client rejected")
    };
    assert_eq!(spawn.seed, arrival.seed);
    let browser = frame(&mut web, "hello from the browser").await?;
    assert_eq!(browser.peers[0].name, "Desktop");
    let desktop = native
        .exchange_chat(Input::default(), Some("hello from desktop".into()))
        .await?;
    assert_eq!(desktop.peers[0].name, "Browser");
    assert!(
        desktop
            .chat
            .iter()
            .any(|line| line.contains("hello from the browser"))
    );
    let chat = frame(&mut web, "/stop").await?.chat;
    assert!(chat.iter().any(|line| line.contains("hello from desktop")));
    assert!(chat.iter().any(|line| line.contains("permission required")));
    let (mut observer, _) = Client::connect(
        Target::direct(host.address, "private-demo".into()),
        "Observer",
        &dir.path().join("observer"),
    )
    .await?;
    let whispered = frame(&mut web, "/msg Desktop secret").await?;
    assert_eq!(
        whispered
            .chat
            .iter()
            .filter(|s| *s == "To Desktop: secret")
            .count(),
        1
    );
    let reply = native
        .exchange_chat(Input::default(), Some("/w Browser private".into()))
        .await?;
    assert_eq!(
        reply
            .chat
            .iter()
            .filter(|s| *s == "From Browser: secret")
            .count(),
        1
    );
    assert!(
        !observer
            .exchange(Input::default())
            .await?
            .chat
            .iter()
            .any(|s| s.contains("secret") || s.contains("private"))
    );
    let received = frame(&mut web, "/help w").await?;
    assert_eq!(
        received
            .chat
            .iter()
            .filter(|s| *s == "From Desktop: private")
            .count(),
        1
    );
    assert!(received.chat.iter().any(|s| s.contains("/tell <player>")));
    drop(observer);
    host.console("kick Browser").await?;
    let (mut replacement, welcome) = join(&url, &key, "private-demo").await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    assert!(frame(&mut web, "old session").await.is_err());
    let fresh = frame(&mut replacement, "new session").await?;
    assert!(fresh.peers.iter().any(|p| p.name == "Desktop"));
    assert!(
        !fresh
            .chat
            .iter()
            .any(|s| s.contains("private") || s.contains("secret") || s.contains("old session"))
    );
    host.shutdown().await
}

fn pem(label: &str, data: &[u8]) -> String {
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        STANDARD.encode(data)
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dedicated_wss_checks_tls_origin_invite_and_world_settings() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let world = dir.path().join("world");
    let chain = dir.path().join("chain.pem");
    let key = dir.path().join("server.pem");
    let invite = dir.path().join("invite");
    let code = "test-invite-1234";
    let id = SigningKey::from_bytes(&[9; 32]);
    let second = SigningKey::from_bytes(&[8; 32]);
    let banned = SigningKey::from_bytes(&[7; 32]);
    let public = |key: &SigningKey| hex::encode(key.verifying_key().to_bytes());
    let rcgen::CertifiedKey { cert, key_pair } =
        rcgen::generate_simple_self_signed(vec!["localhost".into()])?;
    fs::write(&chain, pem("CERTIFICATE", cert.der()))?;
    fs::write(&key, pem("PRIVATE KEY", &key_pair.serialize_der()))?;
    fs::write(&invite, format!("{code}\r\n"))?;
    let (mut process, output) = Server::spawn(
        Server::command()
            .env("RUSTCRAFT_BIND", "127.0.0.1:0")
            .env("RUSTCRAFT_WEB", "127.0.0.1:0")
            .env("RUSTCRAFT_WEB_TLS_CERT", &chain)
            .env("RUSTCRAFT_WEB_TLS_KEY", &key)
            .env(
                "RUSTCRAFT_WEB_ORIGINS",
                "https://play.example.org:443/,https://second.example.org:8443",
            )
            .env("RUSTCRAFT_ACCESS", "private")
            .env("RUSTCRAFT_JOIN_CODE_FILE", &invite)
            .env("RUSTCRAFT_WHITELIST", "true")
            .env("RUSTCRAFT_OPERATOR_KEYS", public(&id))
            .env(
                "RUSTCRAFT_ALLOWED_KEYS",
                format!("{}, {}", public(&second), public(&banned)),
            )
            .env("RUSTCRAFT_BANNED_KEYS", public(&banned))
            .env("RUSTCRAFT_WORLD", &world)
            .env("RUSTCRAFT_CAPACITY", "1")
            .env("RUSTCRAFT_SEED", "42")
            .args(["--seed", "64"])
            .env("RUSTCRAFT_CREATIVE", "true")
            .env("RUSTCRAFT_NO_STRUCTURES", "true")
            .env("RUSTCRAFT_NO_LAN", "true")
            .env("RUSTCRAFT_DIFFICULTY", "easy")
            .env("RUSTCRAFT_SPAWN_ANIMALS", "false")
            .env("RUSTCRAFT_NATURAL_REGENERATION", "false")
            .env("RUSTCRAFT_SHOW_ADVANCEMENT_MESSAGES", "false")
            .env("RUSTCRAFT_ADVANCE_TIME", "false")
            .env("RUSTCRAFT_SLEEP_PERCENTAGE", "55")
            .env("RUSTCRAFT_WATER_SOURCE_CONVERSION", "false")
            .env("RUSTCRAFT_LAVA_SOURCE_CONVERSION", "true")
            .env("RUSTCRAFT_SPAWN_MONSTERS", "false")
            .env("RUSTCRAFT_PVP", "false"),
    )?;
    let addr: SocketAddr = loop {
        let line = output.recv_timeout(Duration::from_secs(10))?;
        assert!(!line.contains(code));
        if let Some(info) = line.strip_prefix("Browser WSS listening on ") {
            break info
                .split_whitespace()
                .next()
                .context("missing WSS port")?
                .parse()?;
        }
    };
    assert!(!world.join("join-code").exists());
    assert!(connect_async(format!("ws://{addr}")).await.is_err());
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert.der().clone())?;
    #[expect(deprecated, reason = "Match the server's ring TLS provider")]
    let provider = rustls::crypto::ring::default_provider();
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let connector = TlsConnector::from(Arc::new(config));
    let connect = async |origin: &str| {
        let socket = connector
            .connect("localhost".try_into()?, TcpStream::connect(addr).await?)
            .await?;
        let mut request = format!("wss://localhost:{}/game", addr.port()).into_client_request()?;
        request.headers_mut().insert("Origin", origin.parse()?);
        let (web, _) = client_async(request, socket).await?;
        anyhow::Ok(web)
    };
    assert!(connect("https://play.example.org.fake").await.is_err());
    let bad = connect("https://second.example.org:8443").await?;
    let (_, rejected) = browser::authenticate(bad, &id, "Guest", "wrong-code").await?;
    assert!(matches!(rejected, Welcome::Rejected(message) if message.contains("current invite")));
    let old = connect("https://play.example.org").await?;
    let (_, rejected) =
        browser::authenticate_version(old, &id, "Guest", code, PROTOCOL - 1).await?;
    assert!(
        matches!(rejected, Welcome::Rejected(message) if message.contains(env!("CARGO_PKG_VERSION")))
    );
    let denied = connect("https://play.example.org").await?;
    let (_, denied) = browser::authenticate(denied, &banned, "Guest", code).await?;
    assert!(matches!(denied, Welcome::Rejected(reason) if reason.contains("banned")));
    let unknown = connect("https://play.example.org").await?;
    let (_, denied) =
        browser::authenticate(unknown, &SigningKey::from_bytes(&[6; 32]), "Guest", code).await?;
    assert!(matches!(denied, Welcome::Rejected(reason) if reason.contains("invitation")));
    let good = connect("https://play.example.org").await?;
    let (mut web, welcome) = browser::authenticate(good, &id, "Guest", code).await?;
    let Welcome::Ready(arrival) = welcome else {
        panic!("WSS join failed")
    };
    assert_eq!(arrival.seed, 64);
    assert_eq!(arrival.generator, rustcraft_voxel::Generator::WILDERNESS);
    let frame = browser::exchange(
        &mut web,
        Request {
            input: Input::default(),
            chat: Some("/save-all".into()),
        },
    )
    .await?;
    assert_eq!(
        frame.explorer.mode,
        rustcraft_survival::progress::Mode::Creative
    );
    assert!(
        frame
            .chat
            .iter()
            .any(|line| line.contains("World save requested"))
    );
    let extra = connect("https://rustcraft.breadsticklabs.com").await?;
    let (_, full) = browser::authenticate(extra, &second, "Second", code).await?;
    assert!(matches!(full, Welcome::Rejected(message) if message.contains("full")));
    process
        .0
        .stdin
        .take()
        .context("missing command input")?
        .write_all(b"stop\n")?;
    process.wait_until_stopped()?;
    for line in output {
        assert!(!line.contains(code));
    }
    let save = fs::read(world.join("level.rcnet"))?;
    let saved: serde_json::Value = serde_json::from_slice(&save[1..])?;
    assert_eq!(
        saved["life"]["rules"],
        serde_json::json!({
            "difficulty": "Easy", "spawn_animals": false, "spawn_monsters": false, "pvp": false,
            "natural_regeneration": false, "advance_time": false, "sleep_percentage": 55,
            "show_advancement_messages": false,
            "mob_griefing": true, "water_source_conversion": false, "lava_source_conversion": true
        })
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_late_quic_observer_sees_the_browser_passenger_take_the_helm() -> Result<()> {
    use rustcraft_survival::{
        creative,
        life::{Body, Command},
        progress::Mode,
    };
    use rustcraft_voxel::{
        Block, World,
        vehicles::{VehicleKind, VehicleView},
    };
    let dir = tempfile::tempdir()?;
    let course = dir.path().join("river.rcvox");
    let seed = 64;
    let y = rustcraft_voxel::spawn(seed)[1];
    let mut world = World::new(seed);
    for x in -3_i32..=3 {
        for z in -35..=2 {
            world.set(x, y - 2, z, Block::Stone);
            world.set(
                x,
                y - 1,
                z,
                if x.abs() < 3 && z < 0 && z > -35 {
                    Block::Water
                } else {
                    Block::Stone
                },
            );
            for h in 0..=4 {
                world.set(x, y + h, z, Block::Air);
            }
        }
    }
    world.save(&course)?;
    let host = RunningHost::start_with_web(
        Config {
            bind: "127.0.0.1:0".parse()?,
            name: "Dock".into(),
            seed: seed.to_string(),
            folder: dir.path().join("save"),
            import: Some(course),
            capacity: 3,
            code: String::new(),
            lan: false,
        },
        Mode::Creative,
        true,
        Default::default(),
        Some("127.0.0.1:0".parse()?),
    )
    .await?;
    let target = || Target::direct(host.address, String::new());
    let (mut driver, _) = Client::connect(target(), "Driver", &dir.path().join("driver")).await?;
    let url = format!("ws://{}", host.web_address.unwrap());
    let (mut web, welcome) = join(&url, &SigningKey::from_bytes(&[8; 32]), "").await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let boat = creative::PALETTE
        .iter()
        .position(|&key| key == (333, 0))
        .unwrap() as u16;
    let command = |cmd| Input {
        pitch: -1.72f32.atan2(2.),
        command: Some(cmd),
        ..Default::default()
    };
    for cmd in [
        Command::Inventory,
        Command::CreativeSlot(boat),
        Command::Close,
        Command::Use,
    ] {
        driver.exchange(command(cmd)).await?;
    }
    let start = driver.exchange(command(Command::Use)).await?;
    let first = start.explorer.mount.context("driver")?;
    let request = |input| Request { input, chat: None };
    let aboard = browser::exchange(&mut web, request(command(Command::Use))).await?;
    let second = aboard.explorer.mount.context("passenger")?;
    assert_ne!(first, second);
    let (mut observer, _) =
        Client::connect(target(), "Witness", &dir.path().join("observer")).await?;
    let view = |f: &Frame| {
        f.entities
            .iter()
            .find_map(|e| match e.body {
                Body::Vehicle(kind @ VehicleKind::Boat, yaw) => Some(VehicleView {
                    id: e.id,
                    at: e.at,
                    kind,
                    yaw,
                }),
                _ => None,
            })
            .unwrap()
    };
    let full = observer.exchange(command(Command::Use)).await?;
    assert!(full.explorer.mount.is_none());
    assert_eq!(full.peers.len(), 2);
    for seat in 0..2 {
        assert!(
            full.peers
                .iter()
                .any(|p| Some(p.feet) == view(&full).seat(seat))
        );
    }
    let row = Input {
        movement: [0, 1],
        ..Default::default()
    };
    for _ in 0..6 {
        let f = driver.exchange(row).await?;
        assert_eq!(Some(f.player.feet), view(&f).seat(0));
    }
    tokio::time::sleep(Duration::from_millis(110)).await;
    let moving = browser::exchange(&mut web, request(Input::default())).await?;
    assert_eq!(Some(moving.player.feet), view(&moving).seat(1));
    assert!(view(&moving).at[2] < view(&full).at[2]);
    let left = driver.exchange(command(Command::Dismount)).await?;
    assert!(left.explorer.mount.is_none());
    let promoted = browser::exchange(&mut web, request(row)).await?;
    assert_eq!(promoted.explorer.mount, Some(second));
    assert_eq!(Some(promoted.player.feet), view(&promoted).seat(0));
    let seen = observer.exchange(Input::default()).await?;
    assert!(
        seen.peers
            .iter()
            .any(|p| Some(p.feet) == view(&seen).seat(0))
    );
    drop((driver, observer, web));
    host.shutdown().await
}
