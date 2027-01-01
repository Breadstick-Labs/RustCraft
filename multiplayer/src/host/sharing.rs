//! A native listener for a running slot. Async tasks own only their links.
//! Each connection can have one outstanding operation in the fixed-size
//! mailbox. Closing discards the entire mailbox, including pending hellos.
use super::{
    endpoint,
    link::Link,
    session::{Admissions, Inputs, verify_identity},
};
use crate::{
    identity,
    operators::{Id, Operators},
    realm::{Baseline, Simulation},
    wire::{Arrival, Frame, Hello, Welcome},
};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    task::{JoinHandle, JoinSet},
    time::timeout,
};
const TIMEOUT: Duration = Duration::from_secs(6);

/// Compare the two screens only. Certificate checks use the full fingerprint.
pub fn host_check(fingerprint: &[u8; 32]) -> String {
    let prefix = hex::encode(&fingerprint[..6]);
    format!("{}-{}-{}", &prefix[..4], &prefix[4..8], &prefix[8..])
}

/// Ask the OS which interface it would use. UDP connect chooses a route
/// without sending a datagram. Try directly connected LANs if offline.
pub fn lan_ipv4() -> Option<Ipv4Addr> {
    private_route(|peer| {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect((peer, 9)).ok()?;
        Some(socket.local_addr().ok()?.ip())
    })
}

fn private_route(mut lookup: impl FnMut(Ipv4Addr) -> Option<IpAddr>) -> Option<Ipv4Addr> {
    [
        Ipv4Addr::new(192, 0, 2, 1),
        Ipv4Addr::new(192, 168, 1, 1),
        Ipv4Addr::new(192, 168, 0, 1),
        Ipv4Addr::new(10, 0, 0, 1),
        Ipv4Addr::new(172, 16, 0, 1),
    ]
    .into_iter()
    .find_map(|peer| match lookup(peer)? {
        IpAddr::V4(ip) if ip.is_private() => Some(ip),
        _ => None,
    })
}

#[test]
fn host_check_preserves_leading_zeroes() {
    let mut fingerprint = [255; 32];
    fingerprint[..6].copy_from_slice(&[0, 1, 0xab, 0xcd, 0x0e, 0xf0]);
    assert_eq!(host_check(&fingerprint), "0001-abcd-0ef0");
}

#[test]
fn lan_routes_require_a_private_interface() {
    assert_eq!(private_route(|_| None), None);
    for ip in [
        Ipv4Addr::UNSPECIFIED,
        Ipv4Addr::LOCALHOST,
        Ipv4Addr::new(203, 0, 113, 9),
    ] {
        assert_eq!(private_route(|_| Some(ip.into())), None);
    }
    let private = Ipv4Addr::new(192, 168, 0, 8);
    assert_eq!(
        private_route(|peer| (peer == Ipv4Addr::new(192, 168, 0, 1)).then_some(private.into())),
        Some(private)
    );
}

pub struct Invitation {
    pub address: SocketAddr,
    pub fingerprint: [u8; 32],
    pub capacity: u32,
    pub code: String,
}

struct Seat {
    removed: bool,
    name: String,
    token: watch::Sender<()>,
    baseline: Baseline,
    reply: Option<Play>,
}

// Only the connection or the slot may own its bounded input receiver
// at a time. Return it with the view instead of sharing a blocking lock.
struct Play {
    inputs: Box<Inputs>,
    reply: oneshot::Sender<Result<(Frame, Box<Inputs>)>>,
}

enum Message {
    Join {
        generation: u64,
        addr: IpAddr,
        hello: Hello,
        token: watch::Sender<()>,
        reply: oneshot::Sender<Result<Arrival>>,
    },
    Play {
        id: Id,
        token: watch::Sender<()>,
        play: Play,
    },
}

pub struct Sharing {
    invite: Invitation,
    occupancy: Arc<AtomicU32>,
    generation: Arc<AtomicU64>,
    endpoint: quinn::Endpoint,
    task: JoinHandle<()>,
    inbox: mpsc::Receiver<Message>,
    seats: BTreeMap<Id, Seat>,
    admissions: Admissions,
    owner_view: Baseline,
    chat: Operators,
    pub(crate) peers: Vec<crate::Peer>,
}

impl Sharing {
    pub(crate) fn start(
        folder: &Path,
        bind: SocketAddr,
        capacity: u32,
        owner: Id,
        require_code: bool,
    ) -> Result<Self> {
        Self::listen(folder, bind, capacity, owner, require_code, |ip| {
            std::net::UdpSocket::bind((ip, 0)).is_ok()
        })
    }

    fn listen(
        folder: &Path,
        bind: SocketAddr,
        capacity: u32,
        owner: Id,
        require_code: bool,
        available: impl Fn(IpAddr) -> bool + Send + 'static,
    ) -> Result<Self> {
        ensure!(
            matches!(bind.ip(), IpAddr::V4(ip) if ip.is_private() || ip.is_loopback()),
            "Select a private IPv4 or loopback address"
        );
        ensure!(
            (2..=crate::MAX_PLAYERS).contains(&capacity),
            "Invalid player limit"
        );
        tokio::runtime::Handle::try_current()?;
        std::fs::create_dir_all(folder)?;
        let keys = identity::HostKey::open(folder)?;
        let fingerprint = Sha256::digest(&keys.cert).into();
        let endpoint = endpoint(bind, keys.cert, keys.key, capacity)?;
        let address = endpoint.local_addr()?;
        let code = if require_code {
            identity::random_join_code()
        } else {
            String::new()
        };
        let admissions = Admissions::private(capacity, code.clone());
        let generation = Arc::new(AtomicU64::new(1));
        let current = generation.clone();
        let listener = endpoint.clone();
        // One outstanding request per connection, plus handshakes.
        let max_tasks = capacity as usize + 20;
        let (tx, inbox) = mpsc::channel(max_tasks);
        let occupancy = Arc::new(AtomicU32::new(1));
        let count = occupancy.clone();
        let task = tokio::spawn(async move {
            let mut tasks = JoinSet::new();
            if !require_code && !address.ip().is_loopback() {
                tasks.spawn(async move {
                    if let Err(error) = crate::lan::advertise(
                        "LAN world".into(),
                        capacity,
                        Some(address.ip()),
                        address.port(),
                        fingerprint,
                        count,
                    )
                    .await
                    {
                        eprintln!("LAN announcement unavailable: {error}");
                    }
                    Ok(())
                });
            }
            let mut monitor = tokio::time::interval(Duration::from_secs(2));
            loop {
                tokio::select! {
                    _ = monitor.tick() => {
                        // Losing a selected interface must never silently move
                        // a world to the wildcard address.
                        if !available(address.ip()) {
                            break;
                        }
                    }
                    Some(_) = tasks.join_next(), if !tasks.is_empty() => {}
                    incoming = listener.accept() => {
                        let Some(incoming) = incoming else { break };
                        if tasks.len() >= max_tasks {
                            incoming.refuse();
                            continue;
                        }
                        let generation = current.load(Ordering::Acquire);
                        tasks.spawn(connect(incoming, tx.clone(), generation));
                    }
                }
            }
            listener.close(0u8.into(), b"Interface unavailable");
        });
        Ok(Self {
            occupancy,
            invite: Invitation {
                address,
                fingerprint,
                capacity,
                code,
            },
            generation,
            endpoint,
            task,
            inbox,
            seats: BTreeMap::new(),
            admissions,
            owner_view: Baseline::default(),
            chat: Operators::private(owner),
            peers: vec![],
        })
    }

    pub(crate) fn message(&mut self, id: Id, text: &str, tick: u64) {
        let reply = self
            .chat
            .run(Some(id), text, tick)
            .map(|(_, line)| line)
            .unwrap_or_else(|e| format!("Error · {e}"));
        if !reply.is_empty() {
            self.chat.reply(&id, &reply);
        }
    }
    pub(crate) fn messages(&mut self, id: &Id) -> Vec<String> {
        self.chat.drained(id)
    }

    pub fn invitation(&self) -> &Invitation {
        &self.invite
    }
    pub fn guests(&self) -> impl Iterator<Item = (Id, &str)> {
        self.seats
            .iter()
            .map(|(&key, seat)| (key, seat.name.as_str()))
    }
    pub fn stopped(&self) -> bool {
        self.task.is_finished()
    }
    pub(crate) fn rotate(&mut self) {
        self.invite.code = identity::random_join_code();
        self.admissions = Admissions::private(self.invite.capacity, self.invite.code.clone());
        self.generation.fetch_add(1, Ordering::Release);
    }
    pub(crate) fn disconnect(&mut self, id: &Id) -> bool {
        if let Some(seat) = self.seats.get_mut(id) {
            seat.removed = true;
            seat.token.send_replace(());
            true
        } else {
            false
        }
    }
    pub(crate) fn close(&mut self, sim: &mut Simulation) {
        self.revoke();
        for id in self.seats.keys() {
            sim.leave(id);
        }
        self.seats.clear();
    }
    fn revoke(&mut self) {
        self.inbox.close();
        self.endpoint.close(0u8.into(), b"Sharing ended");
        self.task.abort();
    }

    pub(crate) fn prepare(&mut self, sim: &mut Simulation, banned: &BTreeSet<Id>) {
        self.seats.retain(|id, seat| {
            if seat.removed || seat.token.is_closed() || banned.contains(id) {
                sim.leave(id);
                self.chat.left(id);
                false
            } else {
                true
            }
        });
        for _ in 0..self.inbox.len() {
            let Ok(request) = self.inbox.try_recv() else {
                break;
            };
            match request {
                Message::Join {
                    generation,
                    addr,
                    hello,
                    token,
                    reply,
                } => {
                    if reply.is_closed() || token.is_closed() {
                        continue;
                    }
                    let result = (|| {
                        ensure!(
                            generation == self.generation.load(Ordering::Acquire),
                            "Invitation expired"
                        );
                        self.admissions.authorize(addr, &hello)?;
                        let key = hello.key;
                        ensure!(!banned.contains(&key), "You are banned from this world");
                        let (arrival, baseline) =
                            sim.admit_guest(key, hello.name.clone(), self.invite.capacity)?;
                        sim.set_skin(key, hello.skin);
                        self.chat.joined(key, hello.name.clone());
                        self.seats.insert(
                            key,
                            Seat {
                                removed: false,
                                name: hello.name,
                                token,
                                baseline,
                                reply: None,
                            },
                        );
                        Ok(arrival)
                    })();
                    let _ = reply.send(result);
                }
                Message::Play {
                    id,
                    token,
                    mut play,
                } => {
                    if let Some(seat) = self.seats.get_mut(&id)
                        && seat.token.same_channel(&token)
                        && !token.is_closed()
                        && seat.reply.is_none()
                        && !play.reply.is_closed()
                    {
                        match play.inputs.drain(sim, &id) {
                            Err(err) => {
                                let _ = play.reply.send(Err(err));
                            }
                            Ok(chat) => {
                                seat.reply = Some(play);
                                if let Some(line) = chat {
                                    self.message(id, &line, sim.tick_number());
                                }
                            }
                        }
                    }
                }
            }
        }
        // Seed the owner and any new guests after the local slot has
        // installed their real saves and before the first shared tick.
        sim.announce_achievements(&mut self.chat);
    }
    pub(crate) fn finish(&mut self, sim: &mut Simulation, owner: &Id) {
        sim.announce_achievements(&mut self.chat);
        self.occupancy
            .store(self.seats.len() as u32 + 1, Ordering::Relaxed);
        for (id, seat) in &mut self.seats {
            if let Some(Play { inputs, reply }) = seat.reply.take() {
                let frame = sim.frame(id, &mut seat.baseline).map(|mut f| {
                    f.chat = self.chat.drained(id);
                    f.acknowledged = inputs.count;
                    (f, inputs)
                });
                let _ = reply.send(frame);
            }
        }
        self.peers = sim.local_peers(owner, &mut self.owner_view);
    }
}
impl Drop for Sharing {
    fn drop(&mut self) {
        self.revoke();
    }
}

async fn connect(
    incoming: quinn::Incoming,
    queue: mpsc::Sender<Message>,
    generation: u64,
) -> Result<()> {
    let conn = timeout(TIMEOUT, incoming).await??;
    let (tx, rx) = timeout(TIMEOUT, conn.accept_bi()).await??;
    let proof = identity::binding(&conn)?;
    let mut link = Link::Native(conn.clone(), tx, rx);
    let (hello, compact) = timeout(TIMEOUT, link.hello()).await??;
    let id = hello.key;
    let (token, mut kicked) = watch::channel(());
    let admission = async {
        verify_identity(&proof, &hello, false)?;
        let (reply, rx) = oneshot::channel();
        queue
            .try_send(Message::Join {
                generation,
                addr: conn.remote_address().ip(),
                hello,
                token: token.clone(),
                reply,
            })
            .map_err(|_| anyhow::anyhow!("World unavailable"))?;
        timeout(TIMEOUT, rx).await??
    }
    .await;
    let arrival = match admission {
        Ok(arrival) => arrival,
        Err(error) => {
            timeout(TIMEOUT, link.send(&Welcome::Rejected(error.to_string()))).await??;
            if let Link::Native(_, mut tx, _) = link {
                tx.finish()?;
                let _ = timeout(TIMEOUT, tx.stopped()).await;
            }
            return Ok(());
        }
    };
    let exchange = async {
        timeout(TIMEOUT, link.send(&Welcome::Ready(arrival))).await??;
        let (mut writer, packets) = link.split();
        let mut inputs = Box::new(Inputs::new(packets));
        loop {
            inputs.begin().await?;
            let (reply, rx) = oneshot::channel();
            queue
                .try_send(Message::Play {
                    id,
                    token: token.clone(),
                    play: Play { inputs, reply },
                })
                .ok()
                .context("World busy")?;
            let (frame, returned) = timeout(TIMEOUT, rx).await???;
            inputs = returned;
            timeout(TIMEOUT, writer.send(frame, compact)).await??;
        }
    };
    tokio::select! {
        _ = kicked.changed() => {
            conn.close(0u8.into(), b"Removed by owner");
            Ok(())
        }
        result = exchange => result
    }
}

#[cfg(test)]
#[tokio::test]
async fn closing_drops_a_queued_admission_and_lost_endpoint_stops_listener() -> Result<()> {
    use crate::client::{Client, Target};
    let root = tempfile::tempdir()?;
    let owner = [0; 32];
    let mut sim = Simulation::new(
        42,
        rustcraft_voxel::Generator::CURRENT,
        rustcraft_survival::progress::Mode::Survival,
    )?;
    sim.join(owner, "Owner".into(), crate::MAX_PLAYERS)?;
    let mut server = Sharing::start(
        root.path(),
        "127.0.0.1:0".parse()?,
        crate::MAX_PLAYERS,
        owner,
        true,
    )?;
    let target = Target {
        address: server.invite.address,
        fingerprint: Some(server.invite.fingerprint),
        code: server.invite.code.clone(),
        ticket: vec![],
    };
    let profile = root.path().join("guest");
    let pending = tokio::spawn(async move { Client::connect(target, "Guest", &profile).await });
    timeout(TIMEOUT, async {
        while server.inbox.is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await?;
    server.close(&mut sim);
    server.close(&mut sim);
    drop(server);
    assert!(timeout(TIMEOUT, pending).await??.is_err());
    assert_eq!(sim.count(), 1);

    let mut next = Sharing::start(root.path(), "127.0.0.1:0".parse()?, 2, owner, true)?;
    next.endpoint.close(0u8.into(), b"Lost interface");
    timeout(TIMEOUT, async {
        while !next.stopped() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await?;
    next.close(&mut sim);
    assert_eq!(sim.count(), 1);
    Ok(())
}

#[tokio::test]
async fn interface_loss_stops_two_guests_and_allows_same_port_retry() -> Result<()> {
    // This covers two real clients, periodic interface detection and OS
    // socket release on a busy test runner. Keep transport deadlines intact.
    const PHASE_LIMIT: Duration = Duration::from_secs(20);
    use crate::Input;
    use crate::client::{Client, Target};
    use std::sync::atomic::AtomicBool;
    let root = tempfile::tempdir()?;
    let mut sim = Simulation::new(
        91,
        rustcraft_voxel::Generator::CURRENT,
        rustcraft_survival::progress::Mode::Survival,
    )?;
    let owner = [0; 32];
    sim.join(owner, "Owner".into(), 3)?;
    let up = Arc::new(AtomicBool::new(true));
    let probe = up.clone();
    let mut server = Sharing::listen(
        root.path(),
        "127.0.0.1:0".parse()?,
        3,
        owner,
        true,
        move |ip| ip.is_loopback() && probe.load(Ordering::Acquire),
    )?;
    let addr = server.invite.address;
    let target = Target::direct(addr, server.invite.code.clone());
    let a = root.path().join("a");
    let b = root.path().join("b");
    let joins = async {
        tokio::try_join!(
            Client::connect(target.clone(), "One", &a),
            Client::connect(target.clone(), "Two", &b)
        )
    };
    tokio::pin!(joins);
    let ((mut first, _), (mut second, _)) = timeout(PHASE_LIMIT, async {
        loop {
            tokio::select! {
                result = &mut joins => break result,
                _ = tokio::time::sleep(Duration::from_millis(10)) => {
                    server.prepare(&mut sim, &BTreeSet::new());
                    sim.step();
                    server.finish(&mut sim, &owner);
                }
            }
        }
    })
    .await
    .context("joining two LAN guests")??;
    assert_eq!(sim.count(), 3);
    // Only the address probe is substituted. The accept loop, transport,
    // admissions, and shutdown all use real sockets and guests.
    up.store(false, Ordering::Release);
    timeout(PHASE_LIMIT, async {
        while !server.stopped() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .context("detecting interface loss")?;
    server.close(&mut sim);
    drop(server);
    assert_eq!(sim.count(), 1);
    assert!(first.exchange(Input::default()).await.is_err());
    assert!(second.exchange(Input::default()).await.is_err());
    let mut retry = timeout(PHASE_LIMIT, async {
        loop {
            if let Ok(next) = Sharing::start(root.path(), addr, 3, owner, true) {
                break next;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .context("reopening the LAN port")?;
    assert_ne!(retry.invite.code, target.code);
    retry.close(&mut sim);
    Ok(())
}
