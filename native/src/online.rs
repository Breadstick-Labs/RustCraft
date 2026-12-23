//! Native menus and the asynchronous link to either a listen host or a dedicated server.

use crate::connection::{Controls, Pace, Update};
use anyhow::{Context, Result};
use eframe::egui;

use rustcraft_net::{
    Input, PROTOCOL,
    client::{Client, Target, directory_join},
    host::{Config, RunningHost},
    lan,
};
use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};
use tokio::{
    runtime::Runtime,
    sync::{Notify, mpsc as async_mpsc, watch},
    task::JoinHandle,
};

enum Route {
    Address(Target),
    Direct {
        address: SocketAddr,
        code: String,
        fingerprint: String,
    },
    Directory {
        url: String,
        id: String,
        code: String,
    },
    Host {
        config: Box<Config>,
        mode: rustcraft_survival::progress::Mode,
        structures: bool,
        browser: bool,
        integrated: bool,
    },
}
struct Connection {
    events: async_mpsc::Receiver<Update>,
    chat: async_mpsc::Sender<String>,
    input: Arc<Mutex<Controls>>,
    changed: Arc<Notify>,
    stop: watch::Sender<bool>,
    worker: JoinHandle<()>,
}
impl Connection {
    fn start(rt: &Runtime, route: Route, identity: PathBuf, name: String, skin: Vec<u8>) -> Self {
        let (events, rx) = async_mpsc::channel(8);
        let input = Arc::new(Mutex::new(Controls::default()));
        let changed = Arc::new(Notify::new());
        let interrupt = changed.clone();
        let shared = input.clone();
        let (chat, mut outgoing) = async_mpsc::channel::<String>(8);
        let (stop, mut stopping) = watch::channel(false);
        let worker = rt.spawn(async move {
            let mut host = None;
            let operation = async {
                let welcome = async |snapshot: rustcraft_net::Arrival| {
                    shared.lock().expect("input mutex").push(Input {
                        yaw: snapshot.player.yaw,
                        pitch: snapshot.player.pitch,
                        slot: snapshot.player.slot as u8,
                        ..Default::default()
                    });
                    events.send(Update::Welcome(snapshot)).await?;
                    anyhow::Ok(())
                };
                let mut manual_pin = String::new();
                let target = match route {
                    Route::Address(t) => t,
                    Route::Direct {
                        address,
                        code,
                        fingerprint,
                    } => {
                        manual_pin = fingerprint;
                        Target::direct(address, code)
                    }
                    Route::Directory { url, id, code } => {
                        directory_join(&url, id, code, &identity).await?
                    }
                    Route::Host {
                        config,
                        mode,
                        structures,
                        browser,
                        integrated,
                    } => {
                        let code = config.code.clone();
                        let web = browser.then_some(SocketAddr::from(([127, 0, 0, 1], 45211)));
                        let server = RunningHost::start_with_web(
                            *config,
                            mode,
                            structures,
                            Default::default(),
                            web,
                        )
                        .await?;
                        let profile = rustcraft_net::identity::player_key(&identity)?;
                        let id = profile.verifying_key().to_bytes();
                        let identity_key: String = id.iter().map(|v| format!("{v:02x}")).collect();
                        server.console(&format!("op {identity_key}")).await?;
                        let mut address = server.address;
                        if address.ip().is_unspecified() {
                            address.set_ip(if address.is_ipv6() {
                                std::net::Ipv6Addr::LOCALHOST.into()
                            } else {
                                std::net::Ipv4Addr::LOCALHOST.into()
                            });
                        }
                        let target = Target {
                            address,
                            code,
                            ticket: vec![],
                            fingerprint: Some(server.fingerprint),
                        };
                        events
                            .send(Update::Info(format!("Hosting on UDP {}", address.port())))
                            .await?;
                        host = Some(server);
                        if integrated {
                            let (mut owner, snapshot) = host
                                .as_ref()
                                .unwrap()
                                .local_owner(&profile, name, skin)
                                .await?;
                            welcome(snapshot).await?;
                            loop {
                                let now = Instant::now();
                                let sample = shared
                                    .lock()
                                    .expect("input mutex")
                                    .sample(now, now)
                                    .expect("current tick");
                                let input = sample.input;
                                events.send(Update::Sent(now, sample)).await?;
                                let frame = owner.exchange(input, outgoing.try_recv().ok()).await?;
                                events.send(Update::Frame(Box::new(frame), 0)).await?;
                            }
                        }
                        target
                    }
                };
                let (mut client, snapshot) =
                    Client::connect_checked(target, &name, &identity, skin, &manual_pin).await?;
                welcome(snapshot).await?;
                let mut pace = Pace::new(Instant::now());
                let (mut requests, mut frames) = client.split();
                loop {
                    // Never cancel a partial frame read when the send timer wins.
                    let frame = frames.receive();
                    tokio::pin!(frame);
                    let frame = loop {
                        let Some(deadline) = pace.deadline() else {
                            break frame.await?;
                        };
                        tokio::select! {
                            result = &mut frame => break result?,
                            _ = tokio::time::sleep_until(deadline.into()) => {},
                            _ = interrupt.notified() => {},
                        }
                        let now = Instant::now();
                        let sample = shared.lock().expect("input mutex").sample(now, deadline);
                        if let Some(sample) = sample {
                            requests
                                .send(sample.input, outgoing.try_recv().ok())
                                .await?;
                            events.send(pace.sent(now, sample)).await?;
                        }
                    };
                    let pending = pace.acknowledge(Instant::now(), Some(requests.rtt()))?;
                    events.send(Update::Frame(Box::new(frame), pending)).await?;
                }
                #[allow(unreachable_code)]
                anyhow::Ok(())
            };
            let mut result = tokio::select! {r=operation=>r,_=stopping.changed()=>Ok(())};
            if let Some(server) = host
                && let Err(e) = server.shutdown().await
            {
                result = Err(e);
            }
            let _ = events.try_send(Update::Closed(match result {
                Ok(()) => "Left the game".into(),
                Err(e) => format!("{e:#}"),
            }));
        });
        Self {
            events: rx,
            chat,
            input,
            changed,
            stop,
            worker,
        }
    }
}
#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Mode {
    Host,
    Join,
}
struct Entry {
    label: String,
    route: Route,
}

pub struct Online {
    pub skin: Vec<u8>,
    rt: Runtime,
    identity: PathBuf,
    folder: String,
    import: String,
    mode: Mode,
    pub open: bool,
    name: String,
    world_name: String,
    game_mode: rustcraft_survival::progress::Mode,
    structures: bool,
    seed: String,
    addr: String,
    fingerprint: String,
    bind: String,
    browser: bool,
    advertise: String,
    directory: String,
    listed: bool,
    code: String,
    reveal_code: bool,
    open_access: bool,
    capacity: u32,
    connection: Option<Connection>,
    pub playing: bool,

    entries: Vec<Entry>,
    discovery: Option<mpsc::Receiver<Result<Vec<Entry>, String>>>,
    notice: String,
}
impl Online {
    pub(crate) fn runtime(&self) -> &Runtime {
        &self.rt
    }
    pub fn new(folder: &Path) -> Self {
        let base = folder;
        Self {
            rt: tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("network runtime"),
            skin: vec![],
            identity: base.join("network"),
            folder: base.join("voxel-hosted").to_string_lossy().into_owned(),
            import: String::new(),
            mode: Mode::Join,
            open: false,
            name: "Explorer".into(),
            world_name: "My world".into(),
            game_mode: Default::default(),
            structures: true,
            seed: "Expedition".into(),
            addr: "127.0.0.1:45210".into(),
            fingerprint: String::new(),
            bind: "0.0.0.0:45210".into(),
            browser: false,
            advertise: String::new(),
            directory: "http://127.0.0.1:50051".into(),
            listed: false,
            code: String::new(),
            reveal_code: false,
            open_access: false,
            capacity: 8,
            connection: None,
            playing: false,

            entries: vec![],
            discovery: None,
            notice: String::new(),
        }
    }
    pub fn show(&mut self, mode: Mode) {
        // Never reuse a remote host's secret when opening a new game.
        self.code = if mode == Mode::Host {
            rustcraft_net::identity::random_join_code()
        } else {
            String::new()
        };
        self.open_access = false;
        self.reveal_code = false;
        self.fingerprint.clear();
        self.open = true;
        self.mode = mode;
        self.notice.clear();
        self.entries.clear();
    }
    pub fn direct(&mut self, addr: SocketAddr) {
        self.show(Mode::Join);
        self.start(Route::Address(Target::direct(addr, String::new())));
    }
    fn start(&mut self, route: Route) {
        self.notice = "Connecting…".into();
        self.connection = Some(Connection::start(
            &self.rt,
            route,
            self.identity.clone(),
            self.name.clone(),
            self.skin.clone(),
        ));
    }
    fn host(&self) -> Result<Config> {
        anyhow::ensure!(
            self.open_access || !self.code.is_empty(),
            "Enter a private join code or allow players to join without one."
        );
        Ok(Config {
            bind: self
                .bind
                .parse()
                .context("Enter a bind address and UDP port")?,
            advertised: if self.listed {
                Some(
                    self.advertise
                        .parse()
                        .context("Enter the reachable IP and UDP port")?,
                )
            } else {
                None
            },
            directory: self.listed.then(|| self.directory.clone()),
            name: self.world_name.clone(),
            seed: self.seed.clone(),
            folder: PathBuf::from(&self.folder),
            import: (!self.import.trim().is_empty()).then(|| PathBuf::from(self.import.trim())),
            capacity: self.capacity,
            code: if self.open_access {
                String::new()
            } else {
                self.code.clone()
            },
            lan: true,
        })
    }
    fn browse(&mut self, local: bool) {
        self.entries.clear();
        self.notice = "Looking for games…".into();
        let url = self.directory.clone();
        let (tx, rx) = mpsc::channel();
        self.discovery = Some(rx);
        self.rt.spawn(async move {
            let fetch = async {
                if local {
                    return Ok(lan::browse()
                        .await?
                        .into_iter()
                        .map(|g| Entry {
                            label: format!("{}   {}/{}", g.name, g.players, g.capacity),
                            route: Route::Address(Target {
                                address: g.address,
                                fingerprint: Some(g.fingerprint),
                                ticket: vec![],
                                code: String::new(),
                            }),
                        })
                        .collect());
                }
                let mut client = rustcraft_discovery::connect(&url)
                    .await
                    .map_err(anyhow::Error::from_boxed)?;
                let listings = client
                    .list(rustcraft_discovery::pb::ListRequest { protocol: PROTOCOL })
                    .await?
                    .into_inner()
                    .hosts;
                anyhow::Ok(
                    listings
                        .into_iter()
                        .map(|g| Entry {
                            label: format!("{}   {}/{}", g.name, g.players, g.capacity),
                            route: Route::Directory {
                                url: url.clone(),
                                id: g.id,
                                code: String::new(),
                            },
                        })
                        .collect(),
                )
            };
            let _ = tx.send(fetch.await.map_err(|e| format!("{e:#}")));
        });
    }
    pub fn leave(&mut self) {
        if let Some(c) = self.connection.take() {
            c.stop.send_replace(true);
            drop(c.events);
            let _ = self.rt.block_on(c.worker);
        }
        self.playing = false;
    }
    pub fn poll(&mut self) -> Vec<Update> {
        if let Some(rx) = &self.discovery
            && let Ok(result) = rx.try_recv()
        {
            self.discovery = None;
            match result {
                Ok(entries) => {
                    self.notice = if entries.is_empty() {
                        "No matching games found.".into()
                    } else {
                        String::new()
                    };
                    self.entries = entries;
                }
                Err(error) => self.notice = error,
            }
        }
        let mut updates = Vec::new();
        let Some(c) = self.connection.as_mut() else {
            return updates;
        };
        loop {
            match c.events.try_recv() {
                Ok(Update::Info(s)) => self.notice = s,
                Ok(Update::Closed(s)) => {
                    updates.push(Update::Closed(s.clone()));
                    self.leave();
                    self.notice = s;
                    break;
                }
                Ok(update) => {
                    if matches!(update, Update::Welcome(_)) {
                        self.playing = true;
                    }
                    updates.push(update);
                }
                Err(async_mpsc::error::TryRecvError::Empty) => break,
                Err(async_mpsc::error::TryRecvError::Disconnected) => {
                    let msg = "Disconnected from the host".to_owned();
                    updates.push(Update::Closed(msg.clone()));
                    self.leave();
                    self.notice = msg;
                    break;
                }
            }
        }
        updates
    }
    pub fn chat(&self, text: String) -> bool {
        self.connection
            .as_ref()
            .is_some_and(|c| c.chat.try_send(text).is_ok())
    }
    pub fn input(&mut self, input: Input, jump_press: Option<bool>, brushing: bool) {
        if let Some(c) = &self.connection
            && c.input
                .lock()
                .expect("input mutex")
                .push_frame(input, jump_press, brushing)
        {
            c.changed.notify_one();
        }
    }
    fn invite_field(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Private join code");
            ui.checkbox(&mut self.reveal_code, "Show");
            if self.mode == Mode::Host && ui.button("Copy code").clicked() {
                ui.ctx().copy_text(self.code.clone());
            }
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.code)
                .password(!self.reveal_code)
                .desired_width(f32::INFINITY),
        );
    }

    pub fn panels(&mut self, ctx: &egui::Context, integrated: bool) {
        ctx.request_repaint_after(Duration::from_millis(20));
        let title = if self.mode == Mode::Host {
            "Host game"
        } else {
            "Join game"
        };
        crate::game_app::dialog(ctx, title, 446., |ui| {
            if self.connection.is_none() {
                field(ui, "Player name", &mut self.name);
                if self.mode == Mode::Host {
                    crate::game_app::mode_select(
                        ui,
                        &mut self.game_mode,
                        &mut self.structures,
                        false,
                    );
                    field(ui, "World name", &mut self.world_name);
                    field(ui, "World folder", &mut self.folder);
                    field(ui, "Seed for a new world", &mut self.seed);
                    ui.checkbox(&mut self.open_access, "Allow anyone to join without a code");
                    if !self.open_access {
                        self.invite_field(ui);
                        ui.small("Share this code with friends before hosting. Use 8–64 characters without spaces.");
                    }
                    ui.collapsing("Server settings", |ui| {
                        field(ui, "Bind IP and UDP port", &mut self.bind);
                        ui.checkbox(&mut self.browser, "Allow browser players on this computer");
                        if self.browser {
                            ui.label("ws://127.0.0.1:45211");
                            ui.small("Remote browsers need a secure WebSocket proxy. See the server guide.");
                        }
                        field(ui, "Import 3D terrain checkpoint (.rcv)", &mut self.import);
                        ui.add(egui::DragValue::new(&mut self.capacity).range(1..=rustcraft_net::MAX_PLAYERS).prefix("Player limit "));
                        ui.checkbox(&mut self.listed, "Register with directory");
                        if self.listed {
                            field(ui, "Directory URL", &mut self.directory);
                            field(ui, "Reachable IP and UDP port", &mut self.advertise);
                        }
                    });
                    if crate::game_app::primary(ui, "Start hosting") {
                        match self.host() {
                            Ok(config) => self.start(Route::Host {
                                config: Box::new(config),
                                mode: self.game_mode,
                                structures: self.structures,
                                browser: self.browser,
                                integrated,
                            }),
                            Err(e) => self.notice = format!("{e:#}"),
                        };
                    }
                } else {
                    field(ui, "Directory URL", &mut self.directory);
                    ui.horizontal(|ui| {
                        if ui.button("Browse directory").clicked() {
                            self.browse(false);
                        }
                        if ui.button("Find LAN games").clicked() {
                            self.browse(true);
                        }
                    });
                    let mut join = None;
                    for (i, e) in self.entries.iter().enumerate() {
                        if ui.button(&e.label).clicked() {
                            join = Some(i);
                        }
                    }
                    if let Some(i) = join {
                        let entry = self.entries.remove(i);
                        self.start(entry.route);
                    }
                    ui.separator();
                    self.invite_field(ui);
                    if ui.button("Join by code").clicked() {
                        self.start(Route::Directory {
                            url: self.directory.clone(),
                            id: String::new(),
                            code: self.code.clone(),
                        });
                    }
                    field(ui, "Direct IP and UDP port", &mut self.addr);
                    ui.collapsing("Verify host", |ui| {
                        ui.small("An exact match saves this certificate for the address. Ask the host for it privately.");
                        field(ui, "Certificate SHA-256 (optional)", &mut self.fingerprint);
                    });
                    if crate::game_app::primary(ui, "Direct connect") {
                        match self.addr.parse::<SocketAddr>() {
                            Ok(a) => self.start(Route::Direct {
                                address: a,
                                code: self.code.clone(),
                                fingerprint: self.fingerprint.clone(),
                            }),
                            Err(_) => self.notice = "Enter an IP address and port.".into(),
                        }
                    }
                }
            }
            if !self.notice.is_empty() {
                ui.label(&self.notice);
            }
            if ui.button("Back").clicked()
                || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                self.leave();
                self.open = false;
            }
        });
    }
}
fn field(ui: &mut egui::Ui, name: &str, value: &mut String) {
    ui.label(name);
    ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY));
}
impl Drop for Online {
    fn drop(&mut self) {
        self.leave();
    }
}
