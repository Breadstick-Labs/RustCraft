mod link;
mod session;

pub use crate::operators::StartupPermissions;
pub use link::BrowserConfig;

use crate::{
    identity::HostKey,
    lan,
    operators::{Action, Id, Operators},
    realm::Realm,
    wire::PROTOCOL,
};
use anyhow::{Result, ensure};
use rustcraft_discovery::pb;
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
    admissions: session::Admissions,
    operators: Operators,
    connections: std::collections::BTreeMap<Id, watch::Sender<()>>,
    save_requested: bool,
    stop_requested: bool,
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
    pub advance_time: Option<bool>,
    pub sleep_percentage: Option<u8>,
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
        if let Some(v) = self.advance_time {
            rules.advance_time = v;
        }
        if let Some(v) = self.sleep_percentage {
            rules.sleep_percentage = v;
        }
        if let Some(v) = self.pvp {
            rules.pvp = v;
        }
    }
}
/// Effective values after loading a checkpoint and applying startup overrides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldSettings {
    pub seed: u64,
    pub generator: rustcraft_voxel::Generator,
    pub mode: rustcraft_survival::progress::Mode,
    pub rules: rustcraft_survival::rules::ServerRules,
    pub resumed: bool,
}

pub struct RunningHost {
    state: Arc<Mutex<GameHost>>,
    pub address: SocketAddr,
    pub web_address: Option<SocketAddr>,
    pub fingerprint: [u8; 32],
    pub settings: WorldSettings,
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
        )
        .await
    }

    pub async fn start_with_permissions(
        cfg: Config,
        mode: rustcraft_survival::progress::Mode,
        structures: bool,
        rules: RuleOptions,
        web: Option<BrowserConfig>,
        permissions: StartupPermissions,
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
        let settings = realm.settings();
        let keys = HostKey::open(&cfg.folder)?;
        let ticket_key = cfg
            .directory
            .as_deref()
            .map(|url| rustcraft_discovery::registration_secret(&keys.secret, url, &cfg.code));
        let fingerprint = Sha256::digest(&keys.cert).into();
        let mut server = quinn::ServerConfig::with_single_cert(
            vec![CertificateDer::from(keys.cert.clone())],
            PrivatePkcs8KeyDer::from(keys.key).into(),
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
        let endpoint = quinn::Endpoint::server(server, cfg.bind)?;
        let address = endpoint.local_addr()?;
        let (stop, mut stopping) = watch::channel(false);
        let state = Arc::new(Mutex::new(GameHost {
            operators: Operators::open(&cfg.folder, permissions)?,
            connections: Default::default(),
            save_requested: false,
            stop_requested: false,
            realm,
            admissions: session::Admissions::new(&cfg, ticket_key),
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
            if let Some(secret) = ticket_key {
                let cfg = cfg.clone();
                let occ = occupancy.clone();
                tasks.spawn(async move {
                    register(cfg, keys.cert, secret, occ).await;
                });
            }
            let max_tasks = cfg.capacity as usize + 20;
            let (tick, _) = watch::channel(0u64);
            let mut timer = time::interval(crate::TICK_DURATION);
            timer.set_missed_tick_behavior(MissedTickBehavior::Skip);
            let mut ticks = 0u64;
            let mut saving: Option<JoinHandle<Result<()>>> = None;
            loop {
                tokio::select! {
                    _ = stopping.changed() => break,
                    _ = timer.tick() => {
                        #[cfg(test)]
                        let started = std::time::Instant::now();
                        let mut state = state.lock().await;
                        if state.stop_requested {
                            break;
                        }
                        state.realm.step();
                        ticks += 1;
                        if saving.as_ref().is_some_and(JoinHandle::is_finished)
                            && let Some(job) = saving.take()
                        {
                            match job.await? {
                                Ok(()) => state.realm.committed(),
                                Err(e) => eprintln!("Autosave failed: {e}"),
                            }
                        }
                        if (ticks.is_multiple_of(100) || state.save_requested) && saving.is_none() {
                            state.save_requested = false;
                            let checkpoint = state.realm.checkpoint();
                            saving = Some(tokio::task::spawn_blocking(move || checkpoint.write()));
                        }
                        #[cfg(test)]
                        state.realm.record_tick(started);
                        tick.send_replace(ticks);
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
                    Some(incoming) = endpoint.accept() => {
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
            settings,
            web_address,
            fingerprint,
            stop,
            state,
            task: Some(task),
        })
    }
    pub fn console_handle(&self) -> HostConsole {
        HostConsole(self.state.clone())
    }
    #[cfg(test)]
    pub(crate) async fn with_realm<T>(&self, f: impl FnOnce(&mut Realm) -> T) -> T {
        f(&mut self.state.lock().await.realm)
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

async fn register(cfg: Config, cert: Vec<u8>, secret: [u8; 32], occupancy: Arc<AtomicU32>) {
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
                    secret: secret.to_vec(),
                    name: cfg.name.clone(),
                    endpoint: addr.to_string(),
                    certificate: cert.clone(),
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
