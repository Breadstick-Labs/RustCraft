//! A text connection gets only its own filtered view and delivered chat.
use super::{GameHost, Id, WRITE_TIMEOUT};
use crate::{
    agent::{Action, Verb},
    wire,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::{
    sync::{Mutex, watch},
    time,
};

pub(super) async fn serve(
    conn: &quinn::Connection,
    session: &watch::Sender<()>,
    state: &Mutex<GameHost>,
    id: Id,
    tick: &mut watch::Receiver<u64>,
    tx: &mut quinn::SendStream,
    rx: &mut quinn::RecvStream,
) -> Result<()> {
    loop {
        let request: Option<Action> =
            time::timeout(Duration::from_secs(10), wire::receive(rx, 1024)).await??;
        let reply = match request {
            None => String::new(),
            Some(action) => {
                let result = tokio::select! {
                    _ = conn.closed() => return Ok(()),
                    result = play(session, state, id, tick, &action) => result,
                };
                result
                    .unwrap_or_else(|e| json!({"error":e.to_string()}))
                    .to_string()
            }
        };
        time::timeout(WRITE_TIMEOUT, wire::send(tx, &reply)).await??;
    }
}

async fn play(
    session: &watch::Sender<()>,
    state: &Mutex<GameHost>,
    id: Id,
    tick: &mut watch::Receiver<u64>,
    action: &Action,
) -> Result<Value> {
    action.validate()?;
    // Each sample is consumed once. Some held actions also need a release tick.
    for n in 0..=action.ticks() {
        {
            let mut host = state.lock().await;
            ensure!(host.active(&id, session), "Session ended");
            if !host.realm.agent_input(&id, action, n)? {
                break;
            }
            let now = *tick.borrow_and_update();
            if n == 0 && action.action == Verb::Chat {
                host.chat(id, &action.text, now);
            }
        }
        tick.changed().await.context("World stopped")?;
    }
    let mut host = state.lock().await;
    ensure!(host.active(&id, session), "Session ended");
    let mut view = host.realm.agent_view(&id, action)?;
    view["chat"] = json!(host.operators.drained(&id));
    Ok(view)
}
