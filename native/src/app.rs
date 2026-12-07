use crate::{
    saves,
    session::Session,
    view::{self, Camera, View},
};
use eframe::egui::{self, Align2, Color32, Key, RichText, Vec2};
use faultglass::expedition::{DAY_LENGTH, Expedition, Movement};
use std::{
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use uuid::Uuid;

#[derive(PartialEq, Eq)]
enum Page {
    Title,
    Create,
    Load,
    Explore,
    Pause,
}

struct Active {
    session: Session,
    slot: PathBuf,
    _lock: std::fs::File,
}

pub struct Desktop {
    online: crate::online::Online,
    folder: PathBuf,
    active: Option<Active>,
    page: Page,
    seed: String,
    import: String,
    slots: Vec<saves::Slot>,
    notice: String,
    view: View,
    last_frame: Instant,
    last_save: Instant,
    last_edit: Option<Instant>,
    smoke_frame: Option<u32>,
}

impl Desktop {
    pub fn new(folder: PathBuf, smoke: bool) -> Self {
        let now = Instant::now();
        Self {
            online: crate::online::Online::new(&folder),
            folder,
            active: None,
            page: Page::Title,
            seed: String::new(),
            import: String::new(),
            slots: vec![],
            notice: String::new(),
            view: View::default(),
            last_frame: now,
            last_save: now,
            last_edit: None,
            smoke_frame: smoke.then_some(0),
        }
    }

    fn enter(&mut self, world: Expedition, slot: PathBuf, pause: bool) -> io::Result<()> {
        let (slot, lock) = saves::claim(&self.folder, slot)?;
        saves::write(&slot, &world)?;
        self.active = Some(Active {
            session: Session::new(world),
            slot,
            _lock: lock,
        });
        self.page = if pause { Page::Pause } else { Page::Explore };
        self.notice.clear();
        self.last_frame = Instant::now();
        self.last_save = self.last_frame;
        self.last_edit = None;
        Ok(())
    }

    fn load(&mut self, path: &Path, import: bool) {
        let slot = if import {
            saves::new_slot(&self.folder)
        } else {
            path.to_owned()
        };
        if let Err(e) = saves::read(path).and_then(|game| self.enter(game, slot, true)) {
            self.notice = format!("Could not open world. {e}");
        }
    }

    fn create(&mut self) {
        let seed = if self.seed.is_empty() {
            Uuid::new_v4().simple().to_string()[..12].to_string()
        } else {
            self.seed.clone()
        };
        let result = Expedition::seeded(&seed)
            .map_err(io::Error::other)
            .and_then(|world| self.enter(world, saves::new_slot(&self.folder), false));
        if let Err(e) = result {
            self.notice = format!("Could not start world. {e}");
        }
    }

    fn save(&mut self) -> bool {
        self.last_save = Instant::now();
        if let Some(active) = &self.active
            && let Err(e) = saves::write(&active.slot, active.session.game())
        {
            self.notice = format!("Could not save this world. {e}");
            return false;
        }
        true
    }

    fn browse(&mut self) {
        self.page = Page::Load;
        self.notice.clear();
        match saves::list(&self.folder) {
            Ok(slots) => self.slots = slots,
            Err(e) => self.notice = format!("Could not list worlds. {e}"),
        }
    }

    fn menus(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| view::horizon(ui));
        let width = (ctx.screen_rect().width() - 32.0).clamp(220.0, 440.0);
        egui::Window::new("World menu")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size([width, 0.0])
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.add_space(8.0);
                match self.page {
                    Page::Title => {
                        ui.heading(
                            RichText::new("FAULTGLASS")
                                .monospace()
                                .strong()
                                .size(40.0)
                                .color(Color32::from_rgb(248, 205, 126)),
                        );
                        ui.add_space(14.0);
                        if menu_button(ui, "New game") {
                            self.seed.clear();
                            self.notice.clear();
                            self.page = Page::Create;
                        }
                        if menu_button(ui, "Load world") {
                            self.browse();
                        }
                        if menu_button(ui, "Host game") {
                            self.online.show(crate::online::Mode::Host);
                        }
                        if menu_button(ui, "Join game") {
                            self.online.show(crate::online::Mode::Join);
                        }
                        if menu_button(ui, "Quit") {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    Page::Create => {
                        ui.heading("Create a world");
                        ui.add_space(8.0);
                        ui.label("World seed");
                        let field = ui.add(
                            egui::TextEdit::singleline(&mut self.seed)
                                .hint_text("Leave blank for a random island")
                                .desired_width(f32::INFINITY),
                        );
                        if menu_button(ui, "Generate world")
                            || (field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                        {
                            self.create();
                        }
                        if menu_button(ui, "Back") {
                            self.page = Page::Title;
                            self.notice.clear();
                        }
                    }
                    Page::Load => {
                        ui.heading("Your worlds");
                        ui.add_space(6.0);
                        if self.slots.is_empty() {
                            ui.label("No saved worlds yet.");
                        }
                        let mut choice = None;
                        egui::ScrollArea::vertical()
                            .max_height((ctx.screen_rect().height() * 0.28).max(50.0))
                            .show(ui, |ui| {
                                for slot in &self.slots {
                                    if menu_button(ui, &slot.label) {
                                        choice = Some(slot.path.clone());
                                    }
                                }
                            });
                        if let Some(path) = choice {
                            self.load(&path, false);
                        }
                        ui.separator();
                        ui.label("Import a portable world");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.import)
                                .hint_text("Drop a .faultglass file here or paste its path")
                                .desired_width(f32::INFINITY),
                        );
                        let dropped =
                            ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone()));
                        if let Some(path) = dropped {
                            self.load(&path, true);
                        } else if ui
                            .add_enabled(
                                !self.import.trim().is_empty(),
                                egui::Button::new("Import as new world"),
                            )
                            .clicked()
                        {
                            let path = PathBuf::from(self.import.trim().trim_matches('"'));
                            self.load(&path, true);
                        }
                        if menu_button(ui, "Back") {
                            self.page = Page::Title;
                            self.notice.clear();
                        }
                    }
                    _ => {}
                }
                if !self.notice.is_empty() {
                    ui.colored_label(Color32::LIGHT_RED, &self.notice);
                }
                ui.add_space(8.0);
            });
    }

    fn pause(&mut self, ctx: &egui::Context) {
        egui::Window::new("Expedition paused")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                if let Some(a) = &self.active {
                    ui.label(format!(
                        "{}   ·   Tick {}",
                        a.session.game().seed(),
                        a.session.game().tick()
                    ));
                    ui.add_space(5.0);
                    ui.label("A/D walk · Space jump · W/S swim");
                    ui.label("Left click mines · Right click places · 1–7 selects");
                    ui.add_space(6.0);
                    if ui.button("Copy world file path").clicked() {
                        ui.ctx().copy_text(a.slot.to_string_lossy().into_owned());
                    }
                }
                if menu_button(ui, "Resume exploration") {
                    self.page = Page::Explore;
                }
                if menu_button(ui, "Save & return to title") && self.save() {
                    self.active = None;
                    self.page = Page::Title;
                    self.notice.clear();
                }
                if !self.notice.is_empty() {
                    ui.colored_label(Color32::LIGHT_RED, &self.notice);
                }
            });
    }

    fn play(&mut self, ctx: &egui::Context, elapsed: Duration) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.page == Page::Pause {
                self.page = Page::Explore;
            } else {
                self.save();
                self.page = Page::Pause;
            }
        }
        let Some(active) = &mut self.active else {
            return;
        };
        let s = &mut active.session;
        let player = s.game().explorer();
        let mut pause_clicked = false;
        egui::TopBottomPanel::top("vitals").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Menu").clicked() {
                    pause_clicked = true;
                }
                ui.strong(s.game().seed());
                let tick = s.game().tick();
                let phase = match (tick % DAY_LENGTH) * 8 / DAY_LENGTH {
                    0 => "Dawn",
                    1 => "Morning",
                    2 | 3 => "Afternoon",
                    4 => "Dusk",
                    5 | 6 => "Night",
                    _ => "Predawn",
                };
                ui.label(format!("Day {} · {phase}", 1 + tick / DAY_LENGTH));
                ui.colored_label(
                    Color32::from_rgb(245, 151, 132),
                    format!("Health {}%", player.health.div_ceil(3)),
                );
                if player.breath < 240 {
                    ui.colored_label(
                        Color32::LIGHT_BLUE,
                        format!("Air {} s", player.breath.div_ceil(30)),
                    );
                }
                if player.deaths > 0 {
                    ui.label(format!("Respawns {}", player.deaths));
                }
            });
        });
        if pause_clicked {
            self.page = Page::Pause;
        }
        let playing = self.page == Page::Explore;
        egui::TopBottomPanel::bottom("inventory").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (slot, name) in view::NAMES.iter().enumerate() {
                    let label =
                        RichText::new(format!("{}  {name}  ×{}", slot + 1, player.inventory[slot]))
                            .color(view::item_color(slot));
                    if ui
                        .add_enabled(
                            playing,
                            egui::Button::new(label).selected(slot == player.selected),
                        )
                        .clicked()
                    {
                        s.edit(|g| g.select(slot));
                    }
                }
            });
            if !self.notice.is_empty() {
                ui.colored_label(Color32::LIGHT_RED, &self.notice);
            }
        });
        if playing {
            let (movement, selected) = ctx.input(|i| {
                if !i.focused {
                    return (Movement::default(), None);
                }
                let held = |a, b| i.key_down(a) || i.key_down(b);
                let up = held(Key::W, Key::ArrowUp) || i.key_down(Key::Space);
                (
                    Movement {
                        walk: i32::from(held(Key::D, Key::ArrowRight))
                            - i32::from(held(Key::A, Key::ArrowLeft)),
                        swim: i32::from(held(Key::S, Key::ArrowDown)) - i32::from(up),
                        jump: up,
                    },
                    [
                        Key::Num1,
                        Key::Num2,
                        Key::Num3,
                        Key::Num4,
                        Key::Num5,
                        Key::Num6,
                        Key::Num7,
                    ]
                    .iter()
                    .position(|&k| i.key_pressed(k)),
                )
            });
            if let Some(slot) = selected {
                s.edit(|g| g.select(slot));
            }
            s.advance(elapsed, movement);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let area = ui.available_rect_before_wrap();
                let camera = Camera::follow(area, s.game());
                let response = ui.allocate_rect(area, egui::Sense::click_and_drag());
                let pointer = ctx
                    .pointer_hover_pos()
                    .filter(|p| response.hovered() && area.contains(*p) && playing);
                let aim = pointer.map(|p| camera.target(p));
                if let Some((x, y)) = aim {
                    let (mine, place, pressed) = ui.input(|i| {
                        (
                            i.pointer.primary_down(),
                            i.pointer.secondary_down(),
                            i.pointer.any_pressed(),
                        )
                    });
                    if (mine || place)
                        && (pressed
                            || self
                                .last_edit
                                .is_none_or(|t| t.elapsed() >= Duration::from_millis(125)))
                    {
                        s.edit(|game| {
                            if place {
                                game.place(x, y);
                            } else {
                                game.mine(x, y);
                            }
                        });
                        self.last_edit = Some(Instant::now());
                    }
                }
                self.view.draw(ui, s.game(), &camera, aim);
            });
        if pause_clicked || (playing && self.last_save.elapsed() >= Duration::from_secs(5)) {
            self.save();
        }
        if self.page == Page::Pause {
            self.pause(ctx);
        }
    }
}

fn menu_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add_sized([ui.available_width(), 32.0], egui::Button::new(label))
        .clicked()
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_frame);
        self.last_frame = now;
        if self.online.open {
            self.online.panels(ctx);
        } else if self.active.is_some() {
            self.play(ctx, elapsed);
        } else {
            self.menus(ctx);
        }
        if let Some(frame) = self.smoke_frame {
            if frame == 2 {
                self.seed = "Window smoke".into();
                self.create();
                assert!(self.active.is_some(), "{}", self.notice);
            }
            if frame >= 8
                && self
                    .active
                    .as_ref()
                    .is_some_and(|a| a.session.game().tick() >= 2)
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            self.smoke_frame = Some(frame + 1);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.save() {
            self.page = Page::Pause;
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if self.page == Page::Explore || self.smoke_frame.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}
