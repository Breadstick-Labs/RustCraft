use crate::wire::PROTOCOL;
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
const QUERY: &[u8] = b"RUSTCRAFT-LAN/3?";
#[derive(Clone, Serialize, Deserialize)]
struct Beacon {
    protocol: u32,
    registry: [u8; 32],
    name: String,
    port: u16,
    players: u32,
    capacity: u32,
    cert: [u8; 32],
}
impl Beacon {
    fn compatible(&self) -> bool {
        self.protocol == PROTOCOL
            && self.registry == rustcraft_survival::wire_fingerprint()
            && self.name.len() <= 96
            && self.port != 0
    }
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
    name: String,
    capacity: u32,
    interface: Option<IpAddr>,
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
        // Broadcast reception needs a wildcard socket. Answer only peers
        // reached through the interface the solo host chose.
        if let Some(ip) = interface
            && !on_interface(peer, ip).await
        {
            continue;
        }
        let beacon = Beacon {
            protocol: PROTOCOL,
            registry: rustcraft_survival::wire_fingerprint(),
            name: name.clone(),
            port,
            players: occupancy.load(Ordering::Relaxed),
            capacity,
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
        if !b.compatible() {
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

async fn on_interface(peer: SocketAddr, ip: IpAddr) -> bool {
    if !matches!(peer.ip(),IpAddr::V4(v) if v.is_private() || v.is_loopback()) {
        return false;
    }
    let Ok(route) = UdpSocket::bind(("0.0.0.0", 0)).await else {
        return false;
    };
    route.connect(peer).await.is_ok() && route.local_addr().is_ok_and(|local| local.ip() == ip)
}

#[test]
fn discovery_filters_same_size_remaps_and_old_versions() {
    let mut beacon = Beacon {
        protocol: PROTOCOL,
        registry: rustcraft_survival::wire_fingerprint(),
        name: "Village".into(),
        port: PORT,
        players: 1,
        capacity: 2,
        cert: [0; 32],
    };
    assert!(beacon.compatible());
    beacon.protocol -= 1;
    assert!(!beacon.compatible());
    beacon.protocol = PROTOCOL;
    beacon.registry[7] ^= 1;
    assert!(!beacon.compatible());
}

#[tokio::test]
async fn solo_announcements_stay_on_the_selected_interface() -> Result<()> {
    let peer: SocketAddr = "127.0.0.1:9988".parse()?;
    assert!(on_interface(peer, peer.ip()).await);
    assert!(!on_interface(peer, "192.168.1.2".parse()?).await);
    assert!(!on_interface("203.0.113.22:9988".parse()?, peer.ip()).await);
    Ok(())
}
