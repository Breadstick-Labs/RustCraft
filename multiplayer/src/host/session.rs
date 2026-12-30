//! Verify player identity before taking the simulation lock. Only the short
//! admission transaction and the per-tick state updates need exclusive access.
mod agent;
#[cfg(feature = "interaction-trace")]
mod meter;
#[cfg(test)]
mod recovery;

use super::{
    BrowserConfig, GameHost, HostState,
    link::{InputClosed, Link, Packet},
};
use crate::{
    identity,
    operators::Id,
    realm::Baseline,
    wire::{self, Arrival, Hello, PROTOCOL, Welcome},
};
use anyhow::{Context, Result, ensure};
use ed25519_dalek::{Signature, VerifyingKey};

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    sync::{mpsc, watch},
    time,
};

const WRITE_TIMEOUT: Duration = Duration::from_secs(6);
const FAILURE_WINDOW: Duration = Duration::from_secs(60);

pub(super) struct Admissions {
    pub(super) capacity: u32,
    code: String,
    failures: HashMap<IpAddr, (Instant, u8)>,
}

impl Admissions {
    pub(super) fn private(capacity: u32, code: String) -> Self {
        Self {
            capacity,
            code,
            failures: HashMap::new(),
        }
    }

    pub(super) fn authorize(&mut self, addr: IpAddr, hello: &Hello) -> Result<()> {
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
    ensure!(
        h.protocol == PROTOCOL || native && h.protocol == wire::AGENT_PROTOCOL,
        "RustCraft version mismatch. Use the same RustCraft {} build on the client and server.",
        env!("CARGO_PKG_VERSION")
    );
    ensure!(
        h.registry == rustcraft_survival::wire_fingerprint(),
        "RustCraft registry mismatch. Use matching client and server game definitions."
    );
    validate_profile(&h.skin, &h.name)?;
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
        self.admissions.authorize(addr, &h)?;
        self.join_player(session, h.key, h.name, h.skin)
    }

    fn join_player(
        &mut self,
        session: &watch::Sender<()>,
        id: Id,
        name: String,
        skin: Vec<u8>,
    ) -> Result<(Arrival, Baseline)> {
        self.operators.admit(&id)?;
        let joined = self
            .realm
            .join(id, name.clone(), self.admissions.capacity)?;
        self.realm.set_skin(id, skin);
        self.operators.joined(id, name);
        self.operators
            .observe_achievements(&id, joined.0.completed, false);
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

    fn chat(&mut self, id: Id, message: &str, tick: u64) {
        let response = self
            .command(Some(id), message, tick)
            .unwrap_or_else(|e| format!("Error · {e}"));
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
    let (h, compact) = time::timeout(Duration::from_secs(5), link.hello()).await??;
    let (session, mut kicked) = watch::channel(());
    let id = h.key;
    let text_only = h.protocol == wire::AGENT_PROTOCOL;
    let admit = match verify_identity(proof, &h, matches!(link, Link::Native(..))) {
        Err(error) => Err(error),
        Ok(()) => {
            let mut state = state.write().await;
            let result = state.admit(addr, &session, h);
            if text_only && result.is_ok() {
                state.operators.restrict_agent(&id);
            }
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
        #[cfg(feature = "interaction-trace")]
        let mut seq = 0u64;
        let (mut writer, packets) = link.split();
        let mut inputs = Inputs::new(packets);
        #[cfg(feature = "interaction-trace")]
        let session_id = rand::random::<u32>();
        let result = async {
            loop {
                inputs.begin().await?;
                let frame =
                    exchange(&state, id, &session, &mut tick, &mut baseline, &mut inputs).await?;
                #[cfg(feature = "interaction-trace")]
                let (tick_id, view) = (frame.tick, super::stamp());
                time::timeout(WRITE_TIMEOUT, writer.send(frame, compact)).await??;
                #[cfg(feature = "interaction-trace")]
                inputs
                    .meter
                    .report(session_id, &mut seq, inputs.count, tick_id, view);
            }
        }
        .await;
        time::timeout(WRITE_TIMEOUT, writer.finish(result)).await?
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

/// An ordered prefix terminating at most one discrete action. Only the
/// simulation advances movement and mining, once per tick even during bursts.
#[derive(Default)]
pub(super) struct Inputs {
    incoming: Option<mpsc::Receiver<Packet>>,
    next: Option<Packet>,
    walk: [i8; 2],
    onset: Option<(u8, Option<u64>)>,
    pub count: u8,
    #[cfg(feature = "interaction-trace")]
    start: u64,
    #[cfg(feature = "interaction-trace")]
    read: u64,
    #[cfg(feature = "interaction-trace")]
    meter: meter::Meter,
}

impl Inputs {
    pub fn new(incoming: mpsc::Receiver<Packet>) -> Self {
        Self {
            incoming: Some(incoming),
            ..Self::default()
        }
    }

    fn local(request: wire::Request) -> Self {
        Self {
            next: Some(Packet::new(request)),
            ..Self::default()
        }
    }

    pub async fn begin(&mut self) -> Result<()> {
        self.count = 0;
        self.onset = None;
        if self.next.is_none() {
            time::timeout(Duration::from_secs(10), self.read_next()).await??;
        }
        Ok(())
    }

    async fn read_next(&mut self) -> Result<()> {
        #[cfg(feature = "interaction-trace")]
        {
            self.start = super::stamp();
        }
        let incoming = self.incoming.as_mut().expect("remote input");
        self.next = Some(incoming.recv().await.context(InputClosed)?);
        #[cfg(feature = "interaction-trace")]
        {
            self.read = super::stamp();
        }
        Ok(())
    }

    fn chat(&self) -> Option<&str> {
        self.next.as_ref()?.request.chat.as_deref()
    }

    // Two short opposing taps can both reach the same tick. Give a
    // fresh start its first step and keep the reversal in the existing
    // one-packet slot. A backlog must still drain in this tick, and an
    // action or a slot change must never wait behind a movement sample.
    fn defer_turn(&self) -> bool {
        let Some((slot, epoch)) = self.onset else {
            return false;
        };
        let Some(next) = self.next.as_ref() else {
            return false;
        };
        let input = next.request.input;
        input.movement == self.walk.map(|v| -v)
            && input.epoch == epoch
            && input.slot == slot
            && !input.jump
            && input.edit.is_none()
            && input.command.is_none()
            && next.request.chat.is_none()
            && self.incoming.as_ref().is_some_and(mpsc::Receiver::is_empty)
    }

    fn admit<S>(&mut self, simulation: &crate::Simulation<S>, id: &Id) -> Result<bool> {
        let packet = self.next.take().expect("pending request");
        let input = packet.request.input;
        let (_, edge) = simulation.submit(id, input)?;
        self.onset = (self.walk == [0, 0]
            && input.movement != [0, 0]
            && !edge
            && input.edit.is_none()
            && !input.jump)
            .then_some((input.slot, input.epoch));
        self.walk = input.movement;
        #[cfg(feature = "interaction-trace")]
        self.meter
            .admitted(self.count, packet.arrival, self.start, self.read);
        self.count += 1;
        Ok(edge
            || packet.request.chat.is_some()
            || self.count == wire::MAX_ACKNOWLEDGED
            || self.incoming.is_none())
    }

    /// A shared slot is already at its tick boundary. Drain only complete
    /// packets on hand, never wait for network I/O on the rendering thread.
    pub fn drain(&mut self, simulation: &crate::Simulation, id: &Id) -> Result<Option<String>> {
        loop {
            let chat = self
                .next
                .as_mut()
                .expect("pending request")
                .request
                .chat
                .take();
            if self.admit(simulation, id)? || chat.is_some() {
                return Ok(chat);
            }
            self.next = self
                .incoming
                .as_mut()
                .expect("LAN connection")
                .try_recv()
                .ok();
            if self.next.is_none() || self.defer_turn() {
                return Ok(None);
            }
        }
    }
}

// Local Host Game and remote sessions use the same input, tick, and
// cursor transaction. Encoding and authentication belong to the link.
async fn exchange(
    state: &HostState,
    id: Id,
    session: &watch::Sender<()>,
    tick: &mut watch::Receiver<u64>,
    baseline: &mut Baseline,
    inputs: &mut Inputs,
) -> Result<wire::Frame> {
    loop {
        if inputs.defer_turn() {
            tick.changed().await.context("World stopped")?;
            break;
        }
        let stop = if let Some(chat) = inputs.chat() {
            let mut state = state.write().await;
            ensure!(state.active(&id, session), "Session ended");
            if inputs.count != 0 && tick.has_changed()? {
                break;
            }
            let now = *tick.borrow_and_update();
            state.chat(id, chat, now);
            inputs.admit(&state.realm, &id)?
        } else {
            // Preserve the fast read path when other players build views.
            let state = match state.game.try_read() {
                Ok(guard) => guard,
                Err(_) => state.read().await,
            };
            ensure!(state.active(&id, session), "Session ended");
            // The world lock also protects the tick broadcast. If the tick
            // won the race, keep the decoded packet for the following batch.
            if inputs.count != 0 && tick.has_changed()? {
                break;
            }
            tick.borrow_and_update();
            inputs.admit(&state.realm, &id)?
        };
        if stop {
            tick.changed().await.context("World stopped")?;
            break;
        }
        tokio::select! {
            biased;
            result = tick.changed() => { result.context("World stopped")?; break; }
            result = inputs.read_next() => result?,
        }
    }
    #[cfg(feature = "interaction-trace")]
    {
        inputs.meter.changed = super::stamp();
    }
    // Each peer owns its cursor. Building and filtering views can
    // proceed concurrently, with no guard held during network I/O.
    let (mut frame, has_chat) = {
        let state = state.read().await;
        #[cfg(feature = "interaction-trace")]
        {
            inputs.meter.locked = super::stamp();
            inputs.meter.clock = *tick.borrow();
        }
        ensure!(state.active(&id, session), "Session ended");
        (
            state.realm.frame(&id, baseline)?,
            state.operators.pending(&id),
        )
    };
    if has_chat {
        let mut state = state.write().await;
        ensure!(state.active(&id, session), "Session ended");
        frame.chat = state.operators.drained(&id);
    }

    frame.acknowledged = inputs.count;
    Ok(frame)
}

/// A trusted in-process handle. Only the creator of a running host can
/// attach one. Dropping it releases the seat by the next tick.
pub struct LocalOwner<'a> {
    host: &'a HostState,
    seat: LocalSeat,
    baseline: Baseline,
}

struct LocalSeat {
    id: Id,
    session: watch::Sender<()>,
    kicked: watch::Receiver<()>,
    tick: watch::Receiver<u64>,
}

impl super::RunningHost {
    pub async fn local_owner(
        &self,
        profile: &ed25519_dalek::SigningKey,
        name: String,
        skin: Vec<u8>,
    ) -> Result<(LocalOwner<'_>, Arrival)> {
        let (seat, snapshot, baseline) = self.world.attach(profile, name, skin).await?;
        Ok((
            LocalOwner {
                host: &self.world.state,
                seat,
                baseline,
            },
            snapshot,
        ))
    }
}

impl super::WorldTask {
    async fn attach(
        &self,
        profile: &ed25519_dalek::SigningKey,
        name: String,
        skin: Vec<u8>,
    ) -> Result<(LocalSeat, Arrival, Baseline)> {
        validate_profile(&skin, &name)?;
        let id = profile.verifying_key().to_bytes();
        let (session, kicked) = watch::channel(());
        let mut state = self.state.write().await;
        ensure!(!state.stop_requested && !self.finished(), "World stopped");
        state.reap_owner(&self.occupancy);
        ensure!(state.local_owner.is_none(), "Local owner already connected");
        let (snapshot, baseline) = state.join_player(&session, id, name, skin)?;
        state.local_owner = Some((id, session.clone()));
        self.occupancy.store(state.realm.count(), Ordering::Relaxed);
        Ok((
            LocalSeat {
                id,
                session,
                kicked,
                tick: self.ticks.clone(),
            },
            snapshot,
            baseline,
        ))
    }
}

impl LocalOwner<'_> {
    pub async fn exchange(
        &mut self,
        input: wire::Input,
        chat: Option<String>,
    ) -> Result<wire::Frame> {
        let seat = &mut self.seat;
        let mut inputs = Inputs::local(wire::Request { input, chat });
        tokio::select! {
            _ = seat.kicked.changed() => anyhow::bail!("Session ended"),
            frame = exchange(self.host, seat.id, &seat.session, &mut seat.tick, &mut self.baseline, &mut inputs) => frame,
        }
    }
}

/// Solo stdio player. Uses the server-folder format and the same filtered
/// actions and observations as a remote agent, without a socket or certificate.
pub struct LocalAgent {
    world: super::WorldTask,
    seat: LocalSeat,
}

impl LocalAgent {
    pub async fn open(root: &std::path::Path, name: String) -> Result<Self> {
        let key = identity::player_key(&root.join("network"))?;
        let folder = root.join("world");
        let seed = rand::random::<u64>().to_string();
        let realm =
            crate::realm::Realm::open_with_rules(&folder, &seed, None, Default::default(), true)?;
        let world = super::WorldTask::start(
            GameHost::new(
                realm,
                crate::operators::Operators::open(&folder, Default::default())?,
                Admissions::private(1, String::new()),
            ),
            Arc::new(AtomicU32::new(0)),
            Default::default(),
            None,
            None,
        );
        match world.attach(&key, name, Vec::new()).await {
            Ok((seat, _, _)) => Ok(Self { world, seat }),
            Err(error) => {
                world.shutdown().await?;
                Err(error)
            }
        }
    }

    pub async fn play(&mut self, action: &crate::agent::Action) -> Result<serde_json::Value> {
        let seat = &mut self.seat;
        agent::play(
            &seat.session,
            &self.world.state,
            seat.id,
            &mut seat.tick,
            action,
        )
        .await
    }

    pub async fn shutdown(self) -> Result<()> {
        drop(self.seat);
        self.world.shutdown().await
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
    fn changing_achievement_chat_between_ticks_respects_the_rule_when_earned() -> Result<()> {
        use rustcraft_survival::{Stack, progress::Goal};
        let dir = tempfile::tempdir()?;
        let mut host = GameHost::new(
            Realm::open(dir.path(), "1", None)?,
            Operators::open(dir.path(), Default::default())?,
            Admissions::private(2, String::new()),
        );
        let id = [5; 32];
        let (session, _peer) = watch::channel(());
        host.join_player(&session, id, "Scout".into(), Vec::new())?;
        host.operators.drained(&id);
        let rule = "gamerule show_advancement_messages";
        // Two changes and both receipts happen before the next step.
        host.realm.give(id, Stack::one(265))?;
        host.command(None, &format!("{rule} false"), 0)?;
        host.realm.give(id, Stack::one(264))?;
        host.command(None, &format!("{rule} true"), 0)?;
        host.step();
        assert_eq!(
            host.operators.drained(&id),
            [format!(
                "Achievement unlocked · Scout · {}",
                Goal::Iron.title()
            )]
        );
        host.step();
        assert!(host.operators.drained(&id).is_empty());
        Ok(())
    }

    #[test]
    fn input_reaches_the_next_tick_while_another_view_is_being_built() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut host = GameHost::new(
            Realm::open(dir.path(), "1", None)?,
            Operators::open(dir.path(), Default::default())?,
            Admissions::private(4, String::new()),
        );
        let id = [7; 32];
        let (session, _peer) = watch::channel(());
        let (_, mut baseline) = host.join_player(&session, id, "Player".into(), Vec::new())?;
        let (ticks, mut tick) = watch::channel(0);
        let state = HostState::new(host);
        let view = state.game.try_read()?;
        let slots = state.readers.try_acquire_many(HostState::WAITERS as u32)?;
        let input = wire::Input {
            yaw: 1.25,
            ..Default::default()
        };
        let cx = &mut Context::from_waker(Waker::noop());
        let mut inputs = Inputs::local(wire::Request { input, chat: None });
        let mut reply = std::pin::pin!(exchange(
            &state,
            id,
            &session,
            &mut tick,
            &mut baseline,
            &mut inputs,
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
