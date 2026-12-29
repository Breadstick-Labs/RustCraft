//! Desktop lifecycle and frame order. The local simulation and network
//! connection both submit their state through the same view and HUD.
use web_time::{Duration, Instant};

mod activity;
mod appearance;
mod benchmark;
mod books;
mod chat;
mod chests;
mod embedded;
#[cfg(not(target_arch = "wasm32"))]
mod files;
pub(crate) mod gamepad;
mod horses;
mod hud;
mod input;
mod journal;
mod living;
mod menus;
mod network;
#[cfg(not(target_arch = "wasm32"))]
mod pacing;
pub(crate) mod pad_ui;
mod play;
mod previews;
mod session;
#[cfg(not(target_arch = "wasm32"))]
mod sharing;
mod shortcuts;
pub(crate) mod theme;
pub(crate) mod tooltip;
#[cfg(not(target_arch = "wasm32"))]
mod trace;
#[cfg(feature = "interaction-trace")]
mod trial;
mod view;
#[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
mod walkthrough;
mod weather;
mod world_tools;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use menus::mode_select;
pub(crate) use theme::{
    GOLD, HINT, control_edges, dialog, heading, menu_frame, menu_style, primary, slot_well,
};

use crate::{
    controller::Player,
    preview::WindowSmoke,
    scene::Scene,
    slots::{self, Slot},
};
use eframe::{egui, egui_wgpu::RenderState};
use rustcraft_survival::life::{Explorer, Life};
use rustcraft_voxel::World;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Menu {
    Title,
    Multiplayer,
    New,
    Load,
    Loading,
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
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) updates: crate::updates::Updates,
    root: PathBuf,
    #[cfg(not(target_arch = "wasm32"))]
    pacer: pacing::Pacer,
    #[cfg(not(target_arch = "wasm32"))]
    trace: Option<trace::Trace>,
    prefs: crate::preferences::Preferences,
    wardrobe: crate::skin::Wardrobe,
    #[cfg(not(target_arch = "wasm32"))]
    refresh: crate::textures::Refresh<appearance::Ready>,
    palette: crate::survival_ui::Palette,
    settings_open: bool,
    menu: Menu,
    new_world: session::NewWorld,
    available: Vec<(PathBuf, slots::WorldSummary)>,
    #[cfg(not(target_arch = "wasm32"))]
    folder: Option<PathBuf>,
    #[cfg(not(target_arch = "wasm32"))]
    save_as: Option<files::SaveAs>,
    rename: Option<(usize, String)>,
    tools: world_tools::Tools,
    confirm_delete: bool,
    journal: journal::Journal,
    feedback: Option<(Instant, String)>,
    error: String,

    world: World,
    slot: Option<Slot>,
    embedded: Option<Box<rustcraft_net::Embedded>>,
    #[cfg(not(target_arch = "wasm32"))]
    invite: Option<sharing::Invite>,
    saves: session::Saves,
    player: Player,
    life: Life,
    // The last published bodies drive both presentation and HUD picking.
    // A guest never turns server views into local simulation residents.
    subjects: Vec<rustcraft_survival::life::ActorView>,
    explorer: Explorer,
    input: input::PlayInput,
    controller: gamepad::Controller,
    equip: crate::held::Equip,
    water_vision: view::WaterVision,
    encounter: rustcraft_survival::encounter::View,
    furnishings: rustcraft_survival::furnishings::Furnishings,
    book: Option<books::Book>,
    inscription: crate::field_art::Inscription,
    tick: u32,
    elapsed: f32,
    last: Instant,
    previous_feet: Option<[f32; 3]>,
    preview_feet: Option<[f32; 3]>,
    stride: view::Stride,
    fov: view::FovEffect,

    online: crate::online::Online,
    chat: chat::Chat,
    remote: network::RemoteView,
    lids: chests::Lids,

    renderer: RenderState,
    scene: Scene,
    world_scale: crate::resolution::auto::Adaptive,
    lake: Option<crate::lake::Lake>,
    view_mode: view::ViewMode,
    boat_look: view::BoatLook,
    hide_hud: bool,
    debug_overlay: bool,
    frame_stats: hud::FrameStats,
    audio: crate::audio::Audio,
    chime: crate::chime::Chime,

    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    walkthrough: Option<walkthrough::Walkthrough>,
    smoke: Option<WindowSmoke>,
    peer_probe: Option<PathBuf>,
    #[cfg(feature = "interaction-trace")]
    trial: trial::Trial,
    benchmark: Option<crate::benchmark::Benchmark>,
    benchmark_done: Option<std::sync::mpsc::Sender<std::io::Result<()>>>,
}

impl Desktop {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        root: PathBuf,
        mut prefs: crate::preferences::Preferences,
        smoke: bool,
        benchmark: Option<crate::benchmark::Request>,
        benchmark_done: Option<std::sync::mpsc::Sender<std::io::Result<()>>>,
    ) -> Self {
        #[cfg(feature = "interaction-trace")]
        crate::interaction::begin();
        let renderer = cc
            .wgpu_render_state
            .as_ref()
            .expect("wgpu renderer")
            .clone();

        #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
        let walkthrough = smoke.then(walkthrough::Walkthrough::new).flatten();
        let (wardrobe, error) =
            appearance::install(&cc.egui_ctx, &root, &mut prefs, &renderer, smoke);
        let mut online = crate::online::Online::new(&root);
        if !prefs.skin.is_empty() {
            online.skin = wardrobe.pixels.as_raw().clone();
        }
        #[cfg(not(target_arch = "wasm32"))]
        let trace = trace::Trace::from_env(&renderer);
        let mut benchmark = benchmark.map(|request| {
            crate::benchmark::Benchmark::new(
                request.path,
                request.route,
                request.presentation,
                &renderer.adapter.get_info(),
            )
        });
        if let Some(bench) = &mut benchmark {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(trace) = &trace {
                bench.drawn = trace.receipt.clone();
            }
            prefs.view_chunks = bench.radius;
            prefs.world_resolution = bench.resolution;
        } else if smoke && let Ok(percent) = std::env::var("RUSTCRAFT_PREVIEW_SCALE") {
            prefs.world_resolution = crate::resolution::valid(percent.parse().unwrap_or(100));
        }
        let mut world = if benchmark.is_some() {
            World::new(crate::benchmark::SEED)
        } else {
            crate::lake::world()
        };
        let mut player = Player::new(world.seed());
        let flight = benchmark.as_ref().is_some_and(|b| b.route.flies());
        if benchmark
            .as_ref()
            .is_some_and(|b| b.route == crate::benchmark::Route::Walk)
        {
            crate::benchmark::trail(&mut world, player.feet[1] as i32);
            player.feet = [4.5, player.feet[1], 8.5];
        } else if let Some(benchmark) = &benchmark {
            player.feet = benchmark.route.origin();
            if benchmark.route == crate::benchmark::Route::Cave {
                crate::benchmark::chamber(&mut world);
            }
        } else {
            player.feet[1] += 8.;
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
            #[cfg(not(target_arch = "wasm32"))]
            updates: Default::default(),
            root,
            prefs,
            wardrobe,
            #[cfg(not(target_arch = "wasm32"))]
            refresh: Default::default(),
            palette: Default::default(),
            settings_open: false,
            menu: if benchmark.is_some() {
                Menu::Play
            } else {
                Menu::Title
            },
            new_world: Default::default(),
            available: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            folder: None,
            #[cfg(not(target_arch = "wasm32"))]
            save_as: None,
            rename: None,
            tools: Default::default(),
            confirm_delete: false,
            journal: Default::default(),
            feedback: None,
            error,

            world,
            slot: None,
            embedded: None,
            #[cfg(not(target_arch = "wasm32"))]
            invite: None,
            saves: Default::default(),
            player,
            life: Default::default(),
            subjects: Vec::new(),
            explorer,
            input: Default::default(),
            controller: Default::default(),
            equip: Default::default(),
            water_vision: Default::default(),
            encounter: Default::default(),
            furnishings: Default::default(),
            book: None,
            inscription: Default::default(),
            tick: 0,
            elapsed: 0.,
            last: Instant::now(),
            previous_feet: None,
            preview_feet: None,
            stride: Default::default(),
            fov: Default::default(),

            online,
            chat: Default::default(),
            remote: Default::default(),
            lids: Default::default(),

            renderer,
            scene: Scene::default(),
            world_scale: Default::default(),
            lake: benchmark.is_none().then(crate::lake::Lake::default),
            view_mode: Default::default(),
            boat_look: Default::default(),
            hide_hud: false,
            debug_overlay: false,
            frame_stats: Default::default(),
            audio: Default::default(),
            chime: Default::default(),

            #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
            walkthrough,
            smoke: smoke.then(WindowSmoke::new),
            peer_probe: None,
            #[cfg(feature = "interaction-trace")]
            trial: Default::default(),
            benchmark,
            benchmark_done,
            #[cfg(not(target_arch = "wasm32"))]
            pacer: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            trace,
        }
    }

    fn gameplay_audio(&self) -> bool {
        matches!(self.menu, Menu::Play) && self.benchmark.is_none() && self.smoke.is_none()
    }

    fn footsteps(&mut self, ticks: u64) {
        if self.gameplay_audio() {
            self.audio.footsteps(
                &mut self.world,
                self.player.feet,
                &self.explorer,
                self.prefs.sound,
                ticks,
            );
        }
    }

    fn update_audio(&mut self, home: bool) {
        if self.gameplay_audio() {
            self.audio
                .update(&self.explorer, self.prefs.sound, self.prefs.music);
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
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
        if let Some(walk) = &mut self.walkthrough {
            walk.input(input);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let batch = self.trace.as_ref().map(|_| Instant::now());
        #[cfg(not(target_arch = "wasm32"))]
        self.pacer
            .begin(if self.menu == Menu::Play && self.smoke.is_none() {
                self.prefs.frame_limit
            } else {
                0
            });
        #[cfg(not(target_arch = "wasm32"))]
        if let (Some(trace), Some(batch)) = (&mut self.trace, batch) {
            trace.begin(batch, self.menu, input);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.menu == Menu::Play
            && !self.chat.open
            && self.book.is_none()
            && !input::locked(&self.explorer)
        {
            self.input.play_keys(&mut input.events);
        }
        self.controller_input(ctx, input);
        #[cfg(feature = "interaction-trace")]
        self.trial_input(ctx, input);
        #[cfg(target_arch = "wasm32")]
        {
            // A touch hold must span a rendered frame past the threshold.
            // Leave extra margin on phones when drawing the world behind a pack.
            let inventory = !matches!(
                self.explorer.station,
                rustcraft_survival::life::Station::Closed
            );
            ctx.options_mut(|o| {
                o.input_options.max_click_duration = if inventory && crate::web::touch_mode() {
                    0.4
                } else {
                    0.8 // egui's normal desktop and menu threshold
                };
            });
            self.input.touch.clear();
            crate::web::touch_input(input, |action, pressed| {
                if action != crate::preferences::Binding::Eat {
                    self.input.touch.push((action, pressed));
                } else if self.menu == Menu::Play {
                    self.input
                        .touch_meal(&self.explorer, self.player.slot, pressed);
                }
            });
        }
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // Refit the interface on rotation, including after closing Settings.
        if cfg!(target_arch = "wasm32") || self.prefs.gui_scale > 1. || self.settings_open {
            self.prefs.apply_scale(ctx, self.settings_open);
        }

        // A release outside the focused window or canvas may never reach
        // egui. Otherwise the next real press is marked as an auto-repeat.
        ctx.input_mut(|i| {
            if input::lost_focus(i) {
                i.keys_down.clear();
            }
        });

        // A resume or an online station close can be applied before play().
        // The UI still owns every event delivered with that transition.
        let reading = self.book.is_some();
        let was_playing = self.menu == Menu::Play && !reading && !input::locked(&self.explorer);
        self.menu_escape(ctx);
        self.special_keys(ctx);
        self.network_updates(ctx);
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32();
        self.last = now;
        let auto = self.prefs.automatic_world_resolution
            && self.smoke.is_none()
            && self.benchmark.is_none();
        #[cfg(not(target_arch = "wasm32"))]
        let auto = auto && (self.prefs.frame_limit == 0 || self.prefs.frame_limit >= 60);
        #[cfg(target_arch = "wasm32")]
        let dense_touch = auto
            && crate::web::mobile_layout()
            && ctx.native_pixels_per_point().unwrap_or(1.) >= 2.;
        #[cfg(not(target_arch = "wasm32"))]
        let dense_touch = false;
        let size = if auto {
            let display = ctx.screen_rect().size() * ctx.pixels_per_point();
            [display.x.round() as u32, display.y.round() as u32]
        } else {
            [0, 0]
        };
        self.world_scale.update(
            size,
            auto,
            self.prefs.world_resolution,
            dense_touch,
            dt,
            was_playing
                && self.menu == Menu::Play
                && self.scene.metrics.jobs == 0
                && self.scene.metrics.uploads == 0
                && self.scene.metrics.meshes > 0,
        );
        self.poll_save(ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.sharing_frame(ctx, dt);
        #[cfg(target_arch = "wasm32")]
        if crate::web::take_suspension() && self.menu == Menu::Play && self.embedded.is_some() {
            self.pause(ctx);
            self.save();
        }

        #[cfg(not(target_arch = "wasm32"))]
        let play_start = self.trace.as_ref().map(|_| Instant::now());
        self.fov.sprinting = false;
        if self.benchmark.is_some() {
            if !self.benchmark_frame(ctx, dt) {
                #[cfg(not(target_arch = "wasm32"))]
                if let (Some(trace), Some(start)) = (&mut self.trace, play_start) {
                    trace.play(start, "waiting_for_draw");
                    trace.end_update();
                }
                return;
            }
        } else if self.menu == Menu::Play
            && (was_playing || self.book.is_some() || input::locked(&self.explorer))
        {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(trace) = &mut self.trace {
                trace.control();
            }
            self.play(ctx, dt);
        }

        // Drain inbound frames before play, then send this draw's controls.
        // Keep the connection ticking while menus own the input, too.
        #[cfg(target_arch = "wasm32")]
        if let Some(update) = self.online.transmit() {
            self.apply_network_update(ctx, update, false);
        }

        #[cfg(not(target_arch = "wasm32"))]
        if let (Some(trace), Some(start)) = (&mut self.trace, play_start) {
            trace.play(start, self.benchmark.as_ref().map_or("play", |b| b.stage()));
        }

        // A dimension transition can clear a book in reset_scene, before
        // the HUD has a chance to close it and release its queued actions.
        if reading && self.book.is_none() && self.menu == Menu::Play {
            self.input.reset_commands();
            self.capture(ctx, !input::locked(&self.explorer));
        }

        self.fov.advance(self.explorer.flying, dt);
        let target = self.backdrop(ctx);
        let home = self.menu.is_home();
        self.update_audio(home);
        let screen_before = self.screen();
        self.brief_messages(ctx);
        tooltip::set_advanced(ctx, self.prefs.advanced_tooltips);
        self.controls(ctx, target);
        self.controller_hud(ctx);
        #[cfg(feature = "interaction-trace")]
        if self.online.playing {
            crate::interaction::mark(
                "ui",
                u64::from(matches!(
                    self.explorer.station,
                    rustcraft_survival::life::Station::Pack
                )),
                0,
            );
        }
        // A second layout pass must not repeat a slot change or a tap.
        self.input.pad.pressed = 0;
        self.input.pad.released = 0;
        if home && self.smoke.is_none() && screen_before != self.screen() {
            self.audio.click(self.prefs.sound);
        }
        self.debug_hud(ctx, dt);
        #[cfg(target_arch = "wasm32")]
        crate::web::touch_meal(if self.menu == Menu::Play && crate::web::mobile_layout() {
            activity::touch_meal(
                &self.life,
                &self.explorer,
                &self.player,
                self.online.playing.then_some(&self.subjects),
            )
        } else {
            ""
        });
        #[cfg(target_arch = "wasm32")]
        crate::web::screen(
            match self.menu {
                Menu::Title => "title",
                Menu::New => "new",
                Menu::Load => "load",
                Menu::Loading => "loading",
                Menu::Multiplayer => "join",
                Menu::Play if self.book.is_some() || input::locked(&self.explorer) => "inventory",
                Menu::Play if self.online.playing => "online",
                Menu::Play => "solo",
                Menu::Paused => "paused",
                Menu::Fallen => "fallen",
            },
            &self.interaction_label(),
            self.saves.protect_tab(self.menu, self.slot.is_some()),
            self.menu == Menu::Play && self.explorer.interaction.resting(),
            match self.view_mode {
                view::ViewMode::FirstPerson => "first",
                view::ViewMode::Behind => "rear",
                view::ViewMode::Facing => "front",
            },
            self.debug_overlay,
            self.menu == Menu::Play && self.explorer.mount.is_some(),
            self.menu == Menu::Play && self.chat.open,
        );
        #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
        if let Some(mut walk) = self.walkthrough.take() {
            walk.advance(self, ctx);
            self.walkthrough = Some(walk);
            ctx.request_repaint();
            return;
        }
        if let Some(smoke) = &mut self.smoke
            && smoke.frame(
                ctx,
                self.slot.as_ref().map(|_| self.tick),
                self.lake.as_ref().is_none_or(crate::lake::Lake::ready),
                self.scene.metrics.meshes >= (2 * self.prefs.view_chunks + 1).pow(2) as usize,
            )
        {
            self.preview_world(ctx);
        }
        if !matches!(self.menu, Menu::Play | Menu::Loading)
            && self.smoke.is_none()
            && !self.online.playing
        {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            #[cfg(not(target_arch = "wasm32"))]
            self.pacer.schedule(ctx, self.prefs.frame_limit);
            #[cfg(target_arch = "wasm32")]
            ctx.request_repaint();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(trace) = &mut self.trace {
            trace.end_update();
        }
    }

    fn on_exit(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.tools.finish_disk_operation();
        #[cfg(not(target_arch = "wasm32"))]
        self.detach_guests();
        self.finish_local_rest();
        self.finish_save();
        self.save();
        if !self.finish_save() {
            eprintln!("{}", self.error);
        }
    }
}
