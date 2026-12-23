//! A native listener for a running slot. Async tasks own only their links.
//! Each connection can have one outstanding operation in the fixed-size
//! mailbox. Closing discards the entire mailbox, including pending hellos.
use super::{
    endpoint,
    link::Link,
    session::{Admissions, send_frame, verify_identity},
};
use crate::{
    identity,
    operators::{Id, Operators},
    realm::{Baseline, Simulation},
    wire::{self, Arrival, Frame, Hello, Welcome},
};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::{IpAddr, SocketAddr},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    task::{JoinHandle, JoinSet},
    time::timeout,
};
const TIMEOUT: Duration = Duration::from_secs(6);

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
    reply: Option<oneshot::Sender<Result<Frame>>>,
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
        packet: wire::Request,
        reply: oneshot::Sender<Result<Frame>>,
    },
}

pub struct Sharing {
    invite: Invitation,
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
    pub(crate) fn start(folder: &Path, bind: SocketAddr, capacity: u32, owner: Id) -> Result<Self> {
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
        let code = identity::random_join_code();
        let admissions = Admissions::private(capacity, code.clone());
        let generation = Arc::new(AtomicU64::new(1));
        let current = generation.clone();
        let listener = endpoint.clone();
        // One outstanding request per connection, plus handshakes.
        let max_tasks = capacity as usize + 20;
        let (tx, inbox) = mpsc::channel(max_tasks);
        let task = tokio::spawn(async move {
            let mut tasks = JoinSet::new();
            let mut monitor = tokio::time::interval(Duration::from_secs(2));
            loop {
                tokio::select! {
                    _ = monitor.tick() => {
                        // Losing a selected interface must never silently move
                        // a world to the wildcard address.
                        if std::net::UdpSocket::bind((address.ip(), 0)).is_err() {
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
            .unwrap_or_else(|e| e.to_string());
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
                        sim.check_terrain(hello.protocol)?;
                        self.admissions.authorize(addr, &hello)?;
                        let key = hello.key;
                        ensure!(!banned.contains(&key), "You are banned from this world");
                        let items = wire::item_set(hello.protocol);
                        if items != rustcraft_survival::ItemSet::Current {
                            sim.check_legacy(&key, items)?;
                        }
                        let (arrival, baseline) =
                            sim.admit_guest(key, hello.name.clone(), self.invite.capacity)?;
                        sim.set_item_set(key, items);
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
                    packet,
                    reply,
                } => {
                    if let Some(seat) = self.seats.get_mut(&id)
                        && seat.token.same_channel(&token)
                        && !token.is_closed()
                        && seat.reply.is_none()
                        && !reply.is_closed()
                    {
                        if let Err(err) = sim.input(&id, packet.input) {
                            let _ = reply.send(Err(err));
                        } else {
                            seat.reply = Some(reply);
                            if let Some(line) = packet.chat {
                                self.message(id, &line, sim.tick_number());
                            }
                        }
                    }
                }
            }
        }
    }
    pub(crate) fn finish(&mut self, sim: &mut Simulation, owner: &Id) {
        for (id, seat) in &mut self.seats {
            if let Some(reply) = seat.reply.take() {
                let frame = sim.frame(id, &mut seat.baseline).map(|mut f| {
                    f.chat = self.chat.drained(id);
                    if let Some(material) = sim.take_placement_warning(id) {
                        f.chat.push(format!(
                            "{material} placement paused while an older client is connected."
                        ));
                    }
                    f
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
    let (hello, protocol) = timeout(TIMEOUT, link.hello()).await??;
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
        let mut warned = false;
        loop {
            let packet: wire::Request = timeout(Duration::from_secs(10), link.read(1024)).await??;
            let (reply, rx) = oneshot::channel();
            queue
                .try_send(Message::Play {
                    id,
                    token: token.clone(),
                    packet,
                    reply,
                })
                .ok()
                .context("World busy")?;
            let frame = timeout(TIMEOUT, rx).await???;
            send_frame(&mut link, frame, protocol, &mut warned).await?;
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

    let mut next = Sharing::start(root.path(), "127.0.0.1:0".parse()?, 2, owner)?;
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
