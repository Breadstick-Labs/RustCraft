//! Native menus and the asynchronous link to either a listen host or a dedicated server.

use crate::connection::{Controls, Pace, Update};
use anyhow::{Context, Result};
use eframe::egui;

use rustcraft_net::{
    Input,
    client::{Client, Target},
    host::sharing::{host_check, lan_ipv4},
    host::{Config, RunningHost},
    identity::HostChanged,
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

mod browser;

pub(crate) const LAN_PORT: u16 = 45210;

pub(crate) fn share_address(address: SocketAddr) -> String {
    if address.port() == LAN_PORT {
        address.ip().to_string()
    } else {
        address.to_string()
    }
}

pub(crate) fn firewall_help(ui: &mut egui::Ui) {
    #[cfg(target_os = "windows")]
    ui.collapsing("Friends can’t connect?", |ui| {
        ui.label("On a trusted private network, choose Allow an app through Windows Firewall → Change settings. Allow this copy of RustCraft for Private networks only. If missing, choose Allow another app.");
        if ui.button("Open Windows Firewall").clicked() {
            let _ = std::process::Command::new("control.exe").arg("firewall.cpl").spawn();
        }
        if let Ok(path) = std::env::current_exe()
            && ui.button("Copy game path").clicked() {
            ui.ctx().copy_text(path.display().to_string());
        }
    });
    #[cfg(not(target_os = "windows"))]
    let _ = ui;
}

fn game_address(text: &str) -> Option<SocketAddr> {
    let text = text.trim();
    text.parse()
        .ok()
        .or_else(|| text.parse().ok().map(|ip| SocketAddr::new(ip, LAN_PORT)))
}
fn local_host(address: SocketAddr) -> bool {
    match address.ip() {
        std::net::IpAddr::V4(ip) => ip.is_private() || ip.is_loopback(),
        std::net::IpAddr::V6(ip) => ip.is_unique_local() || ip.is_loopback(),
    }
}

enum Route {
    Address(Target),
    Direct {
        address: SocketAddr,
        code: String,
        fingerprint: String,
    },
    Host {
        config: Box<Config>,
        mode: rustcraft_survival::progress::Mode,
        structures: bool,
        browser: Option<SocketAddr>,
    },
}
struct Connection {
    changed_host: mpsc::Receiver<HostChanged>,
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
        let (prompt, changed_host) = mpsc::channel();
        let direct = matches!(&route,Route::Direct{fingerprint,..} if fingerprint.trim().is_empty())
            || matches!(&route,Route::Address(t) if t.fingerprint.is_none()&&t.ticket.is_empty());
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
                    Route::Host {
                        config,
                        mode,
                        structures,
                        browser,
                    } => {
                        let server = RunningHost::start_with_web(
                            *config,
                            mode,
                            structures,
                            Default::default(),
                            browser,
                        )
                        .await?;
                        let server = host.insert(server);
                        let profile = rustcraft_net::identity::player_key(&identity)?;
                        let id = profile.verifying_key().to_bytes();
                        let identity_key: String = id.iter().map(|v| format!("{v:02x}")).collect();
                        server.console(&format!("op {identity_key}")).await?;
                        let mut address = server.address;
                        if address.ip().is_unspecified() && let Some(ip) = lan_ipv4() {
                            address.set_ip(ip.into());
                        }
                        let check = host_check(&server.fingerprint);
                        let address = share_address(address);
                        events.send(Update::Info(format!(
                            "Game address: {address}\nHost check: {check}"
                        ))).await?;
                        let (mut owner, snapshot) =
                            server.local_owner(&profile, name, skin).await?;
                        welcome(snapshot).await?;
                        loop {
                            let now = Instant::now();
                            let sample = shared
                                .lock()
                                .expect("input mutex")
                                .sample(now, now)
                                .expect("current tick");
                            let input = sample.input;
                            let sequence = sample.sequence;
                            events.send(Update::Sent(now, sample)).await?;
                            let frame = owner.exchange(input, outgoing.try_recv().ok()).await?;
                            events.send(Update::Frame(Box::new(frame), 0, sequence)).await?;
                        }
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
                        // A new direction can use spare capacity even when
                        // ordinary sends are waiting on an acknowledgement.
                        let (deadline, urgent) = {
                            let input = shared.lock().expect("input mutex");
                            (pace.deadline_for(&input), input.urgent())
                        };
                        let Some(deadline) = deadline else {
                            tokio::select! {
                                result = &mut frame => break result?,
                                _ = interrupt.notified() => continue,
                            }
                        };
                        tokio::select! {
                            result = &mut frame => break result?,
                            _ = std::future::ready(()), if urgent => {},
                            _ = tokio::time::sleep_until(deadline.into()) => {},
                            _ = interrupt.notified() => {},
                        }
                        let now = Instant::now();
                        let sample = {
                            let mut input = shared.lock().expect("input mutex");
                            pace.deadline_for(&input).and_then(|at| input.sample(now, at))
                        };
                        if let Some(sample) = sample {
                            #[cfg(feature = "interaction-trace")]
                            crate::interaction::input("send", sample.input);
                            requests
                                .send(sample.input, outgoing.try_recv().ok())
                                .await?;
                            events.send(pace.sent(now, sample)).await?;
                        }
                    };
                    #[cfg(feature = "interaction-trace")]
                    {
                        crate::interaction::mark("ack", frame.acknowledged.into(), 0);
                        crate::interaction::mark("rx", frame.tick, requests.rtt().as_micros() as u64);
                    }
                    let pending = pace.acknowledge_batch(Instant::now(), Some(requests.rtt()), frame.acknowledged)?;
                    events.send(Update::Frame(Box::new(frame), pending, pace.acknowledged)).await?;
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
                Err(e) => {
                    if direct
                        && let Some(change) = e.downcast_ref::<HostChanged>().filter(|c| local_host(c.address))
                    {
                        let _ = prompt.send(*change);
                    }
                    match e.downcast_ref::<std::io::Error>().map(|e| e.kind()) {
                        Some(std::io::ErrorKind::AddrInUse) =>
                            "That port is already in use. Close the other game or choose another port.".into(),
                        Some(std::io::ErrorKind::AddrNotAvailable) =>
                            "That address is unavailable. Check your network and refresh the address.".into(),
                        _ => e.to_string(),
                    }
                },
            }));
        });
        Self {
            changed_host,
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
    browser: browser::Browser,
    code: String,
    reveal_code: bool,
    open_access: bool,
    capacity: u32,
    connection: Option<Connection>,
    pub playing: bool,

    entries: Vec<Entry>,
    discovery: Option<mpsc::Receiver<Result<Vec<Entry>, String>>>,
    review: Option<HostChanged>,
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
            addr: String::new(),
            fingerprint: String::new(),
            bind: "0.0.0.0".into(),
            browser: Default::default(),
            code: String::new(),
            reveal_code: false,
            open_access: false,
            capacity: 8,
            connection: None,
            playing: false,

            entries: vec![],
            discovery: None,
            review: None,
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
        self.browser = Default::default();
        self.reveal_code = false;
        self.review = None;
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
        self.review = None;
        self.discovery = None;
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
            bind: game_address(&self.bind)
                .context("Enter an IP address, optionally followed by :port.")?,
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
    fn browse(&mut self) {
        self.entries.clear();
        self.notice = "Looking for games…".into();

        let (tx, rx) = mpsc::channel();
        self.discovery = Some(rx);
        self.rt.spawn(async move {
            let result = lan::browse().await.map(|games| {
                games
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
                    .collect()
            });
            let _ = tx.send(
                result
                    .map_err(|_| "Could not look for games. Check your local network.".to_owned()),
            );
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
                        "No games found. Try the host’s IP below on the same network.".into()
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
                    if let Ok(change) = c.changed_host.try_recv() {
                        self.leave();
                        self.notice.clear();
                        self.review = Some(change);
                        break;
                    }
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
    pub fn reset_input(&mut self, neutral: Input) {
        if let Some(c) = &mut self.connection {
            c.input.lock().expect("input mutex").reset(neutral);
            c.changed.notify_one();
        }
    }

    pub fn input(&mut self, input: Input, jump_press: Option<bool>, repeating_use: bool) -> u64 {
        let Some(c) = &self.connection else { return 0 };
        let mut controls = c.input.lock().expect("input mutex");
        if controls.push_frame(input, jump_press, repeating_use) {
            c.changed.notify_one();
        }
        controls.sequence()
    }
    fn invite_field(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Private game code");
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

    pub fn host_details(&self, ui: &mut egui::Ui) {
        if self.mode == Mode::Host {
            ui.label(&self.notice);
            if !self.open_access && ui.button("Copy join code").clicked() {
                ui.ctx().copy_text(self.code.clone());
            }
        }
    }
    pub fn panels(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(Duration::from_millis(20));
        let title = if self.mode == Mode::Host {
            "Host game"
        } else {
            "Join game"
        };
        crate::game_app::dialog(ctx, title, 446., |ui| {
            if let Some(change) = self.review {
                ui.heading("Is this your friend's game?");
                ui.label(format!("A different host is using {}. Ask your friend to open the game menu and compare the Host check.", change.address));
                ui.monospace(host_check(&change.fingerprint));
                ui.label("Only join if both checks match. This will remember the new host.");
                if crate::game_app::primary(ui, "Checks match · Join") {
                    self.start(Route::Direct {
                        address: change.address,
                        code: self.code.clone(),
                        fingerprint: hex::encode(change.fingerprint),
                    });
                } else if ui.button("Cancel").clicked()
                    || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    self.review = None;
                }
                return;
            }
            if self.connection.is_none() {
                field(ui, "Player name", &mut self.name);
                if self.mode == Mode::Host {
                    crate::game_app::mode_select(
                        ui,
                        &mut self.game_mode,
                        &mut self.structures,
                        None,
                    );
                    field(ui, "World name", &mut self.world_name);
                    field(ui, "World folder", &mut self.folder);
                    field(ui, "Seed for a new world", &mut self.seed);
                    ui.checkbox(&mut self.open_access, "Allow anyone to join without a code");
                    if !self.open_access {
                        self.invite_field(ui);
                        ui.small("Share this code with friends before hosting. Use 8–64 characters without spaces.");
                    }
                    self.browser.panel(ui);
                    firewall_help(ui);
                    ui.collapsing("Server settings", |ui| {
                        field(ui, "Bind IP (optional :port)", &mut self.bind);
                        field(ui, "Import 3D terrain checkpoint (.rcv)", &mut self.import);
                        ui.add(
                            egui::DragValue::new(&mut self.capacity)
                                .range(1..=rustcraft_net::MAX_PLAYERS)
                                .prefix("Player limit "),
                        );
                    });
                    if crate::game_app::primary(ui, "Start hosting") {
                        match self
                            .host()
                            .and_then(|config| Ok((config, self.browser.listener()?)))
                        {
                            Ok((config, browser)) => self.start(Route::Host {
                                config: Box::new(config),
                                mode: self.game_mode,
                                structures: self.structures,
                                browser,
                            }),
                            Err(e) => self.notice = format!("{e:#}"),
                        };
                    }
                } else {
                    if crate::game_app::theme::action(ui, "Find LAN games") {
                        self.browse();
                    }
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
                    ui.label("Game address");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.addr)
                            .hint_text("192.168.1.25")
                            .desired_width(f32::INFINITY),
                    );
                    ui.small("Just the IP is enough. Add :port only if the host changed it.");
                    ui.collapsing("Private game code (optional)", |ui| self.invite_field(ui));
                    ui.collapsing("Verify host", |ui| {
                        ui.small("An exact match saves this certificate for the address. Ask the host for it privately.");
                        field(ui, "Certificate SHA-256 (optional)", &mut self.fingerprint);
                    });
                    if crate::game_app::primary(ui, "Direct connect") {
                        match game_address(&self.addr)
                            .filter(|a| a.port() != 0 && !a.ip().is_unspecified())
                        {
                            Some(a) => self.start(Route::Direct {
                                address: a,
                                code: self.code.clone(),
                                fingerprint: self.fingerprint.clone(),
                            }),
                            None => {
                                self.notice = "Enter the game address shown by the host.".into()
                            }
                        }
                    }
                }
            }
            if !self.notice.is_empty() {
                ui.label(&self.notice);
            }
            if crate::game_app::theme::action(ui, "Back")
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

#[test]
fn lan_address_defaults_and_review_scope() {
    let addr = game_address(" 192.168.1.4 ").unwrap();
    assert_eq!(addr.port(), 45210);
    assert!(local_host(addr));
    assert_eq!(share_address(addr), "192.168.1.4");
    for text in ["192.168.1.4", "10.0.0.2:55", "fd00::4", "[fd00::4]:55"] {
        let address = game_address(text).unwrap();
        assert_eq!(share_address(address), text);
        assert_eq!(game_address(&share_address(address)), Some(address));
    }
    assert_eq!(game_address("10.0.0.2:55").unwrap().port(), 55);
    assert!(!local_host(game_address("203.0.113.1").unwrap()));
    assert!(game_address("invalid").is_none());
}
