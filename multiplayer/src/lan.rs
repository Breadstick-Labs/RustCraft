use crate::{host::Config, wire::PROTOCOL};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    net::{IpAddr, SocketAddr},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};
use tokio::net::UdpSocket;

pub const PORT: u16 = 45211;
const QUERY: &[u8] = b"RUSTCRAFT-LAN/2?";
#[derive(Clone, Serialize, Deserialize)]
struct Beacon {
    protocol: u32,
    name: String,
    port: u16,
    players: u32,
    capacity: u32,
    cert: [u8; 32],
}
#[derive(Clone)]
pub struct LanGame {
    pub name: String,
    pub address: SocketAddr,
    pub players: u32,
    pub capacity: u32,
    pub fingerprint: [u8; 32],
}

pub(crate) async fn advertise(
    config: Config,
    port: u16,
    fingerprint: [u8; 32],
    occupancy: Arc<AtomicU32>,
) -> Result<()> {
    let socket = UdpSocket::bind(("0.0.0.0", PORT)).await?;
    let mut buf = [0; 64];
    loop {
        let (n, peer) = socket.recv_from(&mut buf).await?;
        if &buf[..n] != QUERY {
            continue;
        }
        let beacon = Beacon {
            protocol: PROTOCOL,
            name: config.name.clone(),
            port,
            players: occupancy.load(Ordering::Relaxed),
            capacity: config.capacity,
            cert: fingerprint,
        };
        socket
            .send_to(&postcard::to_allocvec(&beacon)?, peer)
            .await?;
    }
}
pub async fn browse() -> Result<Vec<LanGame>> {
    let socket = UdpSocket::bind(("0.0.0.0", 0)).await?;
    socket.set_broadcast(true)?;
    for ip in ["255.255.255.255", "127.0.0.1"] {
        let _ = socket.send_to(QUERY, (ip, PORT)).await;
    }
    let mut games = BTreeMap::new();
    let deadline = tokio::time::Instant::now() + Duration::from_millis(850);
    let mut buf = [0; 1024];
    while let Ok(Ok((len, from))) =
        tokio::time::timeout_at(deadline, socket.recv_from(&mut buf)).await
    {
        let Ok(b) = postcard::from_bytes::<Beacon>(&buf[..len]) else {
            continue;
        };
        if b.protocol != PROTOCOL || b.name.len() > 96 || b.port == 0 {
            continue;
        }
        let address = SocketAddr::new(from.ip(), b.port);
        let game = LanGame {
            name: b.name,
            address,
            players: b.players,
            capacity: b.capacity,
            fingerprint: b.cert,
        };
        // One machine can reply to the loopback and broadcast probes.
        if !games.contains_key(&b.cert) || matches!(from.ip(),IpAddr::V4(ip) if !ip.is_loopback()) {
            games.insert(b.cert, game);
        }
    }
    Ok(games.into_values().collect())
}
