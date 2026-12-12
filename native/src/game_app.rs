//! Desktop lifecycle and frame order. The local simulation and network
//! connection both submit their state through the same view and HUD.

mod appearance;
mod benchmark;
mod chat;
mod hud;
mod input;
mod journal;
mod living;
mod menus;
mod network;
mod play;
mod previews;
mod session;
mod shortcuts;
mod theme;
mod view;
mod weapon;
mod weather;

pub(crate) use menus::mode_select;
pub(crate) use theme::{menu_frame, menu_style, primary};

use crate::{
    controller::Player,
    preview::WindowSmoke,
    scene::Scene,
    slots::{self, Slot},
};
use eframe::{egui, egui_wgpu::RenderState};
use rustcraft_survival::life::{Explorer, Life};
use rustcraft_voxel::{World, seed_from_text};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Title,
    Multiplayer,
    New,
    Load,
    Play,
    Paused,
    Fallen,
}

impl Menu {
    fn is_home(self) -> bool {
        matches!(
            self,
            Self::Title | Self::New | Self::Load | Self::Multiplayer
        )
    }
}

pub struct Desktop {
    root: PathBuf,
    prefs: crate::preferences::Preferences,
    wardrobe: crate::skin::Wardrobe,
    palette: crate::survival_ui::Palette,
    settings_open: bool,
    menu: Menu,
    new_world: session::NewWorld,
    available: Vec<(PathBuf, String)>,
    islands: Vec<PathBuf>,
    confirm_delete: bool,
    journal: journal::Journal,
    feedback: Option<(Instant, String)>,
    error: String,

    world: World,
    slot: Option<Slot>,
    saves: session::Saves,
    player: Player,
    life: Life,
    explorer: Explorer,
    input: input::PlayInput,
    encounter: rustcraft_survival::encounter::View,
    furnishings: rustcraft_survival::furnishings::Furnishings,
    inscription: crate::field_art::Inscription,
    tick: u32,
    elapsed: f32,
    last: Instant,
    previous_flight_feet: Option<[f32; 3]>,

    online: crate::online::Online,
    chat: chat::Chat,
    remote: network::RemoteView,

    renderer: RenderState,
    scene: Scene,
    lake: crate::lake::Lake,
    view_mode: view::ViewMode,
    hide_hud: bool,
    debug_overlay: bool,
    audio: crate::audio::Audio,
    chime: crate::chime::Chime,

    smoke: Option<WindowSmoke>,
    peer_probe: Option<PathBuf>,
    benchmark: Option<crate::benchmark::Benchmark>,
    benchmark_done: Option<std::sync::mpsc::Sender<std::io::Result<()>>>,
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

        let (wardrobe, error) =
            appearance::install(&cc.egui_ctx, &root, &mut prefs, &renderer, smoke);
        let mut online = crate::online::Online::new(&root);
        if !prefs.skin.is_empty() {
            online.skin = wardrobe.pixels.as_raw().clone();
        }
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

        let mut explorer = Explorer::default();
        if flight {
            explorer.mode = rustcraft_survival::progress::Mode::Creative;
            explorer.flying = true;
        }
        theme::configure_theme(&cc.egui_ctx);
        prefs.apply_scale(&cc.egui_ctx, false);
        Self {
            islands: slots::islands(&root),
            root,
            prefs,
            wardrobe,
            palette: Default::default(),
            settings_open: false,
            menu: if benchmark.is_some() {
                Menu::Play
            } else {
                Menu::Title
            },
            new_world: Default::default(),
            available: Vec::new(),
            confirm_delete: false,
            journal: Default::default(),
            feedback: None,
            error,

            world: World::new(seed),
            slot: None,
            saves: Default::default(),
            player,
            life: Default::default(),
            explorer,
            input: Default::default(),
            encounter: Default::default(),
            furnishings: Default::default(),
            inscription: Default::default(),
            tick: 0,
            elapsed: 0.,
            last: Instant::now(),
            previous_flight_feet: None,

            online,
            chat: Default::default(),
            remote: Default::default(),

            renderer,
            scene: Scene::default(),
            lake: Default::default(),
            view_mode: Default::default(),
            hide_hud: false,
            debug_overlay: false,
            audio: Default::default(),
            chime: Default::default(),

            smoke: smoke.then(WindowSmoke::new),
            peer_probe: None,
            benchmark,
            benchmark_done,
        }
    }

    fn update_audio(&mut self, home: bool) {
        if matches!(self.menu, Menu::Play) && self.benchmark.is_none() && self.smoke.is_none() {
            self.audio.dig(
                self.input.mine_held && self.explorer.progress > 0.,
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
        self.audio.title(if home && self.smoke.is_none() {
            self.prefs.music
        } else {
            0.
        });
    }

    fn screen(&self) -> (Menu, bool, bool) {
        (self.menu, self.settings_open, self.wardrobe.open)
    }
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // Enlarged text needs to follow window resizes, even after leaving Settings.
        if self.prefs.gui_scale > 1. || self.settings_open {
            self.prefs.apply_scale(ctx, self.settings_open);
        }

        self.menu_escape(ctx);
        self.special_keys(ctx);
        self.network_updates(ctx);
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32();
        self.last = now;
        self.poll_save(ctx);

        if self.benchmark.is_some() {
            if !self.benchmark_frame(ctx, dt) {
                return;
            }
        } else if self.menu == Menu::Play {
            self.play(ctx, dt);
        }

        self.backdrop(ctx);
        let home = self.menu.is_home();
        self.update_audio(home);
        let screen_before = self.screen();
        self.controls(ctx);
        if home && self.smoke.is_none() && screen_before != self.screen() {
            self.audio.click(self.prefs.sound);
        }
        self.debug_hud(ctx, dt);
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
