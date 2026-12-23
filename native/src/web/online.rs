//! Join only. WebSocket frames carry the same postcard packets as native
//! clients and share their bounded input schedule.
use crate::connection::{Controls, MAX_PENDING, Pace, Update};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer, SigningKey};
use eframe::egui;
use rustcraft_net::{
    COLLECTION_PROTOCOL, FISH_PROTOCOL, Frame, Hello, Input, MAX_FRAME, Request, SCENE_PROTOCOL,
    TIMBER_PROTOCOL, TRIAL_PROTOCOL, VILLAGE_PROTOCOL, Welcome,
};
use std::{cell::RefCell, collections::VecDeque, path::Path, rc::Rc};
use wasm_bindgen::{JsCast, closure::Closure, prelude::wasm_bindgen};
use web_sys::{MessageEvent, WebSocket};
use web_time::{Duration, Instant};

mod address;

#[wasm_bindgen(module = "/src/web/platform.js")]
extern "C" {
    fn lan_server() -> Option<String>;
}

fn local_page() -> bool {
    web_sys::window().is_some_and(|window| {
        window.is_secure_context()
            && web_sys::Url::new(&window.origin())
                .is_ok_and(|page| address::local_page(&page.protocol(), &page.hostname()))
    })
}

enum Phase {
    Challenge,
    Welcome,
    Play(Pace),
}

struct Connection {
    login: Option<(Box<SigningKey>, Hello)>,
    protocol: u32,
    socket: WebSocket,
    _callback: Closure<dyn FnMut(MessageEvent)>,
    inbox: Rc<RefCell<VecDeque<Vec<u8>>>>,
    phase: Phase,
    input: Controls,
    chat: RefCell<VecDeque<String>>,
    last: Instant,
}

fn identity(origin: &str) -> Result<SigningKey> {
    let key = format!("player/{origin}");
    let mut seed = [0; 32];
    if let Some(data) = super::get(&key) {
        seed = STANDARD
            .decode(data)?
            .try_into()
            .map_err(|_| anyhow::anyhow!("Invalid player identity"))?;
    } else {
        getrandom::fill(&mut seed).map_err(|_| anyhow::anyhow!("Secure randomness unavailable"))?;
        super::set(&key, &STANDARD.encode(seed))?;
    }
    Ok(SigningKey::from_bytes(&seed))
}

fn packet<T: serde::de::DeserializeOwned>(data: &[u8]) -> Result<T> {
    let (packet, rest) = postcard::take_from_bytes(data)?;
    ensure!(rest.is_empty(), "Invalid trailing data");
    Ok(packet)
}

impl Connection {
    fn connect(menu: &Online) -> Result<Self> {
        let addr = menu.address.trim();
        let url = web_sys::Url::new(addr)
            .ok()
            .context("Enter a WebSocket URL")?;
        ensure!(
            url.username().is_empty()
                && url.password().is_empty()
                && url.search().is_empty()
                && url.hash().is_empty(),
            "Enter the server URL without credentials, query or fragment"
        );
        address::check(
            &url.protocol(),
            &url.hostname(),
            &url.port(),
            menu.local,
            menu.preset.as_deref(),
        )?;
        let name = menu.name.trim();
        ensure!(
            !name.is_empty() && name.len() <= 48,
            "Enter a player name up to 48 bytes"
        );
        let key = identity(&url.origin())?;
        let hello = Hello {
            protocol: TRIAL_PROTOCOL,
            name: name.to_string(),
            key: key.verifying_key().to_bytes(),
            ticket: vec![],
            code: menu.code.trim().to_owned(),
            signature: vec![],
            skin: menu.skin.clone(),
        };
        Self::open(&url.href(), Box::new(key), hello)
    }

    fn open(addr: &str, key: Box<SigningKey>, hello: Hello) -> Result<Self> {
        let socket = WebSocket::new(addr)
            .ok()
            .context(address::open_failure(addr))?;
        socket.set_binary_type(web_sys::BinaryType::Arraybuffer);
        let inbox = Rc::new(RefCell::new(VecDeque::new()));
        let queue = inbox.clone();
        let callback = Closure::new(move |event: MessageEvent| {
            let mut queue = queue.borrow_mut();
            if queue.len() >= MAX_PENDING {
                queue.clear();
                queue.push_back(vec![]);
                return;
            }
            // Permit a burst of small replies without raising the original
            // two-frame memory budget on a backgrounded tab.
            let buffered: usize = queue.iter().map(Vec::len).sum();
            let data = event
                .data()
                .dyn_into::<js_sys::ArrayBuffer>()
                .ok()
                .filter(|b| {
                    let len = b.byte_length() as usize;
                    len <= MAX_FRAME && buffered + len <= 2 * MAX_FRAME
                })
                .map(|b| js_sys::Uint8Array::new(&b).to_vec())
                .unwrap_or_default();
            queue.push_back(data);
        });
        socket.set_onmessage(Some(callback.as_ref().unchecked_ref()));
        Ok(Self {
            socket,
            _callback: callback,
            inbox,
            protocol: hello.protocol,
            login: Some((key, hello)),
            phase: Phase::Challenge,
            input: Default::default(),
            chat: Default::default(),
            last: Instant::now(),
        })
    }

    fn receive(&mut self) -> Result<Option<Update>> {
        let Some(data) = self.inbox.borrow_mut().pop_front() else {
            let closed = self.socket.ready_state() >= WebSocket::CLOSING;
            let timed_out = self.last.elapsed() >= Duration::from_secs(15);
            if (closed || timed_out) && matches!(self.phase, Phase::Challenge) {
                bail!(address::open_failure(&self.socket.url()));
            }
            ensure!(!closed, "Disconnected from the server.");
            ensure!(!timed_out, "Server timed out");
            return Ok(None);
        };
        self.last = Instant::now();
        let update = match &mut self.phase {
            Phase::Challenge => {
                let (key, hello) = self.login.as_mut().context("Missing login")?;
                let nonce = data
                    .as_slice()
                    .try_into()
                    .context("Invalid browser handshake")?;
                hello.signature = key
                    .sign(&rustcraft_net::web_proof(nonce))
                    .to_bytes()
                    .to_vec();
                let bytes = postcard::to_allocvec(hello)?;
                self.phase = Phase::Welcome;
                self.send(&bytes)?;
                return Ok(None);
            }
            Phase::Welcome => match packet::<Welcome>(&data)? {
                response
                    if response.protocol_rejected()
                        && let Some(previous) = rustcraft_net::previous_protocol(self.protocol) =>
                {
                    let (key, mut hello) = self.login.take().context("Missing login")?;
                    hello.protocol = previous;
                    *self = Self::open(&self.socket.url(), key, hello)?;
                    return Ok(None);
                }
                Welcome::Rejected(reason) => bail!("{reason}"),
                Welcome::Agent => bail!("Expected a graphical game session"),
                Welcome::Ready(arrival) => {
                    self.login = None;
                    ensure!(arrival.player.valid(), "Invalid spawn");
                    self.input.push(Input {
                        yaw: arrival.player.yaw,
                        pitch: arrival.player.pitch,
                        slot: arrival.player.slot as u8,
                        ..Default::default()
                    });
                    self.phase = Phase::Play(Pace::new(self.last));
                    Update::Welcome(arrival)
                }
            },
            Phase::Play(pace) => {
                let frame = if rustcraft_net::supports_trials(self.protocol) {
                    Frame::with_trials(packet(&data)?).context("Invalid trial view")?
                } else if rustcraft_net::supports_blocks(self.protocol) {
                    Frame::with_blocks(packet(&data)?).context("Invalid block view")?
                } else if rustcraft_net::supports_chests(self.protocol) {
                    Frame::with_chests(packet(&data)?).context("Invalid chest view")?
                } else if rustcraft_net::supports_glow_ink(self.protocol) {
                    Frame::with_glow_ink(packet(&data)?).context("Invalid sign glow")?
                } else if rustcraft_net::supports_inscriptions(self.protocol) {
                    Frame::with_inscriptions(packet(&data)?).context("Invalid sign text")?
                } else if rustcraft_net::supports_stands(self.protocol) {
                    Frame::with_stand(packet(&data)?).context("Invalid brewing stand")?
                } else if rustcraft_net::supports_elixirs(self.protocol) {
                    Frame::with_elixirs(packet(&data)?).context("Invalid potion effects")?
                } else if rustcraft_net::supports_quarry(self.protocol) {
                    Frame::with_quarry(packet(&data)?).context("Invalid quarry world view")?
                } else if matches!(self.protocol, FISH_PROTOCOL | TIMBER_PROTOCOL) {
                    Frame::with_fish(packet(&data)?).context("Invalid fish view")?
                } else if rustcraft_net::supports_horses(self.protocol) {
                    Frame::with_horses(packet(&data)?).context("Invalid horse view")?
                } else if rustcraft_net::supports_emeralds(self.protocol) {
                    Frame::with_emeralds(packet(&data)?).context("Invalid emerald world view")?
                } else if self.protocol == VILLAGE_PROTOCOL {
                    Frame::with_village(packet(&data)?).context("Invalid village view")?
                } else if self.protocol == SCENE_PROTOCOL {
                    Frame::with_scene(packet(&data)?)
                } else if self.protocol == COLLECTION_PROTOCOL {
                    Frame::with_collections(packet(&data)?)
                } else {
                    packet(&data)?
                };
                let frame = frame.with_protocol(self.protocol);
                Update::Frame(Box::new(frame), pace.acknowledge(self.last, None)?)
            }
        };
        Ok(Some(update))
    }

    fn poll(&mut self) -> Result<Vec<Update>> {
        let mut updates = Vec::new();
        while let Some(update) = self.receive()? {
            updates.push(update);
        }
        let now = Instant::now();
        if let Phase::Play(pace) = &mut self.phase
            && let Some(deadline) = pace.deadline()
            && let Some(sample) = self.input.sample(now, deadline)
        {
            let packet = postcard::to_allocvec(&Request {
                input: sample.input,
                chat: self.chat.borrow_mut().pop_front(),
            })?;
            updates.push(pace.sent(now, sample));
            self.send(&packet)?;
        }
        Ok(updates)
    }
    fn send(&self, bytes: &[u8]) -> Result<()> {
        ensure!(
            self.socket.ready_state() == WebSocket::OPEN,
            "Disconnected from server"
        );
        self.socket
            .send_with_u8_array(bytes)
            .ok()
            .context("Failed to send to server")
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.socket.set_onmessage(None);
        let _ = self.socket.close();
    }
}

pub struct Online {
    pub open: bool,
    pub playing: bool,
    pub skin: Vec<u8>,
    name: String,
    address: String,
    local: bool,
    preset: Option<String>,
    code: String,
    connection: Option<Connection>,
}

impl Online {
    pub fn new(_: &Path) -> Self {
        let local = local_page();
        let preset = if local { lan_server() } else { None };
        Self {
            open: false,
            playing: false,
            skin: vec![],
            name: "Explorer".into(),
            local,
            address: preset.as_deref().unwrap_or("ws://127.0.0.1:45211").into(),
            preset,
            code: String::new(),
            connection: None,
        }
    }
    pub fn show(&mut self) {
        self.open = true;
        self.code.clear();
    }
    pub fn leave(&mut self) {
        self.connection = None;
        self.playing = false;
    }
    pub fn poll(&mut self) -> Vec<Update> {
        let Some(conn) = &mut self.connection else {
            return vec![];
        };
        match conn.poll() {
            Ok(updates) => {
                self.playing = matches!(conn.phase, Phase::Play(_));
                updates
            }
            Err(e) => {
                self.leave();
                vec![Update::Closed(e.to_string())]
            }
        }
    }
    pub fn input(&mut self, input: Input, jump_press: Option<bool>, brushing: bool) {
        if let Some(c) = &mut self.connection {
            c.input.push_frame(input, jump_press, brushing);
        }
    }
    pub fn chat(&self, text: String) -> bool {
        let Some(c) = &self.connection else {
            return false;
        };
        let mut chat = c.chat.borrow_mut();
        if chat.len() >= 8 {
            return false;
        }
        chat.push_back(text);
        true
    }
    pub fn join_menu(&mut self, ui: &mut egui::Ui, error: &mut String) {
        let back = ui.ctx().input(|i| i.key_pressed(egui::Key::Escape));
        crate::game_app::heading(ui, "Join game");
        ui.add_space(4.);
        if self.connection.is_none() {
            ui.label("Player name");
            ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(f32::INFINITY));
            ui.label("Server WebSocket URL");
            ui.add(egui::TextEdit::singleline(&mut self.address).desired_width(f32::INFINITY));
            if self.local {
                ui.label(
                    "Use ws:// with a private IPv4 address only on a trusted LAN. The invite and game traffic are unencrypted. Use wss:// elsewhere."
                );
            } else {
                ui.label("Use wss:// for remote play. For trusted LAN ws://, run scripts/lan-browser.py on this computer.");
                ui.hyperlink_to(
                    "Get the matching source ZIP and web engine",
                    "https://github.com/Breadstick-Labs/RustCraft/releases",
                );
            }
            ui.label("Private join code (optional)");
            let code = ui.add(
                egui::TextEdit::singleline(&mut self.code)
                    .password(true)
                    .desired_width(f32::INFINITY),
            );
            let submit = code.lost_focus() && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter));
            ui.separator();
            ui.columns(2, |cols| {
                if cols[0].button("Back").clicked() || back {
                    self.open = false;
                    error.clear();
                } else if crate::game_app::primary(&mut cols[1], "Connect") || submit {
                    match Connection::connect(self) {
                        Ok(c) => {
                            self.connection = Some(c);
                            error.clear();
                        }
                        Err(e) => *error = e.to_string(),
                    }
                }
            });
        } else if ui.button("Cancel").clicked() || back {
            self.leave();
        } else {
            ui.label("Connecting…");
        }
    }
}
