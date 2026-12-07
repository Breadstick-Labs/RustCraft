//! Native menus and the asynchronous link to either a listen host or a dedicated server.
use crate::view::{self, Camera, View};
use anyhow::{Context, Result};
use eframe::egui::{self, Color32, Key};
use faultglass::{crew::Member, expedition::Expedition};
use faultglass_net::{
    Edit, Frame, Input, PROTOCOL, Peer,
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
    sync::{mpsc as async_mpsc, watch},
    task::JoinHandle,
};

enum Route {
    Address(Target),
    Directory {
        url: String,
        id: String,
        code: String,
    },
    Host(Config),
}
enum Update {
    Welcome(Vec<u8>),
    Frame(Frame),
    Info(String),
    Closed(String),
}
struct Connection {
    events: async_mpsc::Receiver<Update>,
    input: Arc<Mutex<Input>>,
    stop: watch::Sender<bool>,
    worker: JoinHandle<()>,
}
impl Connection {
    fn start(rt: &Runtime, route: Route, identity: PathBuf, name: String) -> Self {
        let (events, rx) = async_mpsc::channel(8);
        let input = Arc::new(Mutex::new(Input::default()));
        let shared = input.clone();
        let (stop, mut stopping) = watch::channel(false);
        let worker = rt.spawn(async move {
            let mut host = None;
            let operation = async {
                let target = match route {
                    Route::Address(t) => t,
                    Route::Directory { url, id, code } => {
                        directory_join(&url, id, code, &identity).await?
                    }
                    Route::Host(cfg) => {
                        let code = cfg.code.clone();
                        let server = RunningHost::start(cfg).await?;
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
                        target
                    }
                };
                let (mut client, snapshot) = Client::connect(target, &name, &identity).await?;
                events.send(Update::Welcome(snapshot)).await?;
                loop {
                    let input = {
                        let mut s = shared.lock().expect("input mutex");
                        let sample = *s;
                        s.select = None;
                        s.edit = None;
                        sample
                    };
                    events
                        .send(Update::Frame(client.exchange(input).await?))
                        .await?;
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
            input,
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
    rt: Runtime,
    identity: PathBuf,
    folder: String,
    import: String,
    mode: Mode,
    pub open: bool,
    name: String,
    world_name: String,
    seed: String,
    addr: String,
    bind: String,
    advertise: String,
    directory: String,
    listed: bool,
    code: String,
    capacity: u32,
    connection: Option<Connection>,
    world: Option<Expedition>,
    peers: Vec<Peer>,
    entries: Vec<Entry>,
    discovery: Option<mpsc::Receiver<Result<Vec<Entry>, String>>>,
    notice: String,
    last_edit: Instant,
    view: View,
}
impl Online {
    pub fn new(folder: &Path) -> Self {
        let base = folder.parent().unwrap_or(folder);
        Self {
            rt: tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("network runtime"),
            identity: base.join("network"),
            folder: base.join("hosted").to_string_lossy().into_owned(),
            import: String::new(),
            mode: Mode::Join,
            open: false,
            name: "Explorer".into(),
            world_name: "My island".into(),
            seed: "Expedition".into(),
            addr: "127.0.0.1:45210".into(),
            bind: "0.0.0.0:45210".into(),
            advertise: String::new(),
            directory: "http://127.0.0.1:50051".into(),
            listed: false,
            code: String::new(),
            capacity: 8,
            connection: None,
            world: None,
            peers: vec![],
            entries: vec![],
            discovery: None,
            notice: String::new(),
            last_edit: Instant::now(),
            view: View::default(),
        }
    }
    pub fn show(&mut self, mode: Mode) {
        self.open = true;
        self.mode = mode;
        self.notice.clear();
        self.entries.clear();
    }
    fn start(&mut self, route: Route) {
        self.notice = "Connecting…".into();
        self.connection = Some(Connection::start(
            &self.rt,
            route,
            self.identity.clone(),
            self.name.clone(),
        ));
    }
    fn host(&self) -> Result<Config> {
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
            reserved_owner: Some(
                faultglass_net::identity::player_key(&self.identity)?
                    .verifying_key()
                    .to_bytes(),
            ),
            capacity: self.capacity,
            code: self.code.clone(),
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
                let mut client = faultglass_discovery::connect(&url)
                    .await
                    .map_err(anyhow::Error::from_boxed)?;
                let listings = client
                    .list(faultglass_discovery::pb::ListRequest { protocol: PROTOCOL })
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
    fn leave(&mut self) {
        if let Some(c) = self.connection.take() {
            c.stop.send_replace(true);
            drop(c.events);
            let _ = self.rt.block_on(c.worker);
        }
        self.world = None;
        self.peers.clear();
    }
    fn poll(&mut self) {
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
        let Some(c) = self.connection.as_mut() else {
            return;
        };
        let mut error = None;
        loop {
            match c.events.try_recv() {
                Ok(Update::Info(s)) => self.notice = s,
                Ok(Update::Welcome(bytes)) => match Expedition::restore(&bytes) {
                    Ok(g) => {
                        self.world = Some(g);
                        if self.mode != Mode::Host {
                            self.notice.clear();
                        }
                    }
                    Err(e) => {
                        error = Some(e.into());
                        break;
                    }
                },
                Ok(Update::Frame(f)) => {
                    let result = Member::restore(&f.record)
                        .and_then(|m| self.world.as_mut()?.apply_frame(f.tick, m, &f.changes).ok());
                    if result.is_none() {
                        error = Some("The host sent an invalid world update.".into());
                        break;
                    }
                    self.peers = f.peers;
                }
                Ok(Update::Closed(msg)) => {
                    error = Some(msg);
                    break;
                }
                Err(async_mpsc::error::TryRecvError::Empty) => break,
                Err(async_mpsc::error::TryRecvError::Disconnected) => {
                    error = Some("Disconnected from the host.".into());
                    break;
                }
            }
        }
        if let Some(error) = error {
            self.leave();
            self.notice = error;
        }
    }
    pub fn panels(&mut self, ctx: &egui::Context) {
        self.poll();
        ctx.request_repaint_after(Duration::from_millis(20));
        if self.world.is_some() {
            self.play(ctx);
            return;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| view::horizon(ui));
        egui::Window::new(if self.mode == Mode::Host {
            "Host game"
        } else {
            "Join game"
        })
        .collapsible(false)
        .resizable(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .default_width(410.)
        .vscroll(true)
        .show(ctx, |ui| {
            if self.connection.is_none() {
                field(ui, "Player name", &mut self.name);
                if self.mode == Mode::Host {
                    field(ui, "World name", &mut self.world_name);
                    field(ui, "World folder", &mut self.folder);
                    field(ui, "Seed for a new world", &mut self.seed);
                    ui.collapsing("Server settings", |ui| {
                        field(ui, "Bind IP and UDP port", &mut self.bind);
                        field(ui, "Import .faultglass when creating", &mut self.import);
                        ui.add(egui::Slider::new(&mut self.capacity, 1..=32).text("Player limit"));
                        field(
                            ui,
                            "Private join code (optional, 8+ characters)",
                            &mut self.code,
                        );
                        ui.checkbox(&mut self.listed, "Register with directory");
                        if self.listed {
                            field(ui, "Directory URL", &mut self.directory);
                            field(ui, "Reachable IP and UDP port", &mut self.advertise);
                        }
                    });
                    if ui.button("Start hosting").clicked() {
                        match self.host() {
                            Ok(c) => self.start(Route::Host(c)),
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
                    field(ui, "Private join code", &mut self.code);
                    if ui.button("Join by code").clicked() {
                        self.start(Route::Directory {
                            url: self.directory.clone(),
                            id: String::new(),
                            code: self.code.clone(),
                        });
                    }
                    field(ui, "Direct IP and UDP port", &mut self.addr);
                    if ui.button("Direct connect").clicked() {
                        match self.addr.parse::<SocketAddr>() {
                            Ok(a) => {
                                self.start(Route::Address(Target::direct(a, self.code.clone())))
                            }
                            Err(_) => self.notice = "Enter an IP address and port.".into(),
                        }
                    }
                }
            }
            if !self.notice.is_empty() {
                ui.label(&self.notice);
            }
            if ui.button("Back").clicked() {
                self.leave();
                self.open = false;
            }
        });
    }
    fn play(&mut self, ctx: &egui::Context) {
        let g = self.world.as_ref().expect("world received");
        let mut leave = false;
        let p = g.explorer();
        egui::TopBottomPanel::top("server-status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Leave game").clicked() {
                    leave = true;
                }
                ui.strong(g.seed());
                ui.label(format!(
                    "{} online · Health {}% · Air {}s",
                    1 + self.peers.len(),
                    p.health.div_ceil(3),
                    p.breath.div_ceil(30)
                ));
                if !self.notice.is_empty() {
                    ui.label(&self.notice);
                }
            });
        });
        if leave {
            self.leave();
            self.open = false;
            return;
        }
        let Some(c) = &self.connection else {
            return;
        };
        let mut input = c.input.lock().expect("input mutex");
        let (walk, swim, jump, selection) = ctx.input(|i| {
            let held = |a, b| i.focused && (i.key_down(a) || i.key_down(b));
            let jump = held(Key::Space, Key::W) || held(Key::ArrowUp, Key::W);
            let keys = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
            ];
            (
                i8::from(held(Key::D, Key::ArrowRight)) - i8::from(held(Key::A, Key::ArrowLeft)),
                i8::from(held(Key::S, Key::ArrowDown)) - i8::from(jump),
                jump,
                keys.iter().position(|&k| i.key_pressed(k)),
            )
        });
        input.walk = walk;
        input.swim = swim;
        input.jump = jump;
        if let Some(i) = selection {
            input.select = Some(i as u8);
        }
        egui::TopBottomPanel::bottom("server-pack").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, item) in view::NAMES.iter().enumerate() {
                    if ui
                        .selectable_label(
                            i == p.selected,
                            format!("{} {item} ×{}", i + 1, p.inventory[i]),
                        )
                        .clicked()
                    {
                        input.select = Some(i as u8);
                    }
                }
            });
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let r = ui.available_rect_before_wrap();
                let camera = Camera::follow(r, g);
                let resp = ui.allocate_rect(r, egui::Sense::click_and_drag());
                let aim = ctx
                    .pointer_hover_pos()
                    .filter(|_| resp.hovered())
                    .map(|p| camera.target(p));
                if let Some((x, y)) = aim
                    && self.last_edit.elapsed() >= Duration::from_millis(134)
                {
                    let edit = ui.input(|i| {
                        if i.pointer.secondary_down() {
                            Some(Edit::Place(x, y))
                        } else if i.pointer.primary_down() {
                            Some(Edit::Mine(x, y))
                        } else {
                            None
                        }
                    });
                    if let Some(edit) = edit {
                        input.edit = Some(edit);
                        self.last_edit = Instant::now();
                    }
                }
                self.view.draw(ui, g, &camera, aim);
                let painter = ui.painter_at(r);
                for peer in &self.peers {
                    let body = camera.rect(peer.x, peer.y, 3., 6.);
                    painter.rect_filled(body, 0., Color32::from_rgb(54, 166, 150));
                    painter.rect_filled(
                        camera.rect(peer.x, peer.y, 3., 1.5),
                        0.,
                        Color32::from_rgb(240, 186, 91),
                    );
                    painter.text(
                        body.center_top(),
                        egui::Align2::CENTER_BOTTOM,
                        &peer.name,
                        egui::FontId::monospace(12.),
                        Color32::WHITE,
                    );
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
