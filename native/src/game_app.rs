use crate::{
    controller::{BUILD, NAMES, Player},
    preview::WindowSmoke,
    renderer::{Landscape, TerrainGpu},
    scene::Scene,
    slots::{self, Slot},
};
use eframe::{
    egui::{self, Color32, Key, RichText},
    egui_wgpu::{Callback, RenderState},
};
use glam::Vec2;
use rustcraft_voxel::{Block, ChunkPos, WIDTH, World, seed_from_text};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

enum Menu {
    Title,
    New,
    Load,
    Play,
    Paused,
}
pub struct Desktop {
    root: PathBuf,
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
    last: Instant,
    saved: Instant,
    dirty: bool,
}
impl Desktop {
    pub fn new(cc: &eframe::CreationContext<'_>, root: PathBuf, smoke: bool) -> Self {
        let renderer = cc
            .wgpu_render_state
            .as_ref()
            .expect("wgpu renderer")
            .clone();
        renderer
            .renderer
            .write()
            .callback_resources
            .insert(TerrainGpu::new(&renderer));
        let seed = seed_from_text("RustCraft Highlands");
        let mut player = Player::new(seed);
        player.feet[1] += 8.;
        player.pitch = -0.22;
        let mut style = (*cc.egui_ctx.style()).clone();
        style.spacing.button_padding = egui::vec2(14., 9.);
        style.visuals = egui::Visuals::dark();
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(48, 63, 52);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(75, 96, 69);
        cc.egui_ctx.set_style(style);
        Self {
            root,
            renderer,
            scene: Scene::default(),
            world: World::new(seed),
            player,
            slot: None,
            menu: Menu::Title,
            name: "New world".into(),
            seed: String::new(),
            available: vec![],
            error: String::new(),
            smoke: smoke.then(WindowSmoke::new),
            tick: 0,
            elapsed: 0.,
            last: Instant::now(),
            saved: Instant::now(),
            dirty: false,
        }
    }
    fn capture(&self, ctx: &egui::Context, on: bool) {
        if self.smoke.is_some() {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(if on {
            egui::CursorGrab::Confined
        } else {
            egui::CursorGrab::None
        }));
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!on));
    }
    fn enter(&mut self, ctx: &egui::Context, result: std::io::Result<(Slot, World)>) {
        match result {
            Ok((slot, world)) => {
                self.player = slot.info.player;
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
        self.enter(ctx, Slot::create(&self.root, name.to_owned(), seed));
    }
    fn save(&mut self) -> bool {
        if let Some(slot) = self.slot.as_mut() {
            slot.info.player = self.player;
            if let Err(e) = slot.save(&self.world) {
                self.error = format!("Could not save: {e}");
                return false;
            }
        }
        self.saved = Instant::now();
        self.dirty = false;
        true
    }
    fn play(&mut self, ctx: &egui::Context, dt: f32) {
        if ctx.input(|i| i.key_pressed(Key::Escape) || !i.focused) && self.smoke.is_none() {
            self.menu = Menu::Paused;
            self.capture(ctx, false);
            self.save();
            return;
        }
        let (walk, jump, look, slot, edit) = ctx.input(|i| {
            let key = |k| i32::from(i.key_down(k));
            let dir = Vec2::new(
                (key(Key::D) - key(Key::A)) as f32,
                (key(Key::W) - key(Key::S)) as f32,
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
            ]
            .iter()
            .position(|&k| i.key_pressed(k));
            let edit = if i.pointer.primary_pressed() {
                Some(false)
            } else if i.pointer.secondary_pressed() {
                Some(true)
            } else {
                None
            };
            (dir, i.key_down(Key::Space), look, slot, edit)
        });
        self.player.yaw = (self.player.yaw + look.x * 0.0021).rem_euclid(std::f32::consts::TAU);
        self.player.pitch = (self.player.pitch - look.y * 0.0021).clamp(-1.54, 1.54);
        if let Some(slot) = slot {
            self.player.slot = slot;
        }
        let previous = self.player.feet;
        self.elapsed += dt.min(0.1);
        while self.elapsed >= 1. / 60. {
            self.player.step(&mut self.world, walk, jump, 1. / 60.);
            self.elapsed -= 1. / 60.;
            self.tick = self.tick.wrapping_add(1);
        }
        self.dirty |= previous != self.player.feet || look != egui::Vec2::ZERO || slot.is_some();
        if let Some(place) = edit
            && let Some(hit) = self.player.target(&mut self.world)
        {
            let p = if place { hit.previous } else { hit.cell };
            if (!place || !self.player.overlaps(p))
                && self.world.set(
                    p.x,
                    p.y,
                    p.z,
                    if place {
                        BUILD[self.player.slot]
                    } else {
                        Block::Air
                    },
                )
            {
                self.scene.invalidate(p.x, p.z);
                self.dirty = true;
            }
        }
        if self.dirty && self.saved.elapsed() > Duration::from_secs(5) && !self.save() {
            self.menu = Menu::Paused;
            self.capture(ctx, false);
        }
    }
    fn backdrop(&mut self, ctx: &egui::Context) {
        let area = ctx.screen_rect();
        let eye = self.player.eye();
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
        let target = matches!(self.menu, Menu::Play)
            .then(|| self.player.target(&mut self.world))
            .flatten()
            .map(|hit| hit.cell.to_array());
        let cb = Landscape {
            eye,
            view: self.player.camera(area.width() / area.height().max(1.)),
            target,
        };
        ctx.layer_painter(egui::LayerId::background())
            .add(Callback::new_paint_callback(area, cb));
    }
    fn controls(&mut self, ctx: &egui::Context) {
        if matches!(self.menu, Menu::Play) {
            let area = ctx.screen_rect();
            let paint = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("aim"),
            ));
            let c = area.center();
            for d in [egui::vec2(4., 0.), egui::vec2(0., 4.)] {
                paint.line_segment([c - d, c + d], (2., Color32::from_white_alpha(230)));
            }
            egui::Area::new("hotbar".into())
                .anchor(egui::Align2::CENTER_BOTTOM, [0., -18.])
                .show(ctx, |ui| {
                    panel().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (i, name) in NAMES.iter().enumerate() {
                                let col = if i == self.player.slot {
                                    Color32::from_rgb(252, 216, 138)
                                } else {
                                    Color32::LIGHT_GRAY
                                };
                                ui.label(RichText::new(format!("{} {}", i + 1, name)).color(col));
                            }
                        });
                    });
                });
            return;
        }
        egui::Area::new("menu".into()).anchor(egui::Align2::LEFT_CENTER,[24.,0.]).show(ctx,|ui|{
            panel().show(ui,|ui|{
                ui.set_width(274.);
                match self.menu{
                    Menu::Title=>{
                        crate::wordmark::show(ui);
                        ui.add_space(12.);
                        if action(ui,"New game"){self.menu=Menu::New;self.error.clear();}
                        if action(ui,"Load world"){match slots::list(&self.root){Ok(v)=>{self.available=v;self.menu=Menu::Load;self.error.clear();},Err(e)=>self.error=e.to_string()}}
                        if action(ui,"Quit"){ctx.send_viewport_cmd(egui::ViewportCommand::Close);}
                        for dir in slots::islands(&self.root){ui.separator();ui.label(format!("2D island saves\n{}",dir.display()));ui.hyperlink_to("Open archived island player","https://github.com/Breadstick-Labs/RustCraft/releases/tag/v0.1.0-native-preview.1");}
                    }
                    Menu::New=>{
                        ui.heading("Create world");ui.label("World name");ui.text_edit_singleline(&mut self.name);
                        ui.label("Seed");ui.add(egui::TextEdit::singleline(&mut self.seed).hint_text("Leave empty for a random world"));
                        if action(ui,"Generate world"){self.create(ctx);}
                        if action(ui,"Back"){self.menu=Menu::Title;}
                    }
                    Menu::Load=>{
                        ui.heading("Saved worlds");
                        if self.available.is_empty(){ui.label("No 3D worlds saved yet.");}
                        let mut selected=None;
                        egui::ScrollArea::vertical().max_height(240.).show(ui,|ui|{for(path,name) in &self.available{if action(ui,name){selected=Some(path.clone());}}});
                        if let Some(path)=selected{self.enter(ctx,Slot::open(path));}
                        if action(ui,"Back"){self.menu=Menu::Title;}
                    }
                    Menu::Paused=>{
                        ui.heading("Game paused");
                        ui.label("WASD move · Space jump or swim\nMouse look · Left break · Right place\n1–7 select material · Esc pause");
                        if action(ui,"Resume"){self.menu=Menu::Play;self.capture(ctx,true);}
                        if action(ui,"Save and return to title") && self.save(){self.slot=None;self.menu=Menu::Title;}
                    }
                    Menu::Play=>{}
                }
                if !self.error.is_empty(){ui.colored_label(Color32::LIGHT_RED,&self.error);}
            });
        });
    }
}
fn panel() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(20, 32, 29, 235))
        .inner_margin(16)
        .corner_radius(4)
}
fn action(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add_sized([ui.available_width(), 34.], egui::Button::new(label))
        .clicked()
}
impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32();
        self.last = now;
        if matches!(self.menu, Menu::Play) {
            self.play(ctx, dt);
        }
        self.backdrop(ctx);
        self.controls(ctx);
        if let Some(smoke) = &mut self.smoke
            && smoke.frame(ctx, self.slot.as_ref().map(|_| self.tick))
        {
            self.seed = "Native smoke".into();
            self.create(ctx);
        }
        ctx.request_repaint();
    }
    fn on_exit(&mut self) {
        if !self.save() {
            eprintln!("{}", self.error);
        }
    }
}
