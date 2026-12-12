use crate::{
    identity::{self, HostKey},
    lan,
    operators::{Action, Id, Operators},
    realm::Realm,
    wire::{self, Hello, PROTOCOL, Welcome},
};
use anyhow::{Context, Result, ensure};
use ed25519_dalek::{Signature, VerifyingKey};
use rustcraft_discovery::{Tickets, pb};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};
use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{Mutex, watch},
    task::{JoinHandle, JoinSet},
    time::{self, MissedTickBehavior},
};

#[derive(Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub advertised: Option<SocketAddr>,
    pub directory: Option<String>,
    pub name: String,
    pub seed: String,
    pub folder: PathBuf,
    pub import: Option<PathBuf>,

    pub capacity: u32,
    pub code: String,
    pub lan: bool,
}
struct GameHost {
    realm: Realm,
    tickets: Tickets,
    operators: Operators,
    connections: std::collections::BTreeMap<Id, quinn::Connection>,
    save_requested: bool,
    stop_requested: bool,
    failures: std::collections::HashMap<std::net::IpAddr, (std::time::Instant, u8)>,
}
impl GameHost {
    fn command(&mut self, id: Option<Id>, text: &str, tick: u64) -> Result<String> {
        let (action, response) = self.operators.run(id, text, tick)?;
        match action {
            Action::None => {}
            Action::Give(target, item, count) => return self.realm.give(target, item, count),
            Action::Teleport(from, to) => self.realm.teleport_to(from, to)?,
            Action::Time(t) => self.realm.set_time(t),
            Action::Kick(target) => {
                if let Some(conn) = self.connections.remove(&target) {
                    conn.close(1u8.into(), b"Disconnected by operator");
                    self.operators.left(&target);
                    self.realm.leave(&target);
                }
            }
            Action::Save => self.save_requested = true,
            Action::Stop => self.stop_requested = true,
        }
        Ok(response)
    }
}
#[derive(Clone)]
pub struct HostConsole(Arc<Mutex<GameHost>>);
impl HostConsole {
    pub async fn command(&self, command: &str) -> Result<String> {
        self.0.lock().await.command(None, command, 0)
    }
}
#[derive(Clone, Copy, Default)]
pub struct RuleOptions {
    pub difficulty: Option<rustcraft_survival::Difficulty>,
    pub spawn_animals: Option<bool>,
    pub spawn_monsters: Option<bool>,
    pub pvp: Option<bool>,
}
impl RuleOptions {
    pub(crate) fn apply(self, rules: &mut rustcraft_survival::rules::ServerRules) {
        if let Some(v) = self.difficulty {
            rules.difficulty = v;
        }
        if let Some(v) = self.spawn_animals {
            rules.spawn_animals = v;
        }
        if let Some(v) = self.spawn_monsters {
            rules.spawn_monsters = v;
        }
        if let Some(v) = self.pvp {
            rules.pvp = v;
        }
    }
}
pub struct RunningHost {
    state: Arc<Mutex<GameHost>>,
    pub address: SocketAddr,
    pub fingerprint: [u8; 32],
    stop: watch::Sender<bool>,
    task: Option<JoinHandle<Result<()>>>,
}
impl RunningHost {
    pub async fn start(cfg: Config) -> Result<Self> {
        Self::start_with_rules(cfg, rustcraft_survival::progress::Mode::Survival, true).await
    }
    pub async fn start_with_rules(
        cfg: Config,
        mode: rustcraft_survival::progress::Mode,
        structures: bool,
    ) -> Result<Self> {
        Self::start_configured(cfg, mode, structures, Default::default()).await
    }
    pub async fn start_configured(
        cfg: Config,
        mode: rustcraft_survival::progress::Mode,
        structures: bool,
        rules: RuleOptions,
    ) -> Result<Self> {
        ensure!(
            mode != rustcraft_survival::progress::Mode::Hardcore,
            "Hardcore worlds are single-player"
        );
        ensure!(
            (1..=32).contains(&cfg.capacity),
            "Capacity must be 1 through 32"
        );
        ensure!(
            !cfg.name.trim().is_empty()
                && cfg.name.len() <= 64
                && !cfg.name.chars().any(char::is_control),
            "Give the host a name of 1 to 64 bytes"
        );
        ensure!(
            cfg.code.is_empty()
                || ((8..=64).contains(&cfg.code.len())
                    && cfg.code.bytes().all(|b| b.is_ascii_graphic())),
            "Use 8 to 64 visible ASCII characters without spaces for a private code"
        );
        ensure!(
            cfg.directory.is_none() || cfg.advertised.is_some(),
            "An advertised game address is required for directory registration"
        );
        if let Some(addr) = cfg.advertised {
            ensure!(
                addr.port() != 0 && !addr.ip().is_unspecified() && !addr.ip().is_multicast(),
                "Enter a reachable IP and UDP port for directory registration"
            );
        }
        let mut realm = Realm::open_with_rules(
            &cfg.folder,
            &cfg.seed,
            cfg.import.as_deref(),
            mode,
            structures,
        )?;
        realm.configure(rules);
        let keys = Arc::new(HostKey::open(&cfg.folder)?);
        let fingerprint = Sha256::digest(&keys.cert).into();
        let mut server = quinn::ServerConfig::with_single_cert(
            vec![CertificateDer::from(keys.cert.clone())],
            PrivatePkcs8KeyDer::from(keys.key.clone()).into(),
        )?;
        let mut transport = quinn::TransportConfig::default();
        transport
            .max_concurrent_bidi_streams(1u8.into())
            .max_concurrent_uni_streams(0u8.into())
            .max_idle_timeout(Some(Duration::from_secs(12).try_into()?));
        server.transport_config(Arc::new(transport));
        let endpoint = quinn::Endpoint::server(server, cfg.bind)?;
        let address = endpoint.local_addr()?;
        let (stop, mut stopping) = watch::channel(false);
        let state = Arc::new(Mutex::new(GameHost {
            operators: Operators::open(&cfg.folder)?,
            connections: Default::default(),
            save_requested: false,
            stop_requested: false,
            realm,
            tickets: Tickets::default(),
            failures: Default::default(),
        }));
        let shared = state.clone();
        let task = tokio::spawn(async move {
            let state = shared;
            let occupancy = Arc::new(AtomicU32::new(0));
            let mut tasks = JoinSet::new();
            if cfg.lan && cfg.code.is_empty() {
                let occ = occupancy.clone();
                let config = cfg.clone();
                tasks.spawn(async move {
                    if let Err(e) = lan::advertise(config, address.port(), fingerprint, occ).await {
                        eprintln!("LAN announcement unavailable: {e}");
                    }
                });
            }
            if cfg.directory.is_some() {
                let cfg = cfg.clone();
                let keys = keys.clone();
                let occ = occupancy.clone();
                tasks.spawn(async move {
                    register(cfg, keys, occ).await;
                });
            }
            let cfg = Arc::new(cfg);
            let (tick, _) = watch::channel(0u64);
            let mut timer = time::interval(Duration::from_nanos(1_000_000_000 / 20));
            timer.set_missed_tick_behavior(MissedTickBehavior::Skip);
            let mut ticks = 0u64;
            let mut saving: Option<JoinHandle<Result<()>>> = None;
            loop {
                tokio::select! {
                    _=stopping.changed()=>break,
                    _=timer.tick()=>{
                        let mut state=state.lock().await;
                        if state.stop_requested { break; }
                        state.realm.step();ticks+=1;
                        if saving.as_ref().is_some_and(|job|job.is_finished()) && let Some(job)=saving.take(){
                            match job.await? {Ok(())=>state.realm.committed(), Err(e)=>eprintln!("Autosave failed: {e}")}
                        }
                        if (ticks.is_multiple_of(100) || state.save_requested) && saving.is_none() {
                            state.save_requested = false;
                            let checkpoint=state.realm.checkpoint();
                            saving=Some(tokio::task::spawn_blocking(move||checkpoint.write()));
                        }
                        tick.send_replace(ticks);
                    }
                    Some(incoming)=endpoint.accept()=>{
                        if tasks.len()>cfg.capacity as usize+20 {incoming.refuse();continue;}
                        let state=state.clone();let keys=keys.clone();let cfg=cfg.clone();let occ=occupancy.clone();let tick=tick.subscribe();
                        tasks.spawn(async move{
                            if let Ok(Ok(conn))=time::timeout(Duration::from_secs(6),incoming).await
                              && let Err(error)=serve(conn,state,keys,cfg,occ,tick).await {eprintln!("Connection ended: {error}");}
                        });
                    }
                    Some(_)=tasks.join_next(),if !tasks.is_empty()=>{}
                }
            }
            endpoint.close(0u8.into(), b"Server closed");
            tasks.shutdown().await;
            if let Some(job) = saving
                && job.await?.is_ok()
            {
                state.lock().await.realm.committed();
            }
            let checkpoint = state.lock().await.realm.checkpoint();
            tokio::task::spawn_blocking(move || checkpoint.write()).await??;
            Ok(())
        });
        Ok(Self {
            address,
            fingerprint,
            stop,
            state,
            task: Some(task),
        })
    }
    pub fn console_handle(&self) -> HostConsole {
        HostConsole(self.state.clone())
    }
    pub async fn player_names(&self) -> Vec<String> {
        self.state.lock().await.operators.player_names()
    }
    pub async fn console(&self, command: &str) -> Result<String> {
        self.console_handle().command(command).await
    }
    pub fn finished(&self) -> bool {
        self.task.as_ref().is_none_or(JoinHandle::is_finished)
    }
    pub async fn shutdown(mut self) -> Result<()> {
        self.stop.send_replace(true);
        if let Some(task) = self.task.take() {
            task.await??;
        }
        Ok(())
    }
}
impl Drop for RunningHost {
    fn drop(&mut self) {
        self.stop.send_replace(true);
    }
}

async fn register(cfg: Config, keys: Arc<HostKey>, occupancy: Arc<AtomicU32>) {
    let Some(url) = cfg.directory.as_ref() else {
        return;
    };
    let Some(addr) = cfg.advertised else {
        return;
    };
    loop {
        let operation = async {
            let mut directory = rustcraft_discovery::connect(url)
                .await
                .map_err(anyhow::Error::from_boxed)?;
            directory
                .register(pb::Registration {
                    secret: keys.secret.to_vec(),
                    name: cfg.name.clone(),
                    endpoint: addr.to_string(),
                    certificate: keys.cert.clone(),
                    players: occupancy.load(Ordering::Relaxed),
                    capacity: cfg.capacity,
                    protocol: PROTOCOL,
                    join_code: cfg.code.clone(),
                })
                .await?;
            anyhow::Ok(())
        };
        match time::timeout(Duration::from_secs(5), operation).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => eprintln!("Directory registration will retry: {e}"),
            Err(_) => eprintln!("Directory registration timed out; retrying"),
        }
        time::sleep(Duration::from_secs(10)).await;
    }
}

async fn serve(
    conn: quinn::Connection,
    state: Arc<Mutex<GameHost>>,
    keys: Arc<HostKey>,
    cfg: Arc<Config>,
    occ: Arc<AtomicU32>,
    mut tick: watch::Receiver<u64>,
) -> Result<()> {
    let (mut tx, mut rx) = time::timeout(Duration::from_secs(5), conn.accept_bi()).await??;
    let h: Hello = time::timeout(
        Duration::from_secs(5),
        wire::receive(&mut rx, 2048 + wire::SKIN_BYTES),
    )
    .await??;
    let mut state_lock = state.lock().await;
    let admit = (|| -> Result<_> {
        ensure!(
            h.skin.is_empty() || h.skin.len() == wire::SKIN_BYTES,
            "Invalid skin size"
        );
        ensure!(h.protocol == PROTOCOL, "Incompatible game protocol");
        ensure!(
            !h.name.trim().is_empty()
                && h.name.len() <= 48
                && !h.name.chars().any(char::is_control),
            "Invalid player name"
        );
        let player = VerifyingKey::from_bytes(&h.key)?;
        player.verify_strict(
            &identity::binding(&conn)?,
            &Signature::from_slice(&h.signature)?,
        )?;
        if !h.ticket.is_empty() {
            state_lock
                .tickets
                .consume(&keys.secret, &h.key, &h.ticket)
                .map_err(anyhow::Error::msg)?;
        } else {
            let addr = conn.remote_address().ip();
            let now = std::time::Instant::now();
            state_lock
                .failures
                .retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(60));
            ensure!(
                state_lock.failures.get(&addr).is_none_or(|(_, n)| *n < 6),
                "Too many unsuccessful joins. Try again in one minute."
            );
            if h.code != cfg.code {
                ensure!(
                    state_lock.failures.len() < 4096,
                    "Too many unsuccessful joins"
                );
                state_lock.failures.entry(addr).or_insert((now, 0)).1 += 1;
                anyhow::bail!("A valid join code is required");
            }
        }
        state_lock.operators.admit(&h.key)?;
        let joined = state_lock.realm.join(h.key, h.name.clone(), cfg.capacity)?;
        state_lock.realm.set_skin(h.key, h.skin);
        state_lock.operators.joined(h.key, h.name);
        state_lock.connections.insert(h.key, conn.clone());
        Ok(joined)
    })();
    occ.store(state_lock.realm.count(), Ordering::Relaxed);
    drop(state_lock);
    let (snapshot, mut baseline) = match admit {
        Ok(v) => v,
        Err(e) => {
            wire::send(&mut tx, &Welcome::Rejected(e.to_string())).await?;
            tx.finish()?;
            let _ = time::timeout(Duration::from_secs(2), tx.stopped()).await;
            return Ok(());
        }
    };
    let result = async {
        wire::send(&mut tx, &Welcome::Ready(snapshot)).await?;
        loop {
            let packet: wire::Request =
                time::timeout(Duration::from_secs(10), wire::receive(&mut rx, 1024)).await??;
            {
                let mut state = state.lock().await;
                ensure!(
                    state
                        .connections
                        .get(&h.key)
                        .is_some_and(|active| active.stable_id() == conn.stable_id()),
                    "Session ended"
                );
                let now = *tick.borrow_and_update();
                if let Some(chat) = packet.chat {
                    let response = state
                        .command(Some(h.key), &chat, now)
                        .unwrap_or_else(|e| e.to_string());
                    if !response.is_empty() {
                        state.operators.reply(&h.key, &response);
                    }
                }
                state.realm.input(&h.key, packet.input)?;
            }
            tick.changed().await.context("World stopped")?;
            let frame = {
                let mut state = state.lock().await;
                let mut frame = state.realm.frame(&h.key, &mut baseline)?;
                frame.chat = state.operators.drained(&h.key);
                frame
            };
            time::timeout(Duration::from_secs(6), wire::send(&mut tx, &frame)).await??;
        }
    }
    .await;
    let mut state = state.lock().await;
    if state
        .connections
        .get(&h.key)
        .is_some_and(|active| active.stable_id() == conn.stable_id())
    {
        state.connections.remove(&h.key);
        state.operators.left(&h.key);
        state.realm.leave(&h.key);
    }
    occ.store(state.realm.count(), Ordering::Relaxed);
    result
}
