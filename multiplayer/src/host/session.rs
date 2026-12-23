//! Verify player identity before taking the simulation lock. Only the short
//! admission transaction and the per-tick state updates need exclusive access.
mod agent;

use super::{BrowserConfig, Config, GameHost, HostState, link::Link};
use crate::wire::compact::FrameProtocol;
use crate::{
    identity,
    operators::Id,
    realm::Baseline,
    wire::{self, Arrival, Hello, PROTOCOL, Welcome},
};
use anyhow::{Context, Result, ensure};
use ed25519_dalek::{Signature, VerifyingKey};
use rustcraft_discovery::Tickets;
use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{sync::watch, time};

const WRITE_TIMEOUT: Duration = Duration::from_secs(6);
const FAILURE_WINDOW: Duration = Duration::from_secs(60);

pub(super) struct Admissions {
    capacity: u32,
    code: String,
    ticket_key: Option<[u8; 32]>,
    tickets: Tickets,
    failures: HashMap<IpAddr, (Instant, u8)>,
}

impl Admissions {
    pub(super) fn new(cfg: &Config, ticket_key: Option<[u8; 32]>) -> Self {
        Self {
            capacity: cfg.capacity,
            code: cfg.code.clone(),
            ticket_key,
            tickets: Tickets::default(),
            failures: HashMap::new(),
        }
    }

    pub(super) fn private(capacity: u32, code: String) -> Self {
        Self {
            capacity,
            code,
            ticket_key: None,
            tickets: Tickets::default(),
            failures: HashMap::new(),
        }
    }

    pub(super) fn authorize(&mut self, addr: IpAddr, hello: &Hello) -> Result<()> {
        if !hello.ticket.is_empty() {
            let secret = self.ticket_key.context("Directory admission is disabled")?;
            return self
                .tickets
                .consume(&secret, &hello.key, &hello.ticket)
                .map_err(anyhow::Error::msg);
        }
        let now = Instant::now();
        self.failures
            .retain(|_, (start, _)| now.duration_since(*start) < FAILURE_WINDOW);
        ensure!(
            self.failures.get(&addr).is_none_or(|(_, n)| *n < 6),
            "Too many unsuccessful joins. Try again in one minute."
        );
        if !identity::secret_matches(&hello.code, &self.code) {
            ensure!(self.failures.len() < 4096, "Too many unsuccessful joins");
            self.failures.entry(addr).or_insert((now, 0)).1 += 1;
            anyhow::bail!(
                "A valid join code is required. Ask the host for the current invite and paste it again."
            );
        }
        Ok(())
    }
}

pub(super) fn verify_identity(proof: &[u8], h: &Hello, native: bool) -> Result<()> {
    validate_profile(&h.skin, &h.name)?;
    ensure!(
        matches!(
            h.protocol,
            PROTOCOL | wire::COLLECTION_PROTOCOL | wire::SCENE_PROTOCOL | wire::VILLAGE_PROTOCOL
        ) || wire::supports_emeralds(h.protocol)
            || native && h.protocol == wire::AGENT_PROTOCOL,
        "Incompatible game protocol. Use RustCraft {} on both the client and server.",
        env!("CARGO_PKG_VERSION")
    );
    let player = VerifyingKey::from_bytes(&h.key)?;
    player.verify_strict(proof, &Signature::from_slice(&h.signature)?)?;
    Ok(())
}

impl GameHost {
    fn admit(
        &mut self,
        addr: IpAddr,
        session: &watch::Sender<()>,
        h: Hello,
    ) -> Result<(Arrival, Baseline)> {
        self.realm.check_terrain(h.protocol)?;
        let items = wire::item_set(h.protocol);
        // Reject unsupported terrain before consuming a one-time ticket.
        if items != rustcraft_survival::ItemSet::Current {
            self.realm.check_legacy(&h.key, items)?;
        }
        self.admissions.authorize(addr, &h)?;
        self.join_player(session, h.key, h.name, h.skin, items)
    }

    fn join_player(
        &mut self,
        session: &watch::Sender<()>,
        id: Id,
        name: String,
        skin: Vec<u8>,
        items: rustcraft_survival::ItemSet,
    ) -> Result<(Arrival, Baseline)> {
        self.operators.admit(&id)?;
        let joined = self
            .realm
            .join(id, name.clone(), self.admissions.capacity)?;
        self.realm.set_item_set(id, items);
        self.realm.set_skin(id, skin);
        self.operators.joined(id, name);
        self.connections.insert(id, session.clone());
        Ok(joined)
    }

    // Only the local handle lacks an async disconnect task. Never scan
    // remote connections on the tick path or evict a same-key reconnect.
    pub(super) fn reap_owner(&mut self, count: &AtomicU32) {
        let Some((id, session)) = &self.local_owner else {
            return;
        };
        if !self.active(id, session) {
            self.local_owner = None;
        } else if session.is_closed() {
            self.connections.remove(id);
            self.operators.left(id);
            self.realm.leave(id);
            self.local_owner = None;
            count.store(self.realm.count(), Ordering::Relaxed);
        }
    }

    // A kicked player may have already reconnected with the same public key.
    // Only the live connection can send input or drain that session's inbox.
    fn active(&self, id: &Id, session: &watch::Sender<()>) -> bool {
        self.connections
            .get(id)
            .is_some_and(|active| active.same_channel(session))
    }

    fn take_chat(&mut self, id: &Id) -> Vec<String> {
        if let Some(material) = self.realm.take_placement_warning(id) {
            self.operators.reply(id, &format!("{material} placement paused. Players using older versions must update RustCraft or leave this world first."));
        }
        self.operators.drained(id)
    }

    fn chat(&mut self, id: Id, message: &str, tick: u64) {
        let response = self
            .command(Some(id), message, tick)
            .unwrap_or_else(|e| e.to_string());
        if !response.is_empty() {
            self.operators.reply(&id, &response);
        }
    }
}

pub(super) async fn serve(
    conn: quinn::Connection,
    state: Arc<HostState>,
    occ: Arc<AtomicU32>,
    tick: watch::Receiver<u64>,
) -> Result<()> {
    let (tx, rx) = match time::timeout(Duration::from_secs(5), conn.accept_bi()).await? {
        // The local readiness check closes successfully after verifying TLS.
        Err(quinn::ConnectionError::ApplicationClosed(close)) if close.error_code == 0u8.into() => {
            return Ok(());
        }
        streams => streams?,
    };
    let proof = identity::binding(&conn)?;
    play(
        Link::Native(conn.clone(), tx, rx),
        conn.remote_address().ip(),
        &proof,
        state,
        occ,
        tick,
    )
    .await
}

pub(super) async fn web(
    stream: tokio::net::TcpStream,
    browser: BrowserConfig,
    state: Arc<HostState>,
    occ: Arc<AtomicU32>,
    tick: watch::Receiver<u64>,
) -> Result<()> {
    let addr = stream.peer_addr()?.ip();
    let mut link = time::timeout(Duration::from_secs(5), Link::browser(stream, browser)).await??;
    let nonce: [u8; 32] = rand::random();
    time::timeout(WRITE_TIMEOUT, link.send(&nonce)).await??;
    play(link, addr, &wire::web_proof(&nonce), state, occ, tick).await
}

async fn play(
    mut link: Link,
    addr: IpAddr,
    proof: &[u8],
    state: Arc<HostState>,
    occ: Arc<AtomicU32>,
    mut tick: watch::Receiver<u64>,
) -> Result<()> {
    let (h, protocol) = time::timeout(Duration::from_secs(5), link.hello()).await??;
    let (session, mut kicked) = watch::channel(());
    let id = h.key;
    let text_only = h.protocol == wire::AGENT_PROTOCOL;
    let admit = match verify_identity(proof, &h, matches!(link, Link::Native(..))) {
        Err(error) => Err(error),
        Ok(()) => {
            let mut state = state.write().await;
            let result = state.admit(addr, &session, h);
            occ.store(state.realm.count(), Ordering::Relaxed);
            result
        }
    };
    let (snapshot, mut baseline) = match admit {
        Ok(v) => v,
        Err(e) => {
            let rejection = Welcome::Rejected(e.to_string());
            time::timeout(WRITE_TIMEOUT, link.send(&rejection)).await??;
            if let Link::Native(_, mut tx, _) = link {
                tx.finish()?;
                let _ = time::timeout(Duration::from_secs(2), tx.stopped()).await;
            }
            return Ok(());
        }
    };
    let exchange = async {
        if text_only && let Link::Native(conn, tx, rx) = &mut link {
            time::timeout(WRITE_TIMEOUT, wire::send(tx, &Welcome::Agent)).await??;
            return agent::serve(conn, &session, &state, id, &mut tick, tx, rx).await;
        }
        time::timeout(WRITE_TIMEOUT, link.send(&Welcome::Ready(snapshot))).await??;
        let mut warned = false;
        loop {
            let packet: wire::Request =
                time::timeout(Duration::from_secs(10), link.read(1024)).await??;
            let frame = exchange(&state, id, &session, &mut tick, &mut baseline, packet).await?;
            send_frame(&mut link, frame, protocol, &mut warned).await?;
        }
    };
    let result = tokio::select! {
        _ = kicked.changed() => Ok(()),
        result = exchange => result,
    };
    let mut state = state.write().await;
    if state.active(&id, &session) {
        state.connections.remove(&id);
        state.operators.left(&id);
        state.realm.leave(&id);
    }
    occ.store(state.realm.count(), Ordering::Relaxed);
    result
}

pub(super) async fn send_frame(
    link: &mut Link,
    mut frame: wire::Frame,
    frames: FrameProtocol,
    warned: &mut bool,
) -> Result<()> {
    let protocol = frames.version;
    let items = wire::item_set(protocol);
    if !wire::supports_trials(protocol) && protocol != wire::AGENT_PROTOCOL {
        frame.hide_sentries();
    }
    if items != rustcraft_survival::ItemSet::Current {
        frame.legacy_view(items, warned);
    }
    if wire::supports_chests(protocol) {
        send_snapshot(link, frame.chest_frame(), frames, items).await
    } else {
        send_snapshot(link, frame, frames, items).await
    }
}

async fn send_snapshot<P: serde::Serialize + Sync>(
    link: &mut Link,
    frame: wire::ProtocolFrame<P>,
    frames: FrameProtocol,
    items: rustcraft_survival::ItemSet,
) -> Result<()> {
    let protocol = frames.version;
    if wire::supports_emeralds(protocol) {
        let snapshot = (&frame, &frame.collections, &frame.leads, &frame.village);
        let terrain = (snapshot, frame.explorer.journey.home_emeralds);
        if wire::supports_quarry(protocol) {
            let scene = ((terrain, &frame.horses), &frame.fish);
            let quarry = (scene, &frame.village.orders);
            if items.supports_stands() {
                let elixirs = (quarry, &frame.elixirs);
                let stand = (elixirs, &frame.brewing);
                if wire::supports_inscriptions(protocol) {
                    let signs = frame.furnishings.signs.inscriptions(&frame.explorer);
                    let boards = (stand, signs);
                    if items.supports_glow_squid() {
                        let glow = frame.furnishings.signs.glowing_faces();
                        let scene = (boards, glow);
                        if wire::supports_blocks(protocol) {
                            let snapshot = (
                                (scene, &frame.open_chests),
                                &frame.furnishings.banners,
                                &frame.explorer.books,
                                &frame.campfires,
                                &frame.furnishings.shelves,
                            );
                            if wire::supports_trials(protocol) {
                                time::timeout(
                                    WRITE_TIMEOUT,
                                    link.send_scene(
                                        frames.compact,
                                        &(snapshot, &frame.furnishings.pots),
                                    ),
                                )
                                .await??;
                            } else {
                                time::timeout(
                                    WRITE_TIMEOUT,
                                    link.send_scene(frames.compact, &snapshot),
                                )
                                .await??;
                            }
                        } else if wire::supports_chests(protocol) {
                            time::timeout(
                                WRITE_TIMEOUT,
                                link.send_scene(frames.compact, &(scene, &frame.open_chests)),
                            )
                            .await??;
                        } else {
                            time::timeout(WRITE_TIMEOUT, link.send(&scene)).await??;
                        }
                    } else {
                        time::timeout(WRITE_TIMEOUT, link.send(&boards)).await??;
                    }
                } else {
                    time::timeout(WRITE_TIMEOUT, link.send(&stand)).await??;
                }
            } else if wire::supports_elixirs(protocol) {
                time::timeout(WRITE_TIMEOUT, link.send(&(quarry, &frame.elixirs))).await??;
            } else {
                time::timeout(WRITE_TIMEOUT, link.send(&quarry)).await??;
            }
        } else if items.supports_fish() {
            let mounts = (terrain, &frame.horses);
            time::timeout(WRITE_TIMEOUT, link.send(&(mounts, &frame.fish))).await??;
        } else if wire::supports_horses(protocol) {
            time::timeout(WRITE_TIMEOUT, link.send(&(terrain, &frame.horses))).await??;
        } else {
            time::timeout(WRITE_TIMEOUT, link.send(&terrain)).await??;
        }
    } else if protocol == wire::VILLAGE_PROTOCOL {
        time::timeout(
            WRITE_TIMEOUT,
            link.send(&(&frame, &frame.collections, &frame.leads, &frame.village)),
        )
        .await??;
    } else if protocol == wire::SCENE_PROTOCOL {
        time::timeout(
            WRITE_TIMEOUT,
            link.send(&(&frame, &frame.collections, &frame.leads)),
        )
        .await??;
    } else if protocol == wire::COLLECTION_PROTOCOL {
        time::timeout(WRITE_TIMEOUT, link.send(&(&frame, &frame.collections))).await??;
    } else {
        time::timeout(WRITE_TIMEOUT, link.send(&frame)).await??;
    }
    Ok(())
}

// Local Host Game and remote sessions use the same input, tick, and
// cursor transaction. Encoding and authentication belong to the link.
async fn exchange(
    state: &HostState,
    id: Id,
    session: &watch::Sender<()>,
    tick: &mut watch::Receiver<u64>,
    baseline: &mut Baseline,
    packet: wire::Request,
) -> Result<wire::Frame> {
    if let Some(chat) = packet.chat {
        let mut state = state.write().await;
        ensure!(state.active(&id, session), "Session ended");
        let now = *tick.borrow_and_update();
        state.chat(id, &chat, now);
        state.realm.input(&id, packet.input)?;
    } else {
        // Input only touches this player's inbox. If the world is
        // readable now, do not make the input wait behind a burst of
        // views and miss a tick. A queued writer still has priority.
        let state = match state.game.try_read() {
            Ok(guard) => guard,
            Err(_) => state.read().await,
        };
        ensure!(state.active(&id, session), "Session ended");
        tick.borrow_and_update();
        state.realm.input(&id, packet.input)?;
    }
    tick.changed().await.context("World stopped")?;
    // Each peer owns its cursor. Building and filtering views can
    // proceed concurrently, with no guard held during network I/O.
    let (mut frame, has_chat) = {
        let state = state.read().await;
        ensure!(state.active(&id, session), "Session ended");
        (
            state.realm.frame(&id, baseline)?,
            state.operators.pending(&id) || state.realm.placement_warning(&id),
        )
    };
    if has_chat {
        let mut state = state.write().await;
        ensure!(state.active(&id, session), "Session ended");
        frame.chat = state.take_chat(&id);
    }

    Ok(frame)
}

/// A trusted in-process handle. Only the creator of a running host can
/// attach one. Dropping it releases the seat by the next tick.
pub struct LocalOwner<'a> {
    host: &'a super::RunningHost,
    id: Id,
    session: watch::Sender<()>,
    kicked: watch::Receiver<()>,
    tick: watch::Receiver<u64>,
    baseline: Baseline,
}

impl super::RunningHost {
    pub async fn local_owner(
        &self,
        profile: &ed25519_dalek::SigningKey,
        name: String,
        skin: Vec<u8>,
    ) -> Result<(LocalOwner<'_>, Arrival)> {
        validate_profile(&skin, &name)?;
        let id = profile.verifying_key().to_bytes();
        let (session, kicked) = watch::channel(());
        let mut state = self.state.write().await;
        ensure!(!state.stop_requested && !self.finished(), "World stopped");
        state.reap_owner(&self.occupancy);
        ensure!(state.local_owner.is_none(), "Local owner already connected");
        let (snapshot, baseline) = state.join_player(
            &session,
            id,
            name,
            skin,
            rustcraft_survival::ItemSet::Current,
        )?;
        state.local_owner = Some((id, session.clone()));
        self.occupancy.store(state.realm.count(), Ordering::Relaxed);
        Ok((
            LocalOwner {
                host: self,
                id,
                session,
                kicked,
                tick: self.ticks.clone(),
                baseline,
            },
            snapshot,
        ))
    }
}

impl LocalOwner<'_> {
    pub async fn exchange(
        &mut self,
        input: wire::Input,
        chat: Option<String>,
    ) -> Result<wire::Frame> {
        tokio::select! {
            _ = self.kicked.changed() => anyhow::bail!("Session ended"),
            frame = exchange(&self.host.state, self.id, &self.session, &mut self.tick, &mut self.baseline, wire::Request { input, chat }) => frame,
        }
    }
}

fn validate_profile(skin: &[u8], name: &str) -> Result<()> {
    ensure!(
        skin.is_empty() || skin.len() == wire::SKIN_BYTES,
        "Invalid skin size"
    );
    ensure!(
        !name.trim().is_empty() && name.len() <= 48 && !name.chars().any(char::is_control),
        "Invalid player name"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{operators::Operators, realm::Realm};
    use std::task::{Context, Poll, Waker};

    #[test]
    fn input_reaches_the_next_tick_while_another_view_is_being_built() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut host = GameHost {
            realm: Realm::open(dir.path(), "1", None)?,
            operators: Operators::open(dir.path(), Default::default())?,
            admissions: Admissions::private(4, String::new()),
            local_owner: None,
            connections: Default::default(),
            save_requested: false,
            stop_requested: false,
        };
        let id = [7; 32];
        let (session, _peer) = watch::channel(());
        let (_, mut baseline) = host.join_player(
            &session,
            id,
            "Player".into(),
            Vec::new(),
            rustcraft_survival::ItemSet::Current,
        )?;
        let (ticks, mut tick) = watch::channel(0);
        let state = HostState::new(host);
        let view = state.game.try_read()?;
        let slots = state.readers.try_acquire_many(HostState::WAITERS as u32)?;
        let input = wire::Input {
            yaw: 1.25,
            ..Default::default()
        };
        let cx = &mut Context::from_waker(Waker::noop());
        let mut reply = std::pin::pin!(exchange(
            &state,
            id,
            &session,
            &mut tick,
            &mut baseline,
            wire::Request { input, chat: None },
        ));
        assert!(reply.as_mut().poll(cx).is_pending());
        // A pending writer behind the active view would block this read.
        drop(state.game.try_read()?);
        // Every slot was reserved at submission. Releasing them now
        // cannot rescue an input that missed this poll.
        drop(slots);
        drop(view);
        {
            let mut game = state.game.try_write()?;
            game.realm.step();
            ticks.send_replace(1);
        }
        let Poll::Ready(result) = reply.as_mut().poll(cx) else {
            panic!("input missed the tick");
        };
        assert_eq!(result?.player.yaw, input.yaw);
        Ok(())
    }
}
