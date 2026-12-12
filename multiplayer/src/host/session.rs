//! Verify player identity before taking the simulation lock. Only the short
//! admission transaction and the per-tick state updates need exclusive access.
mod agent;

use super::{Config, GameHost};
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
use tokio::{
    sync::{Mutex, watch},
    time,
};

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

    fn authorize(&mut self, addr: IpAddr, hello: &Hello) -> Result<()> {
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
            anyhow::bail!("A valid join code is required");
        }
        Ok(())
    }
}

fn verify_identity(conn: &quinn::Connection, h: &Hello) -> Result<()> {
    ensure!(
        h.skin.is_empty() || h.skin.len() == wire::SKIN_BYTES,
        "Invalid skin size"
    );
    ensure!(
        matches!(h.protocol, PROTOCOL | wire::AGENT_PROTOCOL),
        "Incompatible game protocol"
    );
    ensure!(
        !h.name.trim().is_empty() && h.name.len() <= 48 && !h.name.chars().any(char::is_control),
        "Invalid player name"
    );
    let player = VerifyingKey::from_bytes(&h.key)?;
    player.verify_strict(
        &identity::binding(conn)?,
        &Signature::from_slice(&h.signature)?,
    )?;
    Ok(())
}

impl GameHost {
    fn admit(&mut self, conn: &quinn::Connection, h: Hello) -> Result<(Arrival, Baseline)> {
        self.admissions.authorize(conn.remote_address().ip(), &h)?;
        self.operators.admit(&h.key)?;
        let joined = self
            .realm
            .join(h.key, h.name.clone(), self.admissions.capacity)?;
        self.realm.set_skin(h.key, h.skin);
        self.operators.joined(h.key, h.name);
        self.connections.insert(h.key, conn.clone());
        Ok(joined)
    }

    // A kicked player may have already reconnected with the same public key.
    // Only the live connection can send input or drain that session's inbox.
    fn active(&self, id: &Id, conn: &quinn::Connection) -> bool {
        self.connections
            .get(id)
            .is_some_and(|active| active.stable_id() == conn.stable_id())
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
    state: Arc<Mutex<GameHost>>,
    occ: Arc<AtomicU32>,
    mut tick: watch::Receiver<u64>,
) -> Result<()> {
    let (mut tx, mut rx) = match time::timeout(Duration::from_secs(5), conn.accept_bi()).await? {
        // The local readiness check closes successfully after verifying TLS.
        Err(quinn::ConnectionError::ApplicationClosed(close)) if close.error_code == 0u8.into() => {
            return Ok(());
        }
        streams => streams?,
    };
    let h: Hello = time::timeout(
        Duration::from_secs(5),
        wire::receive(&mut rx, 2048 + wire::SKIN_BYTES),
    )
    .await??;
    let id = h.key;
    let text_only = h.protocol == wire::AGENT_PROTOCOL;
    let admit = match verify_identity(&conn, &h) {
        Err(error) => Err(error),
        Ok(()) => {
            let mut state = state.lock().await;
            let result = state.admit(&conn, h);
            occ.store(state.realm.count(), Ordering::Relaxed);
            result
        }
    };
    let (snapshot, mut baseline) = match admit {
        Ok(v) => v,
        Err(e) => {
            let rejection = Welcome::Rejected(e.to_string());
            time::timeout(WRITE_TIMEOUT, wire::send(&mut tx, &rejection)).await??;
            tx.finish()?;
            let _ = time::timeout(Duration::from_secs(2), tx.stopped()).await;
            return Ok(());
        }
    };
    let result = async {
        if text_only {
            time::timeout(WRITE_TIMEOUT, wire::send(&mut tx, &Welcome::Agent)).await??;
            return agent::serve(&conn, &state, id, &mut tick, &mut tx, &mut rx).await;
        }
        time::timeout(
            WRITE_TIMEOUT,
            wire::send(&mut tx, &Welcome::Ready(snapshot)),
        )
        .await??;
        loop {
            let packet: wire::Request =
                time::timeout(Duration::from_secs(10), wire::receive(&mut rx, 1024)).await??;
            {
                let mut state = state.lock().await;
                ensure!(state.active(&id, &conn), "Session ended");
                let now = *tick.borrow_and_update();
                if let Some(chat) = packet.chat {
                    state.chat(id, &chat, now);
                }
                state.realm.input(&id, packet.input)?;
            }
            tick.changed().await.context("World stopped")?;
            let frame = {
                let mut state = state.lock().await;
                ensure!(state.active(&id, &conn), "Session ended");
                let mut frame = state.realm.frame(&id, &mut baseline)?;
                frame.chat = state.operators.drained(&id);
                frame
            };
            time::timeout(WRITE_TIMEOUT, wire::send(&mut tx, &frame)).await??;
        }
    }
    .await;
    let mut state = state.lock().await;
    if state.active(&id, &conn) {
        state.connections.remove(&id);
        state.operators.left(&id);
        state.realm.leave(&id);
    }
    occ.store(state.realm.count(), Ordering::Relaxed);
    result
}
