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
            advertised: None,
            directory: None,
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
        advertised: None,
        directory: None,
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
            .env("RUSTCRAFT_ADVANCE_TIME", "false")
            .env("RUSTCRAFT_SLEEP_PERCENTAGE", "55")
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
            "advance_time": false, "sleep_percentage": 55
        })
    );
    Ok(())
}
