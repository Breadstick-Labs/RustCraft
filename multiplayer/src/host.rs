#[cfg(feature = "interaction-trace")]
fn stamp() -> u64 {
    static ZERO: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    ZERO.get_or_init(std::time::Instant::now)
        .elapsed()
        .as_micros() as u64
}
mod link;
mod session;
pub use session::{LocalAgent, LocalOwner};
pub mod sharing;

pub use crate::operators::StartupPermissions;
pub use link::BrowserConfig;

use crate::{
    identity::HostKey,
    lan,
    operators::{Action, Id, Operators},
    realm::Realm,
};
use anyhow::{Context, Result, ensure};

use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};
use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, atomic::AtomicU32},
    time::Duration,
};
use tokio::{
    sync::{RwLock, watch},
    task::{JoinHandle, JoinSet},
    time::{self, MissedTickBehavior},
};

#[derive(Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub name: String,
    pub seed: String,
    pub folder: PathBuf,
    pub import: Option<PathBuf>,
    pub capacity: u32,
    pub code: String,
    pub lan: bool,
}

/// Provision saved invitations only after validating and locking the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invitation {
    Configured,
    WorldFile,
}

// Tokio grants queued readers the lock before their tasks run again.
// A full tick's worth of requests can otherwise delay the next writer
// until every one of those tasks has been scheduled.
struct HostState {
    game: RwLock<GameHost>,
    readers: tokio::sync::Semaphore,
}

impl HostState {
    // Keep the wake-up burst small enough for the tick timer to run
    // under load. This limits queued lock acquisitions, not active views.
    const WAITERS: usize = 3;

    fn new(game: GameHost) -> Self {
        Self {
            game: RwLock::new(game),
            readers: tokio::sync::Semaphore::new(Self::WAITERS),
        }
    }

    async fn read(&self) -> tokio::sync::RwLockReadGuard<'_, GameHost> {
        // Keep expensive views in arrival order, even when a fresh
        // request could grab the world lock ahead of queued readers.
        // Release the permit as soon as the world guard is held.
        let _slot = self.readers.acquire().await.expect("host queue stays open");
        self.game.read().await
    }

    async fn write(&self) -> tokio::sync::RwLockWriteGuard<'_, GameHost> {
        self.game.write().await
    }
}

struct GameHost {
    realm: Realm,
    admissions: session::Admissions,
    operators: Operators,
    local_owner: Option<(Id, watch::Sender<()>)>,
    connections: std::collections::BTreeMap<Id, watch::Sender<()>>,
    save_requested: bool,
    stop_requested: bool,
}
impl GameHost {
    fn new(realm: Realm, operators: Operators, admissions: session::Admissions) -> Self {
        Self {
            realm,
            operators,
            admissions,
            local_owner: None,
            connections: Default::default(),
            save_requested: false,
            stop_requested: false,
        }
    }

    fn step(&mut self) {
        // Check even previously queued clicks against the current role.
        self.realm
            .refresh_logic_access(|id| self.operators.is_operator(id));
        self.realm.step();
        self.realm.announce_achievements(&mut self.operators);
    }
    fn command(&mut self, id: Option<Id>, text: &str, tick: u64) -> Result<String> {
        let (action, response) = self.operators.run(id, text, tick)?;
        match action {
            Action::None => {}
            Action::Logic(player, edit) => return self.realm.edit_logic(player, edit),
            Action::Advancement(targets, change) => {
                let response = self.realm.edit_achievements(&targets, change)?;
                self.realm.announce_achievements(&mut self.operators);
                return Ok(response);
            }
            Action::Give(target, item) => {
                let response = self.realm.give(target, item)?;
                self.realm.announce_achievements(&mut self.operators);
                return Ok(response);
            }
            Action::Teleport(from, to) => self.realm.teleport_to(from, to)?,
            Action::Time(t) => self.realm.set_time(t),
            Action::AdvancementMessages(value) => {
                if value.is_some() {
                    // A command between ticks can earn an award, for example
                    // by closing a menu during teleport. Use the old rule for it.
                    self.realm.announce_achievements(&mut self.operators);
                    self.realm.configure(RuleOptions {
                        show_advancement_messages: value,
                        ..Default::default()
                    });
                }
                return Ok(crate::commands::advancement_messages(
                    self.realm.settings().rules.show_advancement_messages,
                ));
            }
            Action::Kick(target) => {
                if let Some(conn) = self.connections.remove(&target) {
                    conn.send_replace(());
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
pub struct HostConsole(Arc<HostState>);
impl HostConsole {
    pub async fn command(&self, command: &str) -> Result<String> {
        self.0.write().await.command(None, command, 0)
    }
}
pub use crate::RuleOptions;
/// Effective values after loading a checkpoint and applying startup overrides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldSettings {
    pub seed: u64,
    pub generator: rustcraft_voxel::Generator,
    pub mode: rustcraft_survival::progress::Mode,
    pub rules: rustcraft_survival::rules::ServerRules,
    pub resumed: bool,
}

/// The same real-time clock and checkpoint writer run with or without listeners.
struct WorldTask {
    ticks: watch::Receiver<u64>,
    occupancy: Arc<AtomicU32>,
    state: Arc<HostState>,
    stop: watch::Sender<bool>,
    task: Option<JoinHandle<Result<()>>>,
}

pub struct RunningHost {
    world: WorldTask,
    pub address: SocketAddr,
    pub web_address: Option<SocketAddr>,
    pub fingerprint: [u8; 32],
    pub settings: WorldSettings,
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
        Self::start_with_web(cfg, mode, structures, rules, None).await
    }

    pub async fn start_with_web(
        cfg: Config,
        mode: rustcraft_survival::progress::Mode,
        structures: bool,
        rules: RuleOptions,
        web: Option<SocketAddr>,
    ) -> Result<Self> {
        Self::start_with_permissions(
            cfg,
            mode,
            structures,
            rules,
            web.map(BrowserConfig::new),
            Default::default(),
            Invitation::Configured,
        )
        .await
    }

    pub async fn start_with_permissions(
        mut cfg: Config,
        mode: rustcraft_survival::progress::Mode,
        structures: bool,
        rules: RuleOptions,
        web: Option<BrowserConfig>,
        permissions: StartupPermissions,
        invitation: Invitation,
    ) -> Result<Self> {
        let listener = match web {
            Some(web) => Some((tokio::net::TcpListener::bind(web.address).await?, web)),
            None => None,
        };
        let web_address = listener
            .as_ref()
            .map(|(tcp, _)| tcp.local_addr())
            .transpose()?;
        ensure!(
            mode != rustcraft_survival::progress::Mode::Hardcore,
            "Hardcore worlds are single-player"
        );
        ensure!(
            (1..=crate::MAX_PLAYERS).contains(&cfg.capacity),
            "Capacity must be 1 through {}",
            crate::MAX_PLAYERS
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
        let mut realm = Realm::open_with_rules(
            &cfg.folder,
            &cfg.seed,
            cfg.import.as_deref(),
            mode,
            structures,
        )?;
        realm.configure(rules);
        let settings = realm.settings();
        let keys = if settings.resumed {
            HostKey::load(&cfg.folder)
                .context("Missing or damaged host identity. Restore the original host.key.")?
        } else {
            HostKey::open(&cfg.folder)?
        };
        let operators = Operators::open(&cfg.folder, permissions)?;
        if invitation == Invitation::WorldFile {
            cfg.code = crate::identity::private_join_code(&cfg.folder)?;
        }
        let fingerprint = Sha256::digest(&keys.cert).into();
        let endpoint = endpoint(cfg.bind, keys.cert, keys.key, cfg.capacity)?;
        let address = endpoint.local_addr()?;
        let game = GameHost::new(
            realm,
            operators,
            session::Admissions::private(cfg.capacity, cfg.code.clone()),
        );
        let occupancy = Arc::new(AtomicU32::new(0));
        let mut tasks = JoinSet::new();
        if cfg.lan && cfg.code.is_empty() {
            let occ = occupancy.clone();
            let config = cfg.clone();
            tasks.spawn(async move {
                if let Err(e) = lan::advertise(
                    config.name,
                    config.capacity,
                    None,
                    address.port(),
                    fingerprint,
                    occ,
                )
                .await
                {
                    eprintln!("LAN announcement unavailable: {e}");
                }
            });
        }
        let world = WorldTask::start(game, occupancy, tasks, Some(endpoint), listener);
        Ok(Self {
            world,
            address,
            settings,
            web_address,
            fingerprint,
        })
    }
    pub fn console_handle(&self) -> HostConsole {
        HostConsole(self.world.state.clone())
    }
    #[cfg(test)]
    pub(crate) async fn with_realm<T>(&self, f: impl FnOnce(&mut Realm) -> T) -> T {
        f(&mut self.world.state.write().await.realm)
    }
    pub async fn player_names(&self) -> Vec<String> {
        self.world.state.read().await.operators.player_names()
    }
    pub async fn console(&self, command: &str) -> Result<String> {
        self.console_handle().command(command).await
    }
    pub fn finished(&self) -> bool {
        self.world.finished()
    }
    pub async fn shutdown(self) -> Result<()> {
        self.world.shutdown().await
    }
}

impl WorldTask {
    fn start(
        game: GameHost,
        occupancy: Arc<AtomicU32>,
        mut tasks: JoinSet<()>,
        endpoint: Option<quinn::Endpoint>,
        listener: Option<(tokio::net::TcpListener, BrowserConfig)>,
    ) -> Self {
        let max_tasks = game.admissions.capacity as usize + 20;
        let (stop, mut stopping) = watch::channel(false);
        let state = Arc::new(HostState::new(game));
        let shared = state.clone();
        let (tick, ticks) = watch::channel(0u64);
        let counter = occupancy.clone();
        let task = tokio::spawn(async move {
            let state = shared;
            let occupancy = counter;
            let mut timer = time::interval(crate::TICK_DURATION);
            timer.set_missed_tick_behavior(MissedTickBehavior::Skip);
            let mut ticks = 0u64;
            let mut saving: Option<JoinHandle<Result<()>>> = None;
            loop {
                tokio::select! {
                    _ = stopping.changed() => break,
                    _scheduled = timer.tick() => {
                        #[cfg(test)]
                        let started = std::time::Instant::now();
                        #[cfg(feature = "interaction-trace")]
                        let wake = stamp();
                        let mut state = state.write().await;
                        #[cfg(test)]
                        let locked = std::time::Instant::now();
                        #[cfg(feature = "interaction-trace")]
                        let step_start = stamp();
                        if state.stop_requested {
                            break;
                        }
                        state.reap_owner(&occupancy);
                        state.step();
                        #[cfg(test)]
                        let advanced = std::time::Instant::now();
                        #[cfg(feature = "interaction-trace")]
                        let step_end = stamp();
                        ticks += 1;
                        if saving.as_ref().is_some_and(JoinHandle::is_finished)
                            && let Some(job) = saving.take()
                            && let Err(e) = job.await?
                        {
                            eprintln!("Autosave failed: {e}");
                        }
                        #[cfg(test)]
                        let mut capture = None;
                        if (ticks.is_multiple_of(100) || state.save_requested) && saving.is_none() {
                            state.save_requested = false;
                            #[cfg(test)]
                            let copying = std::time::Instant::now();
                            let checkpoint = state.realm.checkpoint();
                            #[cfg(test)]
                            {
                                capture = Some(copying.elapsed());
                            }
                            saving = Some(tokio::task::spawn_blocking(move || checkpoint.write()));
                        }
                        #[cfg(test)]
                        state.realm.record_tick([started, locked, advanced], _scheduled.into_std(), capture);
                        tick.send_replace(ticks);
                        #[cfg(feature = "interaction-trace")]
                        if !state.connections.is_empty() {
                            let notify = stamp();
                            drop(state);
                            eprintln!("RCT,tick,{ticks},{wake},{step_start},{step_end},{notify}");
                        }
                    }
                    Ok((stream, browser)) = async {
                        match &listener {
                            Some((tcp, web)) => tcp.accept().await.map(|(stream, _)| (stream, web.clone())),
                            None => std::future::pending().await,
                        }
                    }, if tasks.len() < max_tasks => {
                        let state = state.clone();
                        let occupancy = occupancy.clone();
                        let tick = tick.subscribe();
                        tasks.spawn(async move {
                            if let Err(error) = session::web(stream, browser, state, occupancy, tick).await {
                                eprintln!("Browser connection ended: {error}");
                            }
                        });
                    }
                    Some(incoming) = async {
                        match &endpoint {
                            Some(socket) => socket.accept().await,
                            None => std::future::pending().await,
                        }
                    } => {
                        if tasks.len() >= max_tasks {
                            incoming.refuse();
                            continue;
                        }
                        let state = state.clone();
                        let occupancy = occupancy.clone();
                        let tick = tick.subscribe();
                        tasks.spawn(async move {
                            if let Ok(Ok(conn)) = time::timeout(Duration::from_secs(6), incoming).await
                                && let Err(error) = session::serve(conn, state, occupancy, tick).await
                            {
                                eprintln!("Connection ended: {error}");
                            }
                        });
                    }
                    Some(_) = tasks.join_next(), if !tasks.is_empty() => {}
                }
            }
            if let Some(endpoint) = &endpoint {
                endpoint.close(0u8.into(), b"Server closed");
            }
            tasks.shutdown().await;
            if let Some(job) = saving
                && let Err(e) = job.await?
            {
                eprintln!("Autosave failed: {e}");
            }
            let checkpoint = {
                let mut state = state.write().await;
                state.reap_owner(&occupancy);
                state.realm.checkpoint()
            };
            tokio::task::spawn_blocking(move || checkpoint.write()).await??;
            Ok(())
        });
        Self {
            ticks,
            occupancy,
            stop,
            state,
            task: Some(task),
        }
    }
    fn finished(&self) -> bool {
        self.task.as_ref().is_none_or(JoinHandle::is_finished)
    }
    async fn shutdown(mut self) -> Result<()> {
        self.stop.send_replace(true);
        if let Some(task) = self.task.take() {
            task.await??;
        }
        Ok(())
    }
}
impl Drop for WorldTask {
    fn drop(&mut self) {
        self.stop.send_replace(true);
    }
}

fn endpoint(
    bind: SocketAddr,
    cert: Vec<u8>,
    key: Vec<u8>,
    capacity: u32,
) -> Result<quinn::Endpoint> {
    let mut server = quinn::ServerConfig::with_single_cert(
        vec![CertificateDer::from(cert)],
        PrivatePkcs8KeyDer::from(key).into(),
    )?;
    let mut transport = quinn::TransportConfig::default();
    transport
        .max_concurrent_bidi_streams(1u8.into())
        .max_concurrent_uni_streams(0u8.into())
        // A skin-bearing hello fits in 18 KiB. Later input frames fit in 1 KiB.
        .stream_receive_window((32 * 1024u32).into())
        .receive_window((32 * 1024u32).into())
        .datagram_receive_buffer_size(None)
        .max_idle_timeout(Some(Duration::from_secs(12).try_into()?));
    server.transport_config(Arc::new(transport));
    let socket = std::net::UdpSocket::bind(bind)?;
    tune_listener(&socket, capacity);
    let runtime =
        quinn::default_runtime().ok_or_else(|| std::io::Error::other("no async runtime found"))?;
    Ok(quinn::Endpoint::new(
        Default::default(),
        Some(server),
        socket,
        runtime,
    )?)
}

// All connections share this queue. Allow for a tick's burst of inputs,
// acknowledgements and kernel packet overhead. This is one socket limit,
// independent of each stream's flow control or the visible peer count.
fn receive_budget(capacity: u32) -> usize {
    capacity.min(crate::MAX_PLAYERS) as usize * 8192
}

fn tune_listener(socket: &std::net::UdpSocket, capacity: u32) {
    let handle = socket2::SockRef::from(socket);
    let Ok(current) = handle.recv_buffer_size() else {
        return;
    };
    let mut requested = receive_budget(capacity);
    // Some systems clamp large requests, others reject them. Keep the
    // original socket usable even when tuning is unavailable.
    while requested > current {
        if handle.set_recv_buffer_size(requested).is_ok() {
            if let Ok(actual) = handle.recv_buffer_size() {
                eprintln!("QUIC receive buffer: {actual} bytes (requested {requested})");
            }
            break;
        }
        requested /= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_can_pass_a_burst_without_interrupting_active_snapshots() -> Result<()> {
        use std::task::{Context, Waker};

        let dir = tempfile::tempdir()?;
        let state = HostState::new(GameHost::new(
            Realm::open(dir.path(), "1", None)?,
            Operators::open(dir.path(), Default::default())?,
            session::Admissions::private(256, String::new()),
        ));
        // Poll in a fixed order instead of relying on scheduler timing.
        let cx = &mut Context::from_waker(Waker::noop());
        // With a free world lock, an arrival still waits behind readers
        // already admitted. Building a view must not retain its slot.
        {
            let slots = state.readers.try_acquire_many(HostState::WAITERS as u32)?;
            let mut next = std::pin::pin!(state.read());
            assert!(next.as_mut().poll(cx).is_pending());
            drop(slots);
            let std::task::Poll::Ready(view) = next.as_mut().poll(cx) else {
                panic!("reader failed to use a free slot");
            };
            assert_eq!(state.readers.available_permits(), HostState::WAITERS);
            drop(view);
        }
        let previous = state.game.try_write().unwrap();
        let mut readers: Vec<_> = (0..HostState::WAITERS)
            .map(|_| Box::pin(state.read()))
            .collect();
        for reader in &mut readers {
            assert!(reader.as_mut().poll(cx).is_pending());
        }
        let mut overflow = std::pin::pin!(state.read());
        assert!(overflow.as_mut().poll(cx).is_pending());
        let mut tick = std::pin::pin!(state.write());
        assert!(tick.as_mut().poll(cx).is_pending());
        drop(previous);
        let guards: Vec<_> = readers
            .iter_mut()
            .map(|reader| {
                let std::task::Poll::Ready(guard) = reader.as_mut().poll(cx) else {
                    panic!("admitted reader was overtaken");
                };
                guard
            })
            .collect();
        assert!(overflow.as_mut().poll(cx).is_pending());
        assert!(tick.as_mut().poll(cx).is_pending());
        drop(guards);
        let std::task::Poll::Ready(writer) = tick.as_mut().poll(cx) else {
            panic!("overflow reader delayed the tick");
        };
        assert!(overflow.as_mut().poll(cx).is_pending());
        drop(writer);
        assert!(overflow.as_mut().poll(cx).is_ready());
        assert_eq!(state.readers.available_permits(), HostState::WAITERS);
        Ok(())
    }

    #[test]
    fn receive_budget_scales_with_admission_not_visibility() {
        assert_eq!(receive_budget(256), 2 * 1024 * 1024);
        assert_eq!(receive_budget(1024), 8 * 1024 * 1024);
        assert_eq!(receive_budget(u32::MAX), receive_budget(crate::MAX_PLAYERS));
    }

    #[test]
    fn tuning_keeps_the_selected_address_and_a_larger_default() -> Result<()> {
        let socket = std::net::UdpSocket::bind("127.0.0.1:0")?;
        let address = socket.local_addr()?;
        let handle = socket2::SockRef::from(&socket);
        let initial = handle.recv_buffer_size()?;
        tune_listener(&socket, 1);
        if initial >= receive_budget(1) {
            assert_eq!(handle.recv_buffer_size()?, initial);
        }
        // Check against what this OS actually grants, including clamping.
        let reference = std::net::UdpSocket::bind("127.0.0.1:0")?;
        let other = socket2::SockRef::from(&reference);
        let budget = receive_budget(crate::MAX_PLAYERS);
        tune_listener(&socket, crate::MAX_PLAYERS);
        assert_eq!(socket.local_addr()?, address);
        let bytes = handle.recv_buffer_size()?;
        if budget > initial && other.set_recv_buffer_size(budget).is_ok() {
            assert_eq!(bytes, other.recv_buffer_size()?);
        }
        tune_listener(&socket, 1);
        assert_eq!(handle.recv_buffer_size()?, bytes);
        Ok(())
    }
}
