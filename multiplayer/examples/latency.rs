//! Time real inventory transitions without placing or mining blocks.
//! Run with --help. Each profile directory is for one test server only.
#[allow(dead_code)]
#[path = "../../native/src/connection.rs"]
mod connection;

use anyhow::{Context, Result, ensure};
use clap::Parser;
use connection::{Pace, SampledInput};
use ed25519_dalek::Signer;
use futures_util::{
    SinkExt, StreamExt,
    stream::{SplitSink, SplitStream},
};
use rustcraft_net::{
    Arrival, Frame, Hello, Input, MAX_WEB_PACKET, PROTOCOL, Request, Welcome,
    agent::Action,
    client::{AgentClient, Client, Frames, Requests, Target},
    identity, web_proof,
};
use rustcraft_survival::life::{Command, Station};
use std::{
    collections::VecDeque,
    net::SocketAddr,
    path::PathBuf,
    time::{Duration, Instant},
};
use tokio::{
    net::TcpStream,
    time::{sleep_until, timeout},
};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{Message, client::IntoClientRequest, protocol::WebSocketConfig},
};

#[derive(Parser)]
struct Options {
    /// Native IP:port or wss://host (ws:// for local testing).
    address: String,
    /// Directory for persistent probe identities. Never use a real player's profile.
    #[arg(long)]
    profiles: PathBuf,
    /// Number of exchanges after 40 warmup frames. Use a multiple of 10.
    #[arg(long, default_value_t = 300)]
    frames: usize,
    /// Walk the second lane of the disposable interaction fixture, alternating direction.
    #[arg(long)]
    walk: bool,
    /// Limit outstanding requests to one for comparison.
    #[arg(long)]
    serial: bool,
    /// Add a text peer via this native IP:port.
    #[arg(long)]
    agent: Option<SocketAddr>,
    /// Request a stationary agent view once a second instead of just heartbeats.
    #[arg(long, requires = "agent")]
    views: bool,
}
trait Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin {}
impl<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin> Io for T {}
type Socket = WebSocketStream<Box<dyn Io>>;
enum Tx<'a> {
    Native(Requests<'a>),
    Web(SplitSink<Socket, Message>),
}
enum Rx<'a> {
    Native(Frames<'a>),
    Web(SplitStream<Socket>),
}

async fn read<T: serde::de::DeserializeOwned>(rx: &mut SplitStream<Socket>) -> Result<T> {
    let bytes = binary(rx).await?;
    let (data, rest) = postcard::take_from_bytes(&bytes)?;
    ensure!(rest.is_empty(), "Trailing data");
    Ok(data)
}

async fn binary(rx: &mut SplitStream<Socket>) -> Result<tokio_tungstenite::tungstenite::Bytes> {
    loop {
        match rx.next().await.context("WebSocket ended")?? {
            Message::Binary(bytes) => return Ok(bytes),
            Message::Ping(_) | Message::Pong(_) => continue,
            _ => anyhow::bail!("Expected binary frame"),
        }
    }
}

async fn web(options: &Options, profile: &std::path::Path) -> Result<()> {
    let mut req = options.address.as_str().into_client_request()?;
    req.headers_mut()
        .insert("Origin", "http://localhost".parse()?);
    let host = req.uri().host().context("Missing host")?;
    let tls = req.uri().scheme_str() == Some("wss");
    let port = req.uri().port_u16().unwrap_or(if tls { 443 } else { 80 });
    let tcp = TcpStream::connect((host, port)).await?;
    tcp.set_nodelay(true)?;
    let stream: Box<dyn Io> = if tls {
        let roots =
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        #[expect(deprecated, reason = "Match the workspace's ring provider")]
        let provider = rustls::crypto::ring::default_provider();
        let cfg = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(provider))
            .with_safe_default_protocol_versions()?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let tls = tokio_rustls::TlsConnector::from(std::sync::Arc::new(cfg));
        Box::new(tls.connect(host.to_owned().try_into()?, tcp).await?)
    } else {
        Box::new(tcp)
    };
    let cfg = WebSocketConfig::default()
        .max_message_size(Some(MAX_WEB_PACKET))
        .max_frame_size(Some(MAX_WEB_PACKET));
    let (socket, _) = tokio_tungstenite::client_async_with_config(req, stream, Some(cfg)).await?;
    let (mut tx, mut rx) = socket.split();
    let nonce = read(&mut rx).await?;
    let key = identity::player_key(profile)?;
    let hello = Hello {
        protocol: PROTOCOL,
        name: "TimingProbe".into(),
        key: key.verifying_key().to_bytes(),
        signature: key.sign(&web_proof(&nonce)).to_bytes().to_vec(),
        code: String::new(),
        registry: rustcraft_survival::wire_fingerprint().to_vec(),
        skin: vec![],
    };
    tx.send(Message::binary(postcard::to_allocvec(&hello)?))
        .await?;
    let arrival = read::<Welcome>(&mut rx).await?.into_arrival()?;
    measure(options, arrival, Tx::Web(tx), Rx::Web(rx)).await
}

async fn measure(opts: &Options, arrival: Arrival, mut tx: Tx<'_>, mut rx: Rx<'_>) -> Result<()> {
    let start = Instant::now();
    let mut pace = Pace::new(start);
    let mut pending = VecDeque::new();
    let mut sent = 0;
    let mut last_tick = arrival.tick;
    let mut last = start;
    let total = opts.frames + 40;
    println!(
        "seq,send_us,reply_us,elapsed_us,gap_us,depth_at_send,tick,tick_delta,peers,quic_rtt_us,action,station"
    );
    let mut seq = 0;
    while seq < total {
        // A timer must never cancel a partially read QUIC frame.
        let receive = async {
            match &mut rx {
                Rx::Native(rx) => rx.receive().await,
                Rx::Web(rx) => Frame::from_web_packet(&binary(rx).await?),
            }
        };
        tokio::pin!(receive);
        let frame = loop {
            let Some(deadline) = pace
                .deadline()
                .filter(|_| sent < total && (!opts.serial || pending.is_empty()))
            else {
                break receive.await?;
            };
            tokio::select! {
                biased;
                f = &mut receive => break f?,
                _ = sleep_until(deadline.into()) => {}
            }
            let command = match sent % 10 {
                0 => Some(Command::Inventory),
                5 => Some(Command::Close),
                _ => None,
            };
            let input = Input {
                command: if opts.walk { None } else { command },
                movement: if opts.walk {
                    [0, if sent % 20 < 10 { 1 } else { -1 }]
                } else {
                    [0; 2]
                },
                yaw: arrival.player.yaw,
                pitch: arrival.player.pitch,
                slot: arrival.player.slot as u8,
                ..Default::default()
            };
            let now = Instant::now();
            match &mut tx {
                Tx::Native(tx) => tx.send(input, None).await?,
                Tx::Web(tx) => {
                    tx.send(Message::binary(postcard::to_allocvec(&Request {
                        input,
                        chat: None,
                    })?))
                    .await?
                }
            }
            pace.sent(
                now,
                SampledInput {
                    input,
                    sequence: sent as u64 + 1,
                    ..Default::default()
                },
            );
            pending.push_back((now, pending.len() + 1));
            sent += 1;
        };
        let now = Instant::now();
        let rtt = match &tx {
            Tx::Native(tx) => Some(tx.rtt()),
            Tx::Web(_) => None,
        };
        pace.acknowledge_batch(now, rtt, frame.acknowledged)?;
        for _ in 0..frame.acknowledged {
            let (at, depth) = pending.pop_front().context("Orphan frame")?;
            let action = if opts.walk {
                if seq % 20 < 10 { "forward" } else { "back" }
            } else {
                match seq % 10 {
                    0 => "open",
                    5 => "close",
                    _ => "-",
                }
            };
            let station = match frame.explorer.station {
                Station::Pack => "open",
                Station::Closed => "close",
                _ => "other",
            };
            println!(
                "{seq},{},{},{},{},{depth},{},{},{},{},{action},{station}",
                (at - start).as_micros(),
                (now - start).as_micros(),
                (now - at).as_micros(),
                (now - last).as_micros(),
                frame.tick,
                frame.tick.saturating_sub(last_tick),
                frame.peers.len(),
                rtt.map(|r| r.as_micros().to_string()).unwrap_or_default()
            );
            last_tick = frame.tick;
            last = now;
            seq += 1;
        }
    }
    if let Tx::Web(mut sink) = tx {
        sink.close().await?;
    }
    Ok(())
}

async fn run(opts: &Options) -> Result<()> {
    let profile = opts.profiles.join("probe");
    std::fs::create_dir_all(&profile)?;
    if opts.address.starts_with("ws://") || opts.address.starts_with("wss://") {
        return web(opts, &profile).await;
    }
    let target = Target::direct(opts.address.parse()?, String::new());
    let (mut client, arrival) = Client::connect(target, "TimingProbe", &profile).await?;
    let (tx, rx) = client.split();
    measure(opts, arrival, Tx::Native(tx), Rx::Native(rx)).await
}

#[tokio::main]
async fn main() -> Result<()> {
    let opts = Options::parse();
    ensure!(
        (10..=12000).contains(&opts.frames) && opts.frames.is_multiple_of(10),
        "Use 10 to 12000 frames in multiples of 10"
    );
    let limit = Duration::from_secs(30 + opts.frames as u64 / 2);
    timeout(limit, async {
        let Some(addr) = opts.agent else {
            return run(&opts).await;
        };
        let dir = opts.profiles.join("agent");
        std::fs::create_dir_all(&dir)?;
        let mut peer =
            AgentClient::connect(Target::direct(addr, String::new()), "TimingPeer", &dir).await?;
        let views = async {
            let action = Action::default();
            let mut clock =
                tokio::time::interval(Duration::from_secs(if opts.views { 1 } else { 3 }));
            clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                clock.tick().await;
                let reply = peer.exchange(opts.views.then_some(&action)).await?;
                if opts.views {
                    let data: serde_json::Value = serde_json::from_str(&reply)?;
                    ensure!(data.get("error").is_none(), "Agent view failed");
                }
            }
        };
        tokio::select! { r=run(&opts) => r, r=views => r }
    })
    .await?
}
