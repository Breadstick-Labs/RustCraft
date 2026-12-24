//! Opt-in scenes for --window-smoke and a disposable loopback --peer-smoke.
//! Drive real controls by their rendered labels so
//! screenshots follow the UI on Retina and standard-density displays.
use super::{Desktop, Menu};
use crate::preferences::{Binding, Button};
use eframe::egui::{self, Event, Key, Modifiers, PointerButton};
use std::{env, path::PathBuf, time::Instant};

pub(super) struct Walkthrough {
    dir: PathBuf,
    step: usize,
    peer: bool,
    started: Instant,
    pending: Vec<Event>,
    waiting: Option<&'static str>,
}

impl Walkthrough {
    pub fn new(prefs: &mut crate::preferences::Preferences) -> Option<Self> {
        match env::var("RUSTCRAFT_PREVIEW_SCENE").as_deref() {
            Ok("chat-storybook") => prefs.look = crate::textures::Look::Storybook,
            Ok("chat" | "chat-creative" | "chat-hardcore") => (),
            _ => return None,
        }
        Self::start(false)
    }

    pub fn peer() -> Option<Self> {
        (env::var("RUSTCRAFT_PREVIEW_SCENE").as_deref() == Ok("peer-chat"))
            .then(|| Self::start(true))
            .flatten()
    }

    fn start(peer: bool) -> Option<Self> {
        let dir = PathBuf::from(env::var_os("RUSTCRAFT_PREVIEW_DIR")?);
        std::fs::create_dir_all(&dir).expect("preview directory");
        Some(Self {
            dir,
            step: 0,
            peer,
            started: Instant::now(),
            pending: vec![],
            waiting: None,
        })
    }

    pub fn input(&mut self, raw: &mut egui::RawInput) {
        raw.focused = true;
        raw.events.append(&mut self.pending);
    }

    fn hover_sword(&mut self, ctx: &egui::Context) {
        self.pending.push(Event::PointerMoved(
            ctx.screen_rect().center() + egui::vec2(-172., 168.),
        ));
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.pending.push(Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
        }
    }

    fn click(&mut self, ctx: &egui::Context, label: &str) {
        let layers = ctx.memory(|m| m.layer_ids().collect::<Vec<_>>());
        let pos = ctx
            .graphics(|g| {
                layers
                    .iter()
                    .filter_map(|id| g.get(*id))
                    .flat_map(|list| list.all_entries())
                    .find_map(|shape| {
                        let egui::Shape::Text(text) = &shape.shape else {
                            return None;
                        };
                        let bounds = text.visual_bounding_rect();
                        (text.galley.text() == label && shape.clip_rect.contains(bounds.center()))
                            .then_some(bounds.center())
                    })
            })
            .unwrap_or_else(|| panic!("Missing visible control {label} at step {}", self.step));
        self.pending.push(Event::PointerMoved(pos));
        for pressed in [true, false] {
            self.pending.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
    }

    pub fn advance(&mut self, app: &mut Desktop, ctx: &egui::Context) {
        let elapsed = self.started.elapsed().as_secs_f32();
        assert!(elapsed < 90., "Timed out at walkthrough step {}", self.step);
        if let Some(name) = self.waiting {
            let capture = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    let Event::Screenshot {
                        user_data, image, ..
                    } = e
                    else {
                        return None;
                    };
                    (*user_data.data.as_ref()?.downcast_ref::<&str>()? == name)
                        .then(|| image.clone())
                })
            });
            let Some(image) = capture else { return };
            crate::preview::save_png(&self.dir.join(format!("{name}.png")), &image);
            self.waiting = None;
        } else {
            let settle = match (self.peer, self.step) {
                (false, 0) => 2.,
                (false, 13) | (true, 6) => 0.95,
                _ => 0.35,
            };
            if elapsed < settle
                || ctx.will_discard()
                || app.menu == Menu::Loading
                || app.lake.as_ref().is_some_and(|lake| !lake.ready())
            {
                return;
            }
            let name = if self.peer {
                if !app.online.playing
                    || app.menu != Menu::Play
                    || (self.step == 0
                        && (!app.chat.received_once("Player · <Scout> Hello from Play")
                            || !app.explorer.pack.items.belt[0].is_some_and(|v| v.id == 272)))
                    || (self.step == 2
                        && !app
                            .chat
                            .received_once("Player · <Explorer> Hello from native"))
                    || (self.step == 4
                        && !app
                            .chat
                            .received_once("Whisper · From Scout: see you there"))
                {
                    return;
                }
                [
                    "peer", "public", "reply", "private", "history", "pack", "sword",
                ][self.step]
            } else {
                [
                    "title",
                    "new",
                    "solo",
                    "editor",
                    "draft",
                    "sent",
                    "recall",
                    "cancel",
                    "suggest",
                    "complete",
                    "help",
                    "denied",
                    "inventory",
                    "sword",
                    "advanced",
                    "resume",
                    "pause",
                    "settings",
                    "controls",
                    "search",
                    "filtered",
                    "listening",
                    "remapped",
                    "saved",
                    "playing",
                    "reopened",
                    "verified",
                ][self.step]
            };
            self.waiting = Some(name);
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(name)));
            return;
        }
        if self.peer {
            match self.step {
                0 | 2 => {
                    self.key(Key::T);
                    self.pending.push(Event::Text(
                        if self.step == 0 {
                            "Hello from native"
                        } else {
                            "/w Scout meet at the cave"
                        }
                        .into(),
                    ));
                }
                1 | 3 => self.key(Key::Enter),
                4 => self.key(Key::E),
                5 => self.hover_sword(ctx),
                _ => {
                    assert!(
                        app.chat
                            .received_once("Whisper · To Scout: meet at the cave")
                    );
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
            }
        } else {
            match self.step {
                0 => {
                    use rustcraft_survival::progress::Mode;
                    app.new_world.mode = match env::var("RUSTCRAFT_PREVIEW_SCENE").as_deref() {
                        Ok("chat-hardcore") => Mode::Hardcore,
                        Ok("chat-creative") => Mode::Creative,
                        _ => Mode::Survival,
                    };
                    self.click(ctx, "New game");
                }
                1 => {
                    app.new_world.seed = "64".into();
                    self.click(ctx, "Generate world");
                }
                2 => {
                    assert!(app.menu == Menu::Play && app.embedded.is_some() && !app.sharing());
                    app.explorer.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(272));
                    self.key(Key::T);
                }
                3 => {
                    assert!(app.chat.open);
                    self.pending.push(Event::Text("Found a cave".into()));
                }
                4 | 9 | 25 => self.key(Key::Enter),
                5 => {
                    assert!(
                        !app.chat.open && app.chat.received_once("Player · <Owner> Found a cave")
                    );
                    self.key(Key::T);
                    self.key(Key::ArrowUp);
                }
                6 | 15 | 23 => self.key(Key::Escape),
                14 => {
                    assert!(app.prefs.advanced_tooltips);
                    self.key(Key::Escape);
                }
                7 | 10 => {
                    self.key(Key::Slash);
                    self.pending.push(Event::Text("/".into()));
                    self.pending.push(Event::Text(
                        if self.step == 7 {
                            "he"
                        } else {
                            "time set night"
                        }
                        .into(),
                    ));
                    if self.step == 10 {
                        self.key(Key::Enter);
                    }
                }
                8 => self.key(Key::Tab),
                11 => self.key(Key::E),
                12 => self.hover_sword(ctx),
                13 => self.key(Key::I),
                16 => self.click(ctx, "Settings"),
                17 => self.click(ctx, "Controls"),
                18 => self.click(ctx, "Search controls"),
                19 => self.pending.push(Event::Text("Open chat".into())),
                20 => self.click(ctx, "T"),
                21 => self.key(Key::G),
                22 => self.click(ctx, "Done"),
                24 => {
                    assert_eq!(app.prefs.button(Binding::Chat), Some(Button::Key(Key::G)));
                    assert_eq!(
                        crate::preferences::Preferences::load(&app.root).button(Binding::Chat),
                        Some(Button::Key(Key::G))
                    );
                    self.key(Key::G);
                    self.pending.push(Event::Text("g".into()));
                    self.pending.push(Event::Text("New binding".into()));
                }
                26 => {
                    assert!(!app.chat.open && app.menu == Menu::Play);
                    assert!(app.chat.received_once("Player · <Owner> New binding"));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                _ => unreachable!(),
            }
        }
        self.step += 1;
        self.started = Instant::now();
    }
}
