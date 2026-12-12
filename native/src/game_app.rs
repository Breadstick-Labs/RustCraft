mod chat;
mod journal;
mod living;
mod network;
mod previews;
pub(crate) use journal::mode_select;
mod weapon;
mod weather;
use crate::{
    controller::Player,
    preview::WindowSmoke,
    renderer::{Landscape, TerrainGpu},
    scene::Scene,
    slots::{self, Slot},
};
use eframe::{
    egui::{self, Color32, Key},
    egui_wgpu::{Callback, RenderState},
};
use glam::Vec2;
use rustcraft_survival::life::{Aim, Command, Explorer, Life, Station};
use rustcraft_voxel::{Block, ChunkPos, WIDTH, World, seed_from_text};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

enum Menu {
    Title,
    Multiplayer,
    New,
    Load,
    Play,
    Paused,
    Fallen,
}
pub struct Desktop {
    wardrobe: crate::skin::Wardrobe,
    palette: crate::survival_ui::Palette,
    islands: Vec<PathBuf>,
    lake: crate::lake::Lake,
    life: Life,
    chime: crate::chime::Chime,
    explorer: Explorer,
    remote_furnace: Option<rustcraft_survival::Furnace>,
    remote_chest: Option<Vec<Option<rustcraft_survival::Stack>>>,
    command: Option<Command>,
    wheel_remainder: f32,
    mine_held: bool,
    placement: RepeatPlacement,
    swing: Option<Instant>,
    use_pressed: bool,
    weapon_edges: std::collections::VecDeque<Command>,
    remote_mining_cell: Option<[i32; 3]>,
    remote_light: Option<[i32; 3]>,
    encounter: rustcraft_survival::encounter::View,
    chat: chat::Chat,
    furnishings: rustcraft_survival::furnishings::Furnishings,
    inscription: crate::field_art::Inscription,
    online: crate::online::Online,
    peer_probe: Option<std::path::PathBuf>,
    root: PathBuf,
    prefs: crate::preferences::Preferences,
    settings_open: bool,
    mode: rustcraft_survival::progress::Mode,
    structures: bool,
    hide_hud: bool,
    view_mode: u8,
    descend: bool,
    sprint: bool,
    forward_tap: Option<Instant>,
    double_running: bool,
    last_jump: Option<Instant>,
    journal_open: bool,
    stats_page: bool,
    seen_goals: u32,
    confirm_delete: bool,
    feedback: Option<(Instant, String)>,
    audio: crate::audio::Audio,
    renderer: RenderState,
    scene: Scene,
    world: World,
    player: Player,
    slot: Option<Slot>,
    menu: Menu,
    name: String,
    seed: String,
    available: Vec<(PathBuf, String)>,
    error: String,
    smoke: Option<WindowSmoke>,
    tick: u32,
    elapsed: f32,
    previous_flight_feet: Option<[f32; 3]>,
    last: Instant,
    saved: Instant,
    dirty: bool,
    benchmark: Option<crate::benchmark::Benchmark>,
    benchmark_done: Option<std::sync::mpsc::Sender<std::io::Result<()>>>,
    save_worker: Option<std::thread::JoinHandle<std::io::Result<()>>>,
    leave_after_save: bool,
    debug_overlay: bool,
}
impl Desktop {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        root: PathBuf,
        smoke: bool,
        benchmark: Option<(PathBuf, bool, bool)>,
        benchmark_done: Option<std::sync::mpsc::Sender<std::io::Result<()>>>,
    ) -> Self {
        let renderer = cc
            .wgpu_render_state
            .as_ref()
            .expect("wgpu renderer")
            .clone();
        let mut prefs = crate::preferences::Preferences::load(&root);
        let mut pack_error = String::new();
        let pixels = crate::textures::load(&root, &prefs.texture_pack).unwrap_or_else(|err| {
            pack_error = err.to_string();
            prefs.texture_pack.clear();
            crate::textures::original()
        });
        crate::item_art::install(&cc.egui_ctx, &pixels);
        let gpu = TerrainGpu::new(&renderer, &pixels);
        let skin = crate::skin::load(&root, &prefs.skin).unwrap_or_else(|err| {
            prefs.skin.clear();
            pack_error = err.to_string();
            crate::skin::ranger()
        });
        let mut wardrobe = crate::skin::Wardrobe::new(&cc.egui_ctx, skin);
        if smoke && std::env::var("RUSTCRAFT_PREVIEW_SCENE").as_deref() == Ok("wardrobe") {
            wardrobe.show(&root);
        }
        gpu.upload_skin(&renderer.queue, 0, wardrobe.pixels.as_raw());
        gpu.upload_skin(&renderer.queue, 1, crate::skin::ranger().as_raw());
        let mut online = crate::online::Online::new(&root);
        if !prefs.skin.is_empty() {
            online.skin = wardrobe.pixels.as_raw().clone();
        }
        renderer.renderer.write().callback_resources.insert(gpu);
        let benchmark = benchmark.map(|(path, flight, crowd)| {
            crate::benchmark::Benchmark::new(path, flight, crowd, &renderer.adapter.get_info())
        });
        if let Some(bench) = &benchmark {
            prefs.view_chunks = bench.radius;
            prefs.world_resolution = bench.resolution;
        } else if smoke && let Ok(percent) = std::env::var("RUSTCRAFT_PREVIEW_SCALE") {
            prefs.world_resolution = crate::resolution::valid(percent.parse().unwrap_or(100));
        }
        let seed = if benchmark.is_some() {
            crate::benchmark::SEED
        } else {
            seed_from_text("RustCraft Highlands")
        };
        let mut player = Player::new(seed);
        let flight = benchmark.as_ref().is_some_and(|b| b.flight);
        player.feet[1] += 8.;
        if benchmark.is_some() {
            player.feet = crate::benchmark::FLIGHT_ORIGIN;
        }
        player.pitch = -0.22;
        configure_theme(&cc.egui_ctx);
        prefs.apply_scale(&cc.egui_ctx, false);
        Self {
            lake: Default::default(),
            prefs,
            settings_open: false,
            mode: Default::default(),
            structures: true,
            hide_hud: false,
            view_mode: 0,
            descend: false,
            sprint: false,
            forward_tap: None,
            double_running: false,
            last_jump: None,
            journal_open: false,
            stats_page: false,
            seen_goals: 0,
            confirm_delete: false,
            feedback: None,
            audio: Default::default(),
            life: Default::default(),
            chime: Default::default(),
            explorer: {
                let mut actor = Explorer::default();
                if flight {
                    actor.mode = rustcraft_survival::progress::Mode::Creative;
                    actor.flying = true;
                }
                actor
            },
            remote_furnace: None,
            remote_chest: None,
            command: None,
            wheel_remainder: 0.,
            mine_held: false,
            placement: Default::default(),
            swing: None,
            use_pressed: false,
            weapon_edges: Default::default(),
            remote_mining_cell: None,
            remote_light: None,
            encounter: Default::default(),
            chat: Default::default(),
            furnishings: Default::default(),
            inscription: Default::default(),
            peer_probe: None,
            online,
            wardrobe,
            palette: Default::default(),
            islands: slots::islands(&root),
            root,
            renderer,
            scene: Scene::default(),
            world: World::new(seed),
            player,
            slot: None,
            menu: if benchmark.is_some() {
                Menu::Play
            } else {
                Menu::Title
            },
            benchmark,
            benchmark_done,
            save_worker: None,
            leave_after_save: false,
            debug_overlay: false,
            name: "New world".into(),
            seed: String::new(),
            available: vec![],
            error: pack_error,
            smoke: smoke.then(WindowSmoke::new),
            tick: 0,
            elapsed: 0.,
            previous_flight_feet: None,
            last: Instant::now(),
            saved: Instant::now(),
            dirty: false,
        }
    }
    fn capture(&mut self, ctx: &egui::Context, on: bool) {
        self.wheel_remainder = 0.;
        self.placement = Default::default();
        self.use_pressed = false;
        self.mine_held = false;
        self.swing = None;
        if self.smoke.is_some() || self.peer_probe.is_some() {
            return;
        }
        let grab = if !on {
            egui::CursorGrab::None
        } else if cfg!(target_os = "macos") {
            // AppKit supports relative mouse lock, but not confinement to a window.
            egui::CursorGrab::Locked
        } else {
            egui::CursorGrab::Confined
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(grab));
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!on));
    }
    fn enter(&mut self, ctx: &egui::Context, result: std::io::Result<(Slot, World)>) {
        match result {
            Ok((slot, world)) => {
                self.player = slot.info.player;
                self.life = slot.info.life.clone();
                self.explorer = slot.info.explorer.clone();
                self.encounter = self.life.encounter.view(self.player.feet);
                self.seen_goals = self.explorer.journal.bits();
                self.confirm_delete = false;
                self.command = None;
                self.weapon_edges.clear();
                self.slot = Some(slot);
                self.world = world;
                self.renderer
                    .renderer
                    .write()
                    .callback_resources
                    .get_mut::<TerrainGpu>()
                    .unwrap()
                    .clear();
                self.scene = Scene::default();
                self.menu = Menu::Play;
                self.tick = 0;
                self.elapsed = 0.;
                self.previous_flight_feet = None;
                self.saved = Instant::now();
                self.dirty = false;
                self.error.clear();
                self.capture(ctx, true);
            }
            Err(e) => self.error = e.to_string(),
        }
    }
    fn create(&mut self, ctx: &egui::Context) {
        let seed = if self.seed.trim().is_empty() {
            uuid::Uuid::new_v4().as_u128() as u64
        } else {
            seed_from_text(self.seed.trim())
        };
        let name = if self.name.trim().is_empty() {
            "New world"
        } else {
            self.name.trim()
        };
        self.enter(
            ctx,
            Slot::create_with_rules(
                &self.root,
                name.to_owned(),
                seed,
                self.mode,
                self.structures,
            ),
        );
    }
    fn save(&mut self) -> bool {
        if self.save_worker.is_some() {
            return false;
        }
        if let Some(slot) = self.slot.as_mut() {
            slot.info.player = self.player;
            slot.info.life = self.life.clone();
            slot.info.explorer = self.explorer.clone();
            let save = slot.snapshot(&self.world);
            self.save_worker = Some(std::thread::spawn(move || save.write()));
        }
        self.saved = Instant::now();
        self.dirty = false;
        true
    }
    fn finish_save(&mut self) -> bool {
        let Some(worker) = self.save_worker.take() else {
            return true;
        };
        match worker
            .join()
            .unwrap_or_else(|_| Err(std::io::Error::other("Save worker stopped")))
        {
            Ok(()) => true,
            Err(e) => {
                self.error = format!("Could not save: {e}");
                self.dirty = true;
                self.leave_after_save = false;
                false
            }
        }
    }
    fn poll_save(&mut self, ctx: &egui::Context) {
        if self.save_worker.as_ref().is_some_and(|j| j.is_finished()) && !self.finish_save() {
            self.menu = Menu::Paused;
            self.weapon_edges.clear();
            self.command = Some(Command::CancelWeapon);
            self.capture(ctx, false);
            return;
        }
        if self.leave_after_save && self.save_worker.is_none() {
            if self.dirty {
                self.save();
            } else {
                self.leave_after_save = false;
                self.slot = None;
                self.menu = Menu::Title;
            }
        }
    }
    fn play(&mut self, ctx: &egui::Context, dt: f32) {
        self.descend = ctx.input(|i| i.modifiers.shift);
        if self.online.playing && self.chat_controls(ctx) {
            self.send_network_input(Vec2::ZERO, false, None);
            return;
        }
        if ctx.input(|i| i.key_pressed(self.prefs.key(0))) {
            let now = Instant::now();
            self.double_running = self
                .forward_tap
                .is_some_and(|prev| now.duration_since(prev).as_millis() < 300);
            self.forward_tap = Some(now);
        }
        if !ctx.input(|i| i.key_down(self.prefs.key(0))) {
            self.double_running = false;
        }
        self.sprint = self.double_running || ctx.input(|i| i.modifiers.ctrl);
        self.player.sneaking = self.descend && !self.explorer.flying;
        let inventory_open = !matches!(self.explorer.station, Station::Closed);
        if !inventory_open {
            self.palette.typing = false;
        }
        let reading =
            self.explorer.journey.ending == rustcraft_survival::encounter::Ending::Reading;
        let input_locked = reading || inventory_open || self.explorer.vitals.health == 0;
        if ctx.input(|i| {
            (i.key_pressed(self.prefs.key(5))
                && !self.palette.typing
                && !matches!(self.explorer.station, Station::Sign(_)))
                || (inventory_open && i.key_pressed(Key::Escape))
        }) {
            self.command = Some(if inventory_open {
                Command::Close
            } else {
                Command::Inventory
            });
        }
        if !reading
            && ctx.input(|i| (i.key_pressed(Key::Escape) && !inventory_open) || !i.focused)
            && self.smoke.is_none()
            && self.peer_probe.is_none()
        {
            self.menu = Menu::Paused;
            self.weapon_edges.clear();
            self.command = Some(Command::CancelWeapon);
            self.capture(ctx, false);
            if self.online.playing {
                self.send_network_input(Vec2::ZERO, false, None);
            }
            self.save();
            return;
        }
        let (walk, jump, look, slot, edit) = ctx.input(|i| {
            let key = |k| i32::from(i.key_down(k));
            let dir = Vec2::new(
                (key(self.prefs.key(3)) - key(self.prefs.key(2))) as f32,
                (key(self.prefs.key(0)) - key(self.prefs.key(1))) as f32,
            );
            let look = i
                .events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::MouseMoved(d) => Some(*d),
                    _ => None,
                })
                .fold(egui::Vec2::ZERO, |a, b| a + b);
            let slot = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
            ]
            .iter()
            .position(|&k| i.key_pressed(k));
            let edit = if i.pointer.primary_down() || i.pointer.primary_pressed() {
                Some(false)
            } else if i.pointer.secondary_pressed() {
                Some(true)
            } else {
                None
            };
            let slot = if !input_locked && i.focused && slot.is_none() {
                let mut lines = 0.;
                for e in &i.events {
                    if let egui::Event::MouseWheel {
                        unit,
                        delta,
                        modifiers,
                    } = e
                        && !modifiers.command
                        && !modifiers.ctrl
                    {
                        lines += match unit {
                            egui::MouseWheelUnit::Point => delta.y / 40.,
                            egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => delta.y,
                        };
                    }
                }
                wheel_slot(self.player.slot, &mut self.wheel_remainder, lines)
            } else {
                self.wheel_remainder = 0.;
                slot
            };
            (dir, i.key_down(self.prefs.key(4)), look, slot, edit)
        });
        let (walk, jump, look, slot, mut edit) = if input_locked {
            (Vec2::ZERO, false, egui::Vec2::ZERO, None, None)
        } else {
            (walk, jump, look, slot, edit)
        };
        if !input_locked && ctx.input(|i| i.key_pressed(self.prefs.key(4))) {
            if !self.online.playing {
                self.explorer.journal.jumps += 1;
            }
            let current = Instant::now();
            if self.explorer.mode == rustcraft_survival::progress::Mode::Creative
                && self
                    .last_jump
                    .is_some_and(|p| current.duration_since(p).as_millis() < 320)
            {
                self.command = Some(Command::ToggleFlight);
                self.last_jump = None;
            } else {
                self.last_jump = Some(current);
            }
        }
        if !input_locked && ctx.input(|i| i.key_pressed(Key::Q)) {
            self.command = Some(Command::Toss);
        }
        if !input_locked && ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Middle)) {
            self.command = Some(Command::PickBlock);
        }
        if !input_locked && ctx.input(|i| i.pointer.primary_pressed()) {
            self.command = Some(Command::Attack);
        }
        if slot.is_some_and(|slot| slot != self.player.slot) || input_locked {
            self.weapon_edges.clear();
        }
        let selected = slot.unwrap_or(self.player.slot);
        if !input_locked
            && self.explorer.pack.items.belt[selected]
                .is_some_and(|s| rustcraft_survival::life::combat::holdable(s.id))
        {
            ctx.input(|i| {
                for event in &i.events {
                    if let egui::Event::PointerButton {
                        button: egui::PointerButton::Secondary,
                        pressed,
                        ..
                    } = event
                    {
                        self.weapon_edges.push_back(if *pressed {
                            Command::Use
                        } else {
                            Command::ReleaseWeapon
                        });
                    }
                }
            });
            if edit == Some(true) {
                edit = None;
            }
        }
        let now = Instant::now();
        let repeatable = self.explorer.pack.items.belt[selected]
            .and_then(rustcraft_survival::placement::block)
            .is_some();
        if self.placement.repeat(
            now,
            selected,
            edit == Some(true),
            !input_locked
                && repeatable
                && edit != Some(false)
                && ctx.input(|i| i.pointer.secondary_down()),
        ) {
            edit = Some(true);
        }
        self.mine_held = edit == Some(false);
        if edit == Some(true)
            || self.mine_held
                && self
                    .swing
                    .is_none_or(|s| s.elapsed() >= Duration::from_millis(270))
        {
            self.swing = Some(now);
        }
        self.use_pressed |= edit == Some(true);
        self.player.yaw = (self.player.yaw + look.x * 0.0021 * self.prefs.sensitivity)
            .rem_euclid(std::f32::consts::TAU);
        self.player.pitch = (self.player.pitch
            - look.y
                * 0.0021
                * self.prefs.sensitivity
                * if self.prefs.invert_y { -1. } else { 1. })
        .clamp(-1.54, 1.54);
        if let Some(slot) = slot {
            self.player.slot = slot;
        }
        if self.online.playing {
            self.send_network_input(walk, jump, edit);
            return;
        }
        let previous = self.player.feet;
        self.elapsed += dt.min(0.1);
        while self.elapsed >= 1. / 60. {
            self.previous_flight_feet = self.explorer.flying.then_some(self.player.feet);
            if self.explorer.flying
                && self.explorer.mode == rustcraft_survival::progress::Mode::Creative
            {
                self.player.fly(
                    &mut self.world,
                    walk,
                    f32::from(jump) - f32::from(self.descend && !input_locked),
                    1. / 60.,
                );
            } else if self.explorer.mount.is_none() {
                let sprint = self.explorer.running(self.sprint, walk.y, self.descend);
                if sprint && self.tick.is_multiple_of(3) {
                    self.explorer.vitals.exhaust(0.01);
                }
                self.player.step_with_speed(
                    &mut self.world,
                    walk,
                    jump,
                    1. / 60.,
                    self.explorer.movement_speed(sprint),
                );
            }
            self.elapsed -= 1. / 60.;
            self.tick = self.tick.wrapping_add(1);
            if self.tick.is_multiple_of(3) {
                self.advance_survival(ctx, walk != Vec2::ZERO);
            }
        }
        self.dirty |= previous != self.player.feet || look != egui::Vec2::ZERO || slot.is_some();
        if self.dirty && self.saved.elapsed() > Duration::from_secs(5) {
            self.save();
        }
    }
    fn view_matrix(&self, eye: glam::Vec3, look: glam::Vec3, aspect: f32) -> glam::Mat4 {
        glam::Mat4::perspective_rh(
            self.prefs.field_of_view.to_radians(),
            aspect.max(0.1),
            0.05,
            260.,
        ) * glam::Mat4::look_to_rh(eye, look, glam::Vec3::Y)
    }
    fn backdrop(&mut self, ctx: &egui::Context) {
        if matches!(
            self.menu,
            Menu::Title | Menu::New | Menu::Load | Menu::Multiplayer
        ) {
            let t = self
                .smoke
                .as_ref()
                .and_then(|s| s.title_seconds())
                .unwrap_or_else(|| ctx.input(|i| i.time) as f32);
            self.lake.paint(ctx, t);
            return;
        }
        let area = ctx.screen_rect();
        let radius = if self.online.playing {
            self.prefs.view_chunks.min(crate::streaming::VIEW_DISTANCE)
        } else {
            self.prefs.view_chunks
        };
        self.scene.set_radius(radius);
        let (eye, look) = self.camera_pose();
        if let Some(benchmark) = &mut self.benchmark {
            benchmark.observe_camera(eye);
        }
        let center = ChunkPos {
            x: (eye.x.floor() as i32).div_euclid(WIDTH as i32),
            z: (eye.z.floor() as i32).div_euclid(WIDTH as i32),
        };
        {
            let mut renderer = self.renderer.renderer.write();
            self.scene.prepare(
                &mut self.world,
                center,
                renderer.callback_resources.get_mut::<TerrainGpu>().unwrap(),
                &self.renderer.device,
            );
        }
        let target = (matches!(self.menu, Menu::Play)
            && matches!(self.explorer.station, Station::Closed))
        .then(|| {
            rustcraft_survival::placement::target(
                &mut self.world,
                &self.player,
                self.explorer.pack.items.belt[self.player.slot],
            )
        })
        .flatten()
        .map(|hit| hit.hit.0);
        let cb = Landscape {
            resolution: self.prefs.world_resolution,
            benchmark_drawn: self.benchmark.as_ref().map(|b| b.drawn.clone()),
            eye,
            dimension: rustcraft_survival::travel::Dimension::of(&self.world),
            daylight: self.life.daylight(),
            radius,
            clock: self.life.world_time(),
            light: if self.online.playing {
                self.remote_light
            } else {
                self.life.nearest_light(self.player.feet)
            },
            damage: if self.mine_held
                && target.is_some()
                && target
                    == (if self.online.playing {
                        self.remote_mining_cell
                    } else {
                        self.explorer.mining_cell()
                    }) {
                self.explorer.progress.clamp(0., 1.)
            } else {
                0.
            },
            view: self.view_matrix(eye, look, area.aspect_ratio()),
            target,
        };
        ctx.layer_painter(egui::LayerId::background())
            .add(Callback::new_paint_callback(area, cb));
    }
    fn controls(&mut self, ctx: &egui::Context) {
        if self.wardrobe.open {
            if self.wardrobe.panel(ctx, &self.root, &mut self.prefs.skin) {
                self.renderer
                    .renderer
                    .read()
                    .callback_resources
                    .get::<TerrainGpu>()
                    .unwrap()
                    .upload_skin(&self.renderer.queue, 0, self.wardrobe.pixels.as_raw());
                self.online.skin = if self.prefs.skin.is_empty() {
                    vec![]
                } else {
                    self.wardrobe.pixels.as_raw().clone()
                };
                if let Err(e) = self.prefs.save(&self.root) {
                    self.error = e.to_string();
                }
            }
            return;
        }
        if self.journal_open {
            self.journal_window(ctx);
            return;
        }
        if self.settings_open {
            if self.prefs.panel(ctx, &self.root) {
                self.settings_open = false;
                self.prefs.apply_scale(ctx, false);
                let pixels = crate::textures::load(&self.root, &self.prefs.texture_pack)
                    .unwrap_or_else(|err| {
                        self.error = err.to_string();
                        self.prefs.texture_pack.clear();
                        crate::textures::original()
                    });
                crate::item_art::install(ctx, &pixels);
                if let Some(gpu) = self
                    .renderer
                    .renderer
                    .read()
                    .callback_resources
                    .get::<TerrainGpu>()
                {
                    crate::textures::upload(&self.renderer.queue, &gpu.atlas, &pixels);
                }
                if let Err(e) = self.prefs.save(&self.root) {
                    self.error = e.to_string();
                }
            }
            return;
        }
        if matches!(self.menu, Menu::Multiplayer) {
            self.online.panels(ctx);
            if !self.online.open {
                self.menu = Menu::Title;
            }
            return;
        }
        if matches!(self.menu, Menu::Play) {
            if self.explorer.journey.ending == rustcraft_survival::encounter::Ending::Reading {
                if crate::ending::credits(ctx) {
                    self.command = Some(Command::DismissEnding);
                }
                return;
            }
            crate::ending::boss_bar(ctx, self.encounter.dragon.as_ref());
            if self.hide_hud
                && matches!(self.explorer.station, Station::Closed)
                && self.explorer.vitals.health > 0
            {
                return;
            }
            if let Station::Sign(p) = self.explorer.station {
                if let Some(cmd) = self.inscription.panel(ctx, p, &self.furnishings) {
                    self.command = Some(cmd);
                }
                return;
            }
            self.inscription.reset();
            if let Some(hit) = self.player.target(&mut self.world)
                && let Some(lines) = self.furnishings.signs.get(&hit.cell.to_array())
                && lines.iter().any(|s| !s.is_empty())
            {
                crate::field_art::read_sign(ctx, lines);
            }
            let area = ctx.screen_rect();
            let paint = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("aim"),
            ));
            let aiming =
                matches!(self.explorer.station, Station::Closed) && self.explorer.vitals.health > 0;
            if aiming {
                self.paint_weather(&paint, area);
            }
            let c = area.center();
            if aiming && self.view_mode != 2 {
                for d in [egui::vec2(4., 0.), egui::vec2(0., 4.)] {
                    paint.line_segment([c - d, c + d], (2., Color32::from_white_alpha(230)));
                }
            }
            if self.view_mode == 0 && matches!(self.explorer.station, Station::Closed) {
                weapon::paint(
                    &paint,
                    area,
                    self.explorer.pack.items.belt[self.player.slot],
                    self.explorer.weapon_pose,
                    self.wardrobe.texture.id(),
                    self.swing
                        .map_or(0., |t| (t.elapsed().as_secs_f32() / 0.27).min(1.)),
                );
            }
            if let Some(charge) = self.explorer.weapon_pose {
                let left = c + egui::vec2(-10., 11.);
                let right = left + egui::vec2(20., 0.);
                paint.line_segment([left, right], (3., Color32::BLACK));
                let (width, color) = match charge {
                    0 => (20., Color32::LIGHT_BLUE),
                    21.. => (20., Color32::GOLD),
                    draw => (f32::from(draw - 1), Color32::WHITE),
                };
                paint.line_segment([left, left + egui::vec2(width, 0.)], (2., color));
            }
            let furnace = if self.online.playing {
                self.remote_furnace.as_ref()
            } else if let Station::Furnace(p) = self.explorer.station {
                self.life.furnace_at(p)
            } else {
                None
            };
            let chest = if self.online.playing {
                self.remote_chest.clone()
            } else if let Station::Chest(p) = self.explorer.station {
                self.life.chest_view(p)
            } else {
                None
            };
            self.chime
                .update(&self.life.notes, self.life.time, self.player.feet);
            crate::navigation::hud(
                ctx,
                &self.explorer,
                &self.player,
                self.life.world_time(),
                &self.world,
            );
            if let Some(cmd) = crate::survival_ui::hud(
                ctx,
                &self.explorer,
                &mut self.player.slot,
                &mut self.palette,
                &self.wardrobe,
                furnace,
                chest.as_deref(),
            ) {
                self.command = Some(cmd);
            }
            return;
        }
        let screen = ctx.screen_rect();
        if matches!(self.menu, Menu::Title) {
            self.home(ctx);
            return;
        }
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            screen,
            0.,
            Color32::from_black_alpha(82),
        );
        let max_width = if matches!(self.menu, Menu::New) {
            430.
        } else {
            360.
        };
        let menu_frame = menu_frame();
        egui::Area::new(egui::Id::new(("menu",std::mem::discriminant(&self.menu)))).anchor(egui::Align2::CENTER_CENTER,egui::Vec2::ZERO).show(ctx,|ui|{
            menu_frame.show(ui,|ui|{
                ui.set_width((screen.width()-52.).clamp(150., max_width));
                ui.set_max_height((screen.height()-48.).max(100.));
                menu_style(ui);
                egui::ScrollArea::vertical().id_salt("menu-body").max_height((screen.height()-48.).max(100.)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y=6.;
                match self.menu{
                    Menu::Title=>{},
                    Menu::New=>self.create_world_menu(ui,ctx),
                    Menu::Load=>{
                        ui.heading("Saved worlds");
                        if self.available.is_empty(){ui.label("No 3D worlds saved yet.");}
                        let mut selected=None;
                        for(path,label) in &self.available{if action(ui,label){selected=Some(path.clone());}}
                        if let Some(path)=selected{self.enter(ctx,Slot::open(path));}
                        if action(ui,"Back"){self.menu=Menu::Title;}
                    }
                    Menu::Fallen=>{
                        ui.heading("This Hardcore world has ended");
                        if self.confirm_delete {
                            ui.label("Permanently delete this world and its saved dimensions?");
                            if action(ui,"Delete permanently") && let Some(slot)=&self.slot {
                                match slot.delete_fallen(&self.root) {
                                    Ok(())=>{self.slot=None;self.menu=Menu::Title;self.confirm_delete=false;self.dirty=false;},
                                    Err(e)=>self.error=e.to_string()
                                }
                            }
                            if action(ui,"Cancel"){self.confirm_delete=false;}
                        } else {
                            if action(ui,"Achievements and statistics"){self.journal_open=true;}
                            if action(ui,"Return to title"){self.slot=None;self.dirty=false;self.menu=Menu::Title;}
                            if action(ui,"Delete world…"){self.confirm_delete=true;}
                        }
                    }
                    Menu::Paused=>{
                        ui.heading(if self.online.playing {"Multiplayer menu"} else {"Game paused"});
                        if !self.leave_after_save && primary(ui,"Resume"){self.menu=Menu::Play;self.capture(ctx,true);}
                        if action(ui,"Achievements and statistics"){self.journal_open=true;}
                        if action(ui,"Settings"){self.settings_open=true;}
                        ui.separator();
                        if self.online.playing {
                            if action(ui,"Leave game"){self.leave_network(ctx);self.online.open=false;self.menu=Menu::Title;}
                        } else if !self.leave_after_save && action(ui,"Save and return to title"){self.leave_after_save=true;self.save();}
                    }
                    Menu::Play | Menu::Multiplayer=>{}
                }
                if !self.error.is_empty(){ui.colored_label(Color32::LIGHT_RED,&self.error);}
                });
            });
        });
    }

    fn home(&mut self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        let width = (screen.width() - 32.)
            .clamp(155., 608.)
            .min((screen.height() * 0.94).max(245.));
        let compact = screen.height() < 480.;
        egui::Area::new("home".into())
            .anchor(
                egui::Align2::CENTER_CENTER,
                egui::vec2(0., -screen.height() * 0.035),
            )
            .movable(false)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.set_max_height((screen.height() * 0.88).max(110.));
                menu_style(ui);
                egui::ScrollArea::vertical()
                    .max_height((screen.height() * 0.88).max(110.))
                    .show(ui, |ui| {
                        ui.vertical_centered(crate::wordmark::show);
                        ui.add_space(if compact {
                            12.
                        } else {
                            (screen.height() * 0.085).min(90.)
                        });
                        ui.vertical_centered(|ui| self.home_actions(ui, width, compact));
                    });
            });
        if !compact {
            let p = ctx.layer_painter(egui::LayerId::background());
            p.text(
                screen.left_bottom() + egui::vec2(18., -15.),
                egui::Align2::LEFT_BOTTOM,
                concat!("RustCraft  ", env!("CARGO_PKG_VERSION")),
                egui::FontId::monospace(13.),
                Color32::from_gray(203),
            );
            p.text(
                screen.right_bottom() - egui::vec2(18., 15.),
                egui::Align2::RIGHT_BOTTOM,
                "Copper Lake",
                egui::FontId::monospace(13.),
                Color32::from_rgb(244, 205, 155),
            );
        }
    }
    fn home_actions(&mut self, ui: &mut egui::Ui, width: f32, compact: bool) {
        ui.set_width(width.min(356.));
        ui.spacing_mut().item_spacing = egui::vec2(8., if compact { 4. } else { 8. });
        if title_button(ui, "New game", true) {
            self.menu = Menu::New;
            self.error.clear();
        }
        if title_button(ui, "Load world", false) {
            match slots::list(&self.root) {
                Ok(v) => {
                    self.available = v;
                    self.menu = Menu::Load;
                    self.error.clear();
                }
                Err(e) => self.error = e.to_string(),
            }
        }
        ui.columns(2, |cols| {
            if title_button(&mut cols[0], "Host game", false) {
                self.online.show(crate::online::Mode::Host);
                self.menu = Menu::Multiplayer;
            }
            if title_button(&mut cols[1], "Join game", false) {
                self.online.show(crate::online::Mode::Join);
                self.menu = Menu::Multiplayer;
            }
        });
        if title_button(ui, "Character", false) {
            self.wardrobe.show(&self.root);
        }
        ui.add_space(if compact { 0. } else { 7. });
        ui.columns(2, |cols| {
            if title_button(&mut cols[0], "Settings", false) {
                self.settings_open = true;
            }
            if title_button(&mut cols[1], "Quit", false) {
                cols[1]
                    .ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        if !self.error.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &self.error);
        }
        for dir in &self.islands {
            ui.label(format!("2D island saves\n{}", dir.display()));
            ui.hyperlink_to(
                "Open archived island player",
                "https://github.com/Breadstick-Labs/RustCraft/releases/tag/v0.1.0-native-preview.1",
            );
        }
    }
    fn create_world_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Create world");
        ui.add_space(4.);
        let name = ui.label("World name");
        ui.add(
            egui::TextEdit::singleline(&mut self.name)
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::symmetric(9, 6)),
        )
        .labelled_by(name.id);
        let seed = ui.label("Seed (optional)");
        ui.add(
            egui::TextEdit::singleline(&mut self.seed)
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::symmetric(9, 6))
                .hint_text(
                    egui::RichText::new("Random if left blank")
                        .color(Color32::from_rgb(180, 193, 181)),
                ),
        )
        .labelled_by(seed.id);
        ui.label("Game mode");
        mode_select(ui, &mut self.mode, &mut self.structures, true);
        ui.separator();
        ui.columns(2, |columns| {
            if action(&mut columns[0], "Back") {
                self.menu = Menu::Title;
            }
            if primary(&mut columns[1], "Generate world") {
                self.create(ctx);
            }
        });
    }
}

fn configure_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut(|style| {
        style.spacing.button_padding = egui::vec2(14., 9.);
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(48, 63, 52);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(75, 96, 69);
    });
}

#[test]
fn system_light_appearance_preserves_dark_game_theme() {
    let ctx = egui::Context::default();
    configure_theme(&ctx);
    let input = egui::RawInput {
        system_theme: Some(egui::Theme::Light),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| assert!(ctx.style().visuals.dark_mode));
}

pub(crate) fn menu_frame() -> egui::Frame {
    egui::Frame::new()
        .inner_margin(16)
        .fill(Color32::from_rgb(31, 32, 48))
        .stroke(egui::Stroke::new(2_f32, Color32::from_rgb(165, 113, 80)))
}
pub(crate) fn menu_style(ui: &mut egui::Ui) {
    let compact = ui.ctx().screen_rect().height() < 520.;
    let style = ui.style_mut();
    if compact {
        style.spacing.button_padding = egui::vec2(8., 5.);
    }
    for (kind, size) in [
        (egui::TextStyle::Body, 17.),
        (egui::TextStyle::Button, 17.),
        (egui::TextStyle::Heading, if compact { 22. } else { 28. }),
    ] {
        style
            .text_styles
            .insert(kind, egui::FontId::proportional(size));
    }
    let widgets = &mut style.visuals.widgets;
    widgets.inactive.weak_bg_fill = Color32::from_rgb(54, 55, 77);
    widgets.hovered.weak_bg_fill = Color32::from_rgb(88, 78, 94);
    widgets.hovered.bg_stroke = egui::Stroke::new(1_f32, Color32::from_rgb(255, 211, 136));
    widgets.active.weak_bg_fill = Color32::from_rgb(115, 69, 59);
    for widget in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
    ] {
        widget.corner_radius = egui::CornerRadius::ZERO;
    }
    style.visuals.override_text_color = Some(Color32::from_rgb(255, 241, 216));
    style.visuals.extreme_bg_color = Color32::from_rgb(21, 22, 34);
    style.visuals.widgets.inactive.bg_stroke =
        egui::Stroke::new(1_f32, Color32::from_rgb(97, 89, 104));
    style.visuals.selection.bg_fill = Color32::from_rgb(139, 68, 45);
    style.visuals.selection.stroke = egui::Stroke::new(1_f32, Color32::from_rgb(255, 211, 136));
}
#[derive(Default)]
struct RepeatPlacement(Option<(usize, Instant)>);
impl RepeatPlacement {
    fn repeat(&mut self, now: Instant, slot: usize, pressed: bool, held: bool) -> bool {
        if !held {
            self.0 = None;
            return false;
        }
        if pressed {
            self.0 = Some((slot, now));
            return false;
        }
        let Some((original, last)) = self.0 else {
            return false;
        };
        if original != slot {
            self.0 = None;
            return false;
        }
        if now.duration_since(last) < Duration::from_millis(200) {
            return false;
        }
        self.0 = Some((slot, now));
        true
    }
}
#[test]
fn placement_is_edge_armed_and_does_not_burst_after_stall() {
    let mut r = RepeatPlacement::default();
    let t = Instant::now();
    let at = |ms| t + Duration::from_millis(ms);
    assert!(!r.repeat(t, 2, false, true));
    assert!(!r.repeat(t, 2, true, true));
    assert!(!r.repeat(at(199), 2, false, true));
    assert!(r.repeat(at(200), 2, false, true));
    assert!(r.repeat(at(900), 2, false, true));
    assert!(!r.repeat(at(901), 2, false, true));
    assert!(!r.repeat(at(1200), 3, false, true));
    assert!(!r.repeat(at(1500), 2, false, true));
}
fn wheel_slot(slot: usize, remainder: &mut f32, lines: f32) -> Option<usize> {
    *remainder += lines;
    let steps = remainder.trunc();
    *remainder -= steps;
    (steps != 0.).then(|| (slot as i32 - (steps % 9.) as i32).rem_euclid(9) as usize)
}

#[cfg(test)]
#[test]
fn wheel_wraps_and_accumulates_trackpad_motion() {
    let mut remainder = 0.;
    assert_eq!(wheel_slot(0, &mut remainder, 0.75), None);
    assert_eq!(wheel_slot(0, &mut remainder, 0.25), Some(8));
    assert_eq!(wheel_slot(8, &mut remainder, -2.), Some(1));
}

fn title_button(ui: &mut egui::Ui, label: &str, main: bool) -> bool {
    let response = ui.add_sized(
        [
            ui.available_width(),
            if ui.ctx().screen_rect().height() < 480. {
                32.
            } else {
                44.
            },
        ],
        egui::Button::new(
            egui::RichText::new(label)
                .strong()
                .color(Color32::from_rgb(255, 245, 220)),
        )
        .corner_radius(0)
        .fill(if main {
            Color32::from_rgb(153, 71, 43)
        } else {
            Color32::from_rgb(42, 44, 62)
        })
        .stroke((2., Color32::from_rgb(23, 21, 34))),
    );
    let r = response.rect.shrink(2.);
    let p = ui.painter();
    let active = response.hovered() || response.has_focus();
    if active {
        p.rect_filled(
            r,
            0.,
            Color32::from_white_alpha(if response.is_pointer_button_down_on() {
                12
            } else {
                32
            }),
        );
        p.rect_stroke(
            response.rect.expand(1.),
            0.,
            (2., Color32::from_rgb(255, 218, 140)),
            egui::StrokeKind::Outside,
        );
    }

    p.line_segment(
        [
            r.left_top() + egui::vec2(0., 1.),
            r.right_top() + egui::vec2(0., 1.),
        ],
        (2., Color32::from_white_alpha(69)),
    );
    p.line_segment(
        [
            r.left_bottom() - egui::vec2(0., 2.),
            r.right_bottom() - egui::vec2(0., 2.),
        ],
        (4., Color32::from_black_alpha(69)),
    );
    response.clicked()
}
fn panel() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(20, 32, 29, 235))
        .inner_margin(16)
        .corner_radius(4)
}
pub(super) fn primary(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add_sized(
        [ui.available_width(), 36.],
        egui::Button::new(egui::RichText::new(label).strong().color(Color32::WHITE))
            .fill(Color32::from_rgb(153, 71, 43)),
    )
    .clicked()
}
fn action(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add_sized([ui.available_width(), 36.], egui::Button::new(label))
        .clicked()
}
impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // Enlarged text needs to follow window resizes, even after leaving Settings.
        if self.prefs.gui_scale > 1. || self.settings_open {
            self.prefs.apply_scale(ctx, self.settings_open);
        }
        if !self.settings_open
            && !self.journal_open
            && matches!(self.menu, Menu::Paused | Menu::New | Menu::Load)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            if matches!(self.menu, Menu::Paused) {
                if !self.leave_after_save {
                    self.menu = Menu::Play;
                    self.capture(ctx, true);
                }
            } else {
                self.menu = Menu::Title;
                self.error.clear();
            }
        }
        self.special_keys(ctx);
        if self
            .peer_probe
            .as_ref()
            .is_some_and(|p| p.join("stop").is_file())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.network_updates(ctx);
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32();
        self.last = now;
        self.poll_save(ctx);
        if let Some(benchmark) = &self.benchmark {
            if self.benchmark_done.is_none() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            let drawn = benchmark
                .drawn
                .swap(0, std::sync::atomic::Ordering::Relaxed);
            if drawn == 0 {
                if benchmark.render_stalled() {
                    let _ = self
                        .benchmark_done
                        .take()
                        .unwrap()
                        .send(Err(std::io::Error::other(
                            "No terrain draw callback in the last 30 seconds",
                        )));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    self.backdrop(ctx);
                    ctx.request_repaint();
                }
                return;
            }
            // Include GPU submission completion in each measured frame interval.
            self.renderer.device.poll(wgpu::Maintain::Wait);
            let flight = benchmark.flight;
            let movement = benchmark.flight_input();
            let start = Instant::now();
            self.elapsed += dt.min(0.1);
            let mut steps = 0;
            while self.elapsed >= 1. / 60. {
                if flight {
                    self.previous_flight_feet = Some(self.player.feet);
                    self.player
                        .fly(&mut self.world, Vec2::Y * movement, 0., 1. / 60.);
                    self.tick = self.tick.wrapping_add(1);
                    if self.tick.is_multiple_of(3) {
                        self.advance_survival(ctx, movement != 0.);
                    }
                } else {
                    self.player
                        .step(&mut self.world, Vec2::ZERO, false, 1. / 60.);
                }
                self.elapsed -= 1. / 60.;
                steps += 1;
            }
            let sim = if steps > 0 {
                start.elapsed() / steps
            } else {
                Duration::ZERO
            };
            let actual = ctx.screen_rect().size() * ctx.pixels_per_point();
            let size = [actual.x.round() as u32, actual.y.round() as u32];
            if size != [1920, 1080] {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                    egui::vec2(1920., 1080.) / ctx.pixels_per_point(),
                ));
            }
            match self
                .benchmark
                .as_mut()
                .unwrap()
                .step(size, self.scene.metrics, sim, drawn - 1)
            {
                Ok(Some(pose)) => {
                    if !flight {
                        self.player.feet = crate::benchmark::FLIGHT_ORIGIN;
                        self.player.feet[0] = pose.x;
                    }
                    self.player.yaw = pose.yaw;
                    self.player.pitch = -0.40;
                    if let Some(place) = pose.edit {
                        let y = crate::benchmark::FLIGHT_ORIGIN[1] as i32 - 2;
                        self.world
                            .set(15, y, 8, if place { Block::Stone } else { Block::Air });
                        self.scene.invalidate(15, 8);
                    }
                }
                Ok(None) => {
                    if let Some(done) = self.benchmark_done.take() {
                        let _ = done.send(Ok(()));
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                Err(e) => {
                    if let Some(done) = self.benchmark_done.take() {
                        let _ = done.send(Err(e));
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
            }
        } else if matches!(self.menu, Menu::Play) {
            self.play(ctx, dt);
        }
        self.backdrop(ctx);
        if matches!(self.menu, Menu::Play) && self.benchmark.is_none() && self.smoke.is_none() {
            self.audio.dig(
                self.mine_held && self.explorer.progress > 0.,
                self.prefs.sound,
            );
            self.audio.update(
                self.player.feet,
                &self.explorer,
                self.prefs.sound,
                self.prefs.music,
            );
        } else {
            self.audio.pause();
        }
        let home = matches!(
            self.menu,
            Menu::Title | Menu::New | Menu::Load | Menu::Multiplayer
        );
        self.audio.title(if home && self.smoke.is_none() {
            self.prefs.music
        } else {
            0.
        });
        let screen_before = (
            std::mem::discriminant(&self.menu),
            self.settings_open,
            self.wardrobe.open,
        );
        self.controls(ctx);
        if home
            && self.smoke.is_none()
            && screen_before
                != (
                    std::mem::discriminant(&self.menu),
                    self.settings_open,
                    self.wardrobe.open,
                )
        {
            self.audio.click(self.prefs.sound);
        }
        if ctx.input(|i| i.key_pressed(Key::F3)) {
            self.debug_overlay = !self.debug_overlay;
        }
        if self.debug_overlay && matches!(self.menu, Menu::Play) {
            egui::Area::new("frame-times".into())
                .anchor(egui::Align2::LEFT_TOP, [12., 10.])
                .show(ctx, |ui| {
                    let m = self.scene.metrics;
                    let display = ctx.screen_rect().size() * ctx.pixels_per_point();
                    let [w, h] = crate::resolution::pixels(
                        [display.x.round() as u32, display.y.round() as u32],
                        self.prefs.world_resolution,
                    );
                    panel().show(ui, |ui| {
                        ui.monospace(format!(
                            "{:.1} ms | {w}×{h} | {} jobs\n{} columns | {} meshes | {:.1} MiB",
                            dt * 1000.,
                            m.jobs,
                            m.columns,
                            m.meshes,
                            m.mesh_bytes as f32 / 1048576.
                        ))
                    });
                });
        }
        if let Some(smoke) = &mut self.smoke
            && smoke.frame(
                ctx,
                self.slot.as_ref().map(|_| self.tick),
                self.scene.metrics.meshes >= (2 * self.prefs.view_chunks + 1).pow(2) as usize,
            )
        {
            self.preview_world(ctx);
        }
        if home && self.smoke.is_none() {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            ctx.request_repaint();
        }
    }
    fn on_exit(&mut self) {
        self.finish_save();
        self.save();
        if !self.finish_save() {
            eprintln!("{}", self.error);
        }
    }
}
