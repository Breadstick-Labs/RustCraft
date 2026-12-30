mod controls;
use crate::textures::Look;
use controls::Bindings;
pub(crate) use controls::{Binding, Button};
use eframe::egui::{self, Key};
use serde::{Deserialize, Serialize};
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
use std::time::Duration;
use std::{io, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Section {
    #[default]
    Display,
    Audio,
    Controls,
    Pad,
    Packs,
    #[cfg(not(target_arch = "wasm32"))]
    Folders,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub field_of_view: f32,
    pub fov_effects: f32,
    pub sensitivity: f32,
    pub controller: crate::game_app::gamepad::Settings,
    pub gui_scale: f32,
    notice_seconds: f32,
    pub view_chunks: i32,
    pub world_resolution: u8,
    pub automatic_world_resolution: bool,
    pub vsync: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub frame_limit: u16,
    pub view_bobbing: bool,
    pub clouds: bool,
    pub sound: f32,
    pub music: f32,
    pub invert_y: bool,
    pub look: Look,
    pub texture_pack: String,
    pub skin: String,
    #[cfg(not(target_arch = "wasm32"))]
    pub open_folder: Option<std::path::PathBuf>,
    #[cfg(not(target_arch = "wasm32"))]
    pub save_folder: Option<std::path::PathBuf>,
    #[serde(skip)]
    packs: Vec<String>,
    #[serde(skip)]
    #[cfg(not(target_arch = "wasm32"))]
    pack_notice: String,
    pub advanced_tooltips: bool,
    bindings: Bindings,
    #[serde(skip)]
    filter: String,
    #[serde(skip)]
    notice: String,
    #[serde(skip)]
    waiting: Option<Binding>,
    #[serde(skip)]
    held_modifiers: [bool; 3],
    #[serde(skip)]
    pending: Option<controls::Proposal>,
    #[serde(skip)]
    section: Section,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            field_of_view: 70.,
            fov_effects: 1.,
            sensitivity: 1.,
            controller: Default::default(),
            gui_scale: 1.,
            notice_seconds: 5.,
            view_chunks: if cfg!(target_arch = "wasm32") {
                4
            } else {
                crate::streaming::VIEW_DISTANCE
            },
            world_resolution: 100,
            automatic_world_resolution: false,
            vsync: false,
            #[cfg(not(target_arch = "wasm32"))]
            frame_limit: 0,
            view_bobbing: true,
            clouds: true,
            sound: 0.7,
            music: 0.35,
            invert_y: false,
            look: Look::Classic,
            texture_pack: String::new(),
            skin: String::new(),
            #[cfg(not(target_arch = "wasm32"))]
            open_folder: None,
            #[cfg(not(target_arch = "wasm32"))]
            save_folder: None,
            packs: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            pack_notice: String::new(),
            advanced_tooltips: false,
            bindings: Bindings::default(),
            filter: String::new(),
            notice: String::new(),
            waiting: None,
            held_modifiers: [false; 3],
            pending: None,
            section: Section::Display,
        }
    }
}

fn percentage<'a>(
    value: &'a mut f32,
    range: std::ops::RangeInclusive<f32>,
    label: &str,
) -> egui::Slider<'a> {
    egui::Slider::new(value, range)
        .text(label)
        .custom_formatter(|n, _| format!("{:.0}%", n * 100.))
        .custom_parser(|s| {
            s.trim()
                .trim_end_matches('%')
                .parse::<f64>()
                .ok()
                .map(|n| n / 100.)
        })
}

// Preview built-in materials without changing the active world atlas. Only
// keep this nine-tile strip in egui, even while a custom PNG is installed.
fn terrain_sample(ui: &mut egui::Ui, look: Look) {
    // Grass, logs, leaves, planks, books, chest lid, bricks, glass and water.
    const FACES: [u32; 9] = [6, 51, 54, 15, 141, 163, 294, 60, 27];
    const WIDTH: usize = FACES.len() * 16;
    let key = egui::Id::new(("look-sample", look.name()));
    let image = ui
        .ctx()
        .data(|d| d.get_temp::<egui::TextureHandle>(key))
        .unwrap_or_else(|| {
            let atlas = look.terrain();
            let strip = image::RgbaImage::from_fn(WIDTH as u32, 16, |x, y| {
                let tile = FACES[(x / 16) as usize];
                atlas[(tile % 16 * 16 + x % 16, tile / 16 * 16 + y)]
            });
            let image = ui.ctx().load_texture(
                look.name(),
                egui::ColorImage::from_rgba_unmultiplied([WIDTH, 16], strip.as_raw()),
                egui::TextureOptions::NEAREST,
            );
            ui.ctx().data_mut(|d| d.insert_temp(key, image.clone()));
            image
        });
    let width = ui.available_width().min(432.);
    ui.image((image.id(), egui::vec2(width, width / FACES.len() as f32)))
        .on_hover_text("A sample of the built-in terrain");
}

#[cfg(not(target_arch = "wasm32"))]
pub const FRAME_LIMITS: [u16; 9] = [0, 30, 60, 90, 120, 144, 165, 240, 360];

pub(crate) fn cheats_toggle(ui: &mut egui::Ui, enabled: &mut bool) -> bool {
    ui.checkbox(enabled, "Allow Cheats")
        .on_hover_text("Unlock restricted slash commands in this world. Try /time set day.")
        .changed()
}

impl Preferences {
    pub fn load(root: &Path) -> Self {
        #[cfg(target_arch = "wasm32")]
        let mut s: Self = crate::web::get("preferences")
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        #[cfg(not(target_arch = "wasm32"))]
        let mut s: Self = fs::File::open(root.join("preferences.json"))
            .ok()
            .and_then(|f| serde_json::from_reader(f).ok())
            .unwrap_or_default();
        #[cfg(not(target_arch = "wasm32"))]
        if !FRAME_LIMITS.contains(&s.frame_limit) {
            s.frame_limit = 0;
        }
        s.controller.validate();
        s.packs = crate::textures::installed(root);
        s.fov_effects = s.fov_effects.clamp(0., 1.);
        s.field_of_view = s.field_of_view.clamp(45., 110.);
        s.sensitivity = s.sensitivity.clamp(0.15, 3.);
        s.view_chunks = s.view_chunks.clamp(4, 12);
        s.world_resolution = crate::resolution::valid(s.world_resolution);
        s.gui_scale = s.gui_scale.clamp(0.75, 1.75);
        s.notice_seconds = s.notice_seconds.clamp(2.5, 50.);
        s.sound = s.sound.clamp(0., 1.);
        s.music = s.music.clamp(0., 1.);
        s
    }

    pub(crate) fn notice_time(&self) -> Duration {
        Duration::try_from_secs_f32(self.notice_seconds).unwrap_or(Duration::from_secs(5))
    }

    #[cfg(target_arch = "wasm32")]
    pub fn save(&self, _: &Path) -> io::Result<()> {
        crate::web::set("preferences", &serde_json::to_string(self)?)
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn save(&self, root: &Path) -> io::Result<()> {
        fs::create_dir_all(root)?;
        let mut temp = tempfile::NamedTempFile::new_in(root)?;
        serde_json::to_writer_pretty(temp.as_file_mut(), self)?;
        temp.as_file().sync_all()?;
        temp.persist(root.join("preferences.json"))?;
        Ok(())
    }
    /// A large requested scale should never push the minimum layout off screen.
    /// Keep the original preference so expanding the window restores it.
    pub fn apply_scale(&self, ctx: &egui::Context, editing: bool) {
        let current = ctx.zoom_factor();
        let size = ctx.screen_rect().size() * current;
        let fit = (size.x / 480.).min(size.y / 340.).max(0.75);
        // A phone in landscape may lose a third of its height to browser
        // controls. In portrait keep the large tap targets of narrow menus.
        #[cfg(target_arch = "wasm32")]
        let fit = if crate::web::mobile_layout() {
            (size.x / 364.).min(size.y / 376.).max(0.65)
        } else {
            fit
        };
        // Defer slider changes until Done so the thumb never moves out from under the pointer.
        let requested = if editing { current } else { self.gui_scale };
        let zoom = requested.min(fit);
        if (zoom - current).abs() > 0.001 {
            ctx.set_zoom_factor(zoom);
        }
    }

    fn restore(&mut self) {
        *self = Self {
            skin: std::mem::take(&mut self.skin),
            packs: std::mem::take(&mut self.packs),
            section: self.section,
            ..Self::default()
        };
    }

    /// The caller persists settings when the panel closes.
    pub fn panel(&mut self, ctx: &egui::Context, root: &Path, cheats: Option<&mut bool>) -> bool {
        let capturing = self.pending.is_some() || self.capture_binding(ctx);
        let mut done =
            !capturing && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        if done && ctx.memory(|m| m.any_popup_open()) {
            // Escape was consumed above, so the combo box cannot dismiss itself.
            ctx.memory_mut(|m| m.close_popup());
            done = false;
        } else if done && self.controller.cancel() {
            done = false;
        }
        let screen = ctx.screen_rect().size();
        let width = (screen.x - 48.).clamp(240., 516.);

        crate::game_app::theme::dim(ctx);
        egui::Area::new("settings-panel".into())
            .movable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                crate::game_app::menu_frame().show(ui, |ui| {
                    if capturing {
                        ui.disable();
                    }
                    ui.set_width(width);
                    crate::game_app::menu_style(ui);
                    ui.horizontal_wrapped(|ui| {
                        crate::game_app::heading(ui, "Settings");
                        if let Some(enabled) = cheats {
                            cheats_toggle(ui, enabled);
                        }
                    });
                    ui.add_space(5.);
                    let sections = [
                        (Section::Display, "Display"),
                        (Section::Audio, "Audio"),
                        (Section::Controls, "Controls"),
                        (Section::Pad, "Pad"),
                        (Section::Packs, "Packs"),
                        #[cfg(not(target_arch = "wasm32"))]
                        (Section::Folders, "Folders"),
                    ];
                    let step = crate::game_app::pad_ui::navigation(ctx).section;
                    if !capturing
                        && step != 0
                        && let Some(i) = sections.iter().position(|s| s.0 == self.section)
                    {
                        self.section =
                            sections[(i as i8 + step).rem_euclid(sections.len() as i8) as usize].0;
                        self.waiting = None;
                        self.controller.cancel();
                    }
                    // Preserve complete tab labels at phone widths and high UI scale.
                    let narrow = width < 70. * sections.len() as f32;
                    let count = if narrow { 3 } else { sections.len() };
                    let footer = if narrow { 235. } else { 193. };
                    // Desktop also has a frame limit and VSync row. Leave
                    // room for notice time without shifting tabs on selection.
                    let max_height = if cfg!(target_arch = "wasm32") {
                        244.
                    } else {
                        264.
                    };
                    let height = (screen.y - footer).clamp(68., max_height);
                    for row in sections.chunks(count) {
                        ui.columns(count, |columns| {
                            for (column, &(section, label)) in columns.iter_mut().zip(row) {
                                let selected = self.section == section;
                                let size = if column.available_width() < 86. {
                                    14.
                                } else {
                                    17.
                                };
                                let text = egui::RichText::new(label).size(size);
                                column.spacing_mut().button_padding = egui::vec2(3., 4.);
                                let response = column.add_sized(
                                    [column.available_width(), 32.],
                                    egui::Button::new(text).selected(selected),
                                );
                                crate::game_app::theme::tab_edges(&response, column, selected);
                                if response.clicked() {
                                    self.controller.cancel();
                                    self.section = section;
                                    self.waiting = None;
                                }
                            }
                        });
                    }
                    ui.separator();
                    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                    ui.spacing_mut().slider_width = (width - 273.).clamp(85., 232.);
                    egui::ScrollArea::vertical()
                        .id_salt(self.section)
                        .max_height(height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            // Slider rails use interact_size, while their value fields
                            // also include button padding. Keep both on the same centerline.
                            if matches!(
                                self.section,
                                Section::Display | Section::Audio | Section::Pad
                            ) {
                                ui.spacing_mut().button_padding.y = 2.;
                                ui.spacing_mut().interact_size.y = 26.;
                            }
                            match self.section {
                                Section::Pad => self.controller.show(ui),
                                Section::Display => self.display(ui),
                                Section::Audio => self.audio(ui),
                                Section::Controls => {
                                    ui.set_width(width - 18.);
                                    self.controls(ui);
                                }
                                Section::Packs => self.texture_packs(ui, root),
                                #[cfg(not(target_arch = "wasm32"))]
                                Section::Folders => {
                                    ui.label("Open worlds from");
                                    crate::folders::chooser(
                                        ui,
                                        root,
                                        &mut self.open_folder,
                                        "Default Open folder",
                                    );
                                    ui.add_space(6.);
                                    ui.label("Save As and new worlds");
                                    crate::folders::chooser(
                                        ui,
                                        root,
                                        &mut self.save_folder,
                                        "Default Save As folder",
                                    );
                                    ui.add_space(6.);
                                    ui.colored_label(
                                        crate::game_app::HINT,
                                        "Changing folders leaves existing worlds where they are.",
                                    );
                                }
                            }
                            crate::game_app::pad_ui::scroll(ui);
                        });
                    ui.separator();
                    ui.columns(2, |cols| {
                        let restore = if width < 340. {
                            "Reset"
                        } else {
                            "Restore defaults"
                        };
                        if crate::game_app::theme::action_button(&mut cols[0], restore, false)
                            .on_hover_text("Restore defaults")
                            .clicked()
                        {
                            self.restore();
                        }
                        if crate::game_app::primary(&mut cols[1], "Done") {
                            self.waiting = None;
                            self.controller.cancel();
                            done = true;
                        }
                    });
                });
            });
        self.confirm_binding(ctx);
        done
    }

    fn display(&mut self, ui: &mut egui::Ui) {
        let view = if ui.available_width() < 350. {
            "Chunks"
        } else {
            "View distance (chunks)"
        };
        ui.add(egui::Slider::new(&mut self.view_chunks, 4..=12).text(view))
            .on_hover_text("Multiplayer worlds stream up to eight chunks.");
        ui.horizontal_wrapped(|ui| {
            ui.label("World resolution");
            for percent in crate::resolution::SCALES {
                let active = !self.automatic_world_resolution && self.world_resolution == percent;
                if ui.selectable_label(active, format!("{percent}%")).clicked() {
                    self.automatic_world_resolution = false;
                    self.world_resolution = percent;
                }
            }
            ui.selectable_value(&mut self.automatic_world_resolution, true, "Auto")
                .on_hover_text("Adjust world resolution between 50% and 100% as frame times change. A desktop cap below 60 FPS keeps your manual scale.");
        })
        .response
        .on_hover_text("Lower for slower graphics cards. Text and inventory stay sharp.");
        ui.add(
            egui::Slider::new(&mut self.field_of_view, 45.0..=110.0)
                .integer()
                .suffix("°")
                .text("Field of view"),
        );
        ui.add(percentage(&mut self.fov_effects, 0.0..=1.0, "FOV effects"))
            .on_hover_text("Widen the view when sprinting or flying. Set to 0% for a fixed view.");
        ui.add(percentage(
            &mut self.gui_scale,
            0.75..=1.75,
            "Interface scale",
        ))
        .on_hover_text("Small windows limit magnification so the controls stay in reach.");
        let notice_label = if ui.available_width() < 300. {
            "Notices"
        } else {
            "Notice time"
        };
        ui.add(
            egui::Slider::new(&mut self.notice_seconds, 2.5..=50.)
                .step_by(0.5)
                .fixed_decimals(1)
                .suffix(" s")
                .text(notice_label),
        )
        .on_hover_text("How long each achievement or new recipe stays on screen.");
        ui.horizontal_wrapped(|ui| {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let label = |fps: u16| {
                    if fps == 0 {
                        "Unlimited".to_owned()
                    } else {
                        format!("{fps} FPS")
                    }
                };
                egui::ComboBox::from_label("Frame limit")
                    .selected_text(label(self.frame_limit))
                    .show_ui(ui, |ui| {
                        for fps in FRAME_LIMITS {
                            ui.selectable_value(&mut self.frame_limit, fps, label(fps));
                        }
                    })
                    .response
                    .on_hover_text("Limit gameplay frame rate. Applies immediately.");
            }
            #[cfg(not(target_arch = "wasm32"))]
            ui.checkbox(&mut self.vsync, "VSync (restart to apply)")
                .on_hover_text(
                    "Sync to the display to reduce tearing and GPU use. Leave off for maximum FPS.",
                );
            ui.checkbox(&mut self.view_bobbing, "Walking motion")
                .on_hover_text(
                    "Gentle camera roll while walking and hand movement as you walk or turn.",
                );
            ui.checkbox(&mut self.clouds, "Clouds");
        });
        ui.collapsing("Font licenses", |ui| {
            for license in [
                include_str!("../assets/fonts/space-grotesk-license.txt"),
                include_str!("../assets/fonts/ibm-plex-mono-license.txt"),
                include_str!("../assets/fonts/silkscreen-license.txt"),
            ] {
                ui.add(egui::Label::new(license).wrap());
            }
        });
    }

    fn audio(&mut self, ui: &mut egui::Ui) {
        ui.add(percentage(&mut self.music, 0.0..=1.0, "Music"));
        ui.add(percentage(&mut self.sound, 0.0..=1.0, "Sound effects"));
        ui.add_space(7.);
        ui.colored_label(
            crate::game_app::HINT,
            "Music controls Copper Lake on the title screen and the music in your world.",
        );
    }

    fn texture_packs(&mut self, ui: &mut egui::Ui, root: &Path) {
        ui.strong("Classic");
        terrain_sample(ui, self.look);
        #[cfg(target_arch = "wasm32")]
        let _ = root;
        #[cfg(not(target_arch = "wasm32"))]
        self.custom_terrain(ui, root);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn custom_terrain(&mut self, ui: &mut egui::Ui, root: &Path) {
        ui.separator();
        egui::ComboBox::from_label("Terrain PNG")
            .width((ui.available_width() - 122.).clamp(104., 230.))
            .truncate()
            .selected_text(if self.texture_pack.is_empty() {
                "Use built-in terrain"
            } else {
                &self.texture_pack
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut self.texture_pack,
                    String::new(),
                    "Use built-in terrain",
                );
                for name in &self.packs {
                    ui.selectable_value(&mut self.texture_pack, name.clone(), name);
                }
            });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Refresh packs").clicked() {
                self.packs = crate::textures::installed(root);
            }
            if ui
                .button(format!("Export {} atlas", self.look.name()))
                .clicked()
            {
                let name = "Original.png";
                let folder = root.join("texturepacks");
                let result = fs::create_dir_all(&folder).and_then(|_| {
                    let file = fs::File::create_new(folder.join(name))?;
                    self.look
                        .terrain()
                        .write_to(&mut std::io::BufWriter::new(file), image::ImageFormat::Png)
                        .map_err(io::Error::other)
                });
                self.pack_notice = match result {
                    Ok(()) => {
                        format!("Saved {}", folder.join(name).display())
                    }
                    Err(e) => e.to_string(),
                };
                self.packs = crate::textures::installed(root);
            }
        });
        ui.add_space(7.);
        if self.pack_notice.is_empty() {
            let folder = format!("mobpacks/{}", self.look.name().to_ascii_lowercase());
            ui.colored_label(
                crate::game_app::HINT,
                format!("Refresh packs reads terrain PNGs from texturepacks. Choose Done to reload mob PNGs from {folder}."),
            )
            .on_hover_text(root.join(folder).display().to_string());
        } else {
            ui.label(&self.pack_notice);
        }
    }
}

#[test]
fn key_bindings_keep_the_saved_order_and_fall_back_individually() {
    let defaults = Preferences::default();
    assert_eq!(
        Binding::LEGACY.map(|binding| defaults.button(binding).unwrap()),
        [
            Key::W,
            Key::S,
            Key::A,
            Key::D,
            Key::Space,
            Key::E,
            Key::T,
            Key::Slash,
            Key::I
        ]
        .map(Button::Key)
    );
    let prefs: Preferences =
        serde_json::from_str(r#"{"bindings":["Up","Down","Left","Right","unknown","Tab"]}"#)
            .unwrap();
    assert_eq!(
        Binding::LEGACY.map(|binding| prefs.button(binding).unwrap()),
        [
            Key::ArrowUp,
            Key::ArrowDown,
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::Space,
            Key::Tab,
            Key::T,
            Key::Slash,
            Key::I
        ]
        .map(Button::Key)
    );
}

#[test]
fn chat_and_inspection_bindings_preserve_legacy_profiles() {
    let mut p: Preferences =
        serde_json::from_str(r#"{"bindings":["T","S","A","D","Space","I"],"music":0.19}"#).unwrap();
    // Six original assignments take precedence over new shortcuts.
    assert_eq!(p.button(Binding::Forward), Some(Button::Key(Key::T)));
    assert_eq!(p.button(Binding::Chat), None);
    assert_eq!(p.button(Binding::Advanced), None);
    assert_eq!(p.button(Binding::Inventory), Some(Button::Key(Key::I)));
    assert!(!p.advanced_tooltips);
    p.advanced_tooltips = true;
    let restored: Preferences = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
    for &action in Binding::ALL {
        assert_eq!(restored.button(action), p.button(action), "{action:?}");
    }
    assert_eq!(restored.music, 0.19);
    assert!(restored.advanced_tooltips);
}

#[test]
fn nine_key_chat_profiles_migrate_to_named_bindings() {
    let prefs: Preferences = serde_json::from_str(
        r#"{"bindings":["T","S","A","D","Space","I","W","K","E"],"advanced_tooltips":true}"#,
    )
    .unwrap();
    let encoded = serde_json::to_value(&prefs).unwrap();
    let keys = &encoded["bindings"];
    assert_eq!(keys["forward"], "T");
    assert_eq!(keys["inventory"], "I");
    assert_eq!(keys["chat"], "W");
    assert_eq!(keys["command"], "K");
    assert_eq!(keys["advanced"], "E");
    let restored: Preferences = serde_json::from_value(encoded).unwrap();
    assert!(restored.advanced_tooltips);
    for &action in Binding::ALL {
        assert_eq!(restored.button(action), prefs.button(action), "{action:?}");
    }
}

#[test]
fn resetting_options_keeps_the_character_and_pack_catalog() {
    let mut prefs = Preferences {
        skin: "Orchard.png".into(),
        packs: vec!["Warm.png".into()],
        texture_pack: "Warm.png".into(),
        view_chunks: 4,
        music: 0.,
        section: Section::Packs,
        waiting: Some(Binding::Right),
        ..Preferences::default()
    };
    prefs.restore();
    assert_eq!(prefs.skin, "Orchard.png");
    assert_eq!(prefs.packs, ["Warm.png"]);
    assert_eq!(prefs.section, Section::Packs);
    assert_eq!(prefs.look, Look::Classic);
    assert!(prefs.waiting.is_none() && prefs.texture_pack.is_empty());
    assert_eq!(prefs.fov_effects, 1.);
    assert_eq!(prefs.view_chunks, 8);
    assert_eq!(prefs.music, Preferences::default().music);
}

#[test]
fn notice_time_defaults_to_five_seconds_and_keeps_the_saved_reading_time() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("preferences.json");
    fs::write(&path, r#"{"music":0.1}"#).unwrap();
    let mut prefs = Preferences::load(root.path());
    assert_eq!(prefs.notice_time(), Duration::from_secs(5));
    for (seconds, millis) in [(0., 2500), (8.5, 8500), (70., 50000)] {
        prefs.notice_seconds = seconds;
        prefs.save(root.path()).unwrap();
        prefs = Preferences::load(root.path());
        assert_eq!(prefs.notice_time(), Duration::from_millis(millis));
        assert_eq!(prefs.music, 0.1);
    }
    prefs.restore();
    assert_eq!(prefs.notice_time(), Duration::from_secs(5));
}

#[test]
fn loads_retired_art_settings_without_losing_preferences_and_clamps_the_view_on_old_or_edited_profiles()
 {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("preferences.json");
    fs::write(&path, r#"{"music":0.1,"look":"storybook"}"#).unwrap();
    let mut prefs = Preferences::load(root.path());
    assert_eq!(prefs.view_chunks, 8);
    assert_eq!(prefs.world_resolution, 100);
    assert!(!prefs.automatic_world_resolution);
    assert!(!prefs.vsync);
    assert_eq!(prefs.frame_limit, 0);
    prefs.frame_limit = 120;
    assert!(prefs.clouds && prefs.view_bobbing);
    assert_eq!(prefs.look, Look::Classic);
    assert_eq!(prefs.fov_effects, 1.);
    prefs.fov_effects = 0.35;
    prefs.clouds = false;
    prefs.view_bobbing = false;
    prefs.vsync = true;
    assert!(prefs.skin.is_empty());
    assert_eq!(prefs.music, 0.1);
    prefs.skin = "Dawn.png".into();
    prefs.view_chunks = 99;
    prefs.world_resolution = 75;
    prefs.automatic_world_resolution = true;
    prefs.save(root.path()).unwrap();
    let restored = Preferences::load(root.path());
    assert_eq!(restored.look, Look::Classic);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap()["look"],
        "classic"
    );
    assert_eq!(restored.fov_effects, 0.35);
    assert_eq!(restored.view_chunks, 12);
    assert_eq!(restored.world_resolution, 75);
    assert!(restored.automatic_world_resolution);
    assert!(restored.vsync);
    assert_eq!(restored.frame_limit, 120);
    prefs.frame_limit = 1;
    prefs.save(root.path()).unwrap();
    assert_eq!(Preferences::load(root.path()).frame_limit, 0);
    assert!(!restored.clouds && !restored.view_bobbing);
    assert_eq!(restored.skin, "Dawn.png");
}

#[test]
fn key_capture_swaps_conflicts_and_escape_only_exits_one_level() {
    let ctx = egui::Context::default();
    let root = tempfile::tempdir().unwrap();
    let mut prefs = Preferences {
        section: Section::Controls,
        waiting: Some(Binding::Inventory),
        ..Default::default()
    };
    let draw = |prefs: &mut Preferences, key: Key| {
        let mut closed = false;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(480., 340.),
                )),
                events: [true, false]
                    .map(|pressed| egui::Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    })
                    .into(),
                ..Default::default()
            },
            |ctx| closed |= prefs.panel(ctx, root.path(), None),
        );
        closed
    };
    assert!(!draw(&mut prefs, Key::W));
    assert!(prefs.pending.is_some());
    assert_eq!(prefs.button(Binding::Inventory), Some(Button::Key(Key::E)));
    assert!(!draw(&mut prefs, Key::Escape));
    assert!(prefs.pending.is_none());
    assert_eq!(prefs.button(Binding::Forward), Some(Button::Key(Key::W)));
    prefs.waiting = Some(Binding::Inventory);
    assert!(!draw(&mut prefs, Key::W));
    prefs.accept_binding(true);
    assert_eq!(prefs.button(Binding::Inventory), Some(Button::Key(Key::W)));
    assert_eq!(prefs.button(Binding::Forward), Some(Button::Key(Key::E)));
    prefs.waiting = Some(Binding::Inventory);
    assert!(!draw(&mut prefs, Key::Escape));
    assert!(prefs.waiting.is_none());
    assert_eq!(prefs.button(Binding::Inventory), Some(Button::Key(Key::W)));
    prefs.section = Section::Display;
    ctx.memory_mut(|m| m.open_popup(egui::Id::new("frame-limit")));
    assert!(!draw(&mut prefs, Key::Escape));
    assert!(!ctx.memory(|m| m.any_popup_open()));
    assert!(draw(&mut prefs, Key::Escape));
    prefs.save(root.path()).unwrap();
    let saved = Preferences::load(root.path());
    assert_eq!(saved.button(Binding::Forward), Some(Button::Key(Key::E)));
    assert_eq!(saved.button(Binding::Inventory), Some(Button::Key(Key::W)));
}

#[test]
fn settings_navigation_and_close_are_always_visible() {
    let root = tempfile::tempdir().unwrap();
    for page in [
        Section::Display,
        Section::Audio,
        Section::Controls,
        Section::Pad,
        Section::Packs,
        Section::Folders,
    ] {
        for (width, height) in [
            (480., 340.),
            (320., 480.),
            (390., 700.),
            (700., 320.),
            (1280., 720.),
        ] {
            let ctx = egui::Context::default();
            crate::game_app::theme::configure_theme(&ctx);
            let mut prefs = Preferences {
                section: page,
                ..Default::default()
            };
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
            let mut draw = || {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ctx| {
                        assert!(!prefs.panel(ctx, root.path(), None));
                    },
                )
            };
            let _ = draw();
            let output = draw();
            let mut labels = vec![
                "Settings",
                "Display",
                "Audio",
                "Controls",
                "Pad",
                "Packs",
                "Folders",
                if width < 388. {
                    "Reset"
                } else {
                    "Restore defaults"
                },
                "Done",
            ];
            if page == Section::Display && width == 1280. {
                labels.extend([
                    "View distance (chunks)",
                    "World resolution",
                    "Field of view",
                    "FOV effects",
                    "Interface scale",
                    "Frame limit",
                    "Walking motion",
                    "Clouds",
                    "Notice time",
                    "Font licenses",
                ]);
            }
            if page == Section::Display && width == 390. {
                labels.push("Notice time");
            }
            if page == Section::Packs {
                labels.push("Classic");
            }
            for label in labels {
                assert!(
                    output.shapes.iter().any(|shape| {
                        let egui::Shape::Text(text) = &shape.shape else {
                            return false;
                        };
                        text.galley.text() == label
                            && shape
                                .clip_rect
                                .intersect(screen)
                                .contains_rect(text.visual_bounding_rect())
                    }),
                    "{page:?} {width}x{height} clipped {label}"
                );
            }
        }
    }
}

#[test]
fn independent_world_folders_survive_restart_and_restore() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let mut settings = Preferences::load(root.path());
    let open = root.path().join("World library");
    let save = root.path().join("海岸");
    settings.open_folder = Some(open.clone());
    settings.save_folder = Some(save.clone());
    settings.save(root.path())?;
    let mut restored = Preferences::load(root.path());
    assert_eq!(restored.open_folder, Some(open));
    assert_eq!(restored.save_folder, Some(save));
    restored.restore();
    restored.save(root.path())?;
    let reset = Preferences::load(root.path());
    assert_eq!(reset.open_folder, None);
    assert_eq!(reset.save_folder, None);
    Ok(())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn obsolete_driver_setting_is_ignored_on_load_and_removed_on_save() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    for old in [true, false] {
        let p: Preferences = serde_json::from_value(serde_json::json!({
            "integrated_server":old, "sound":0.25,
            "bindings":["G","X","A","D","Space","T"]
        }))?;
        p.save(dir.path())?;
        let restored = Preferences::load(dir.path());
        assert_eq!(restored.sound, 0.25);
        assert_eq!(
            restored.button(Binding::Inventory),
            Some(Button::Key(Key::T))
        );
        assert_eq!(restored.button(Binding::Chat), None);
        assert!(
            serde_json::to_value(restored)?
                .get("integrated_server")
                .is_none()
        );
    }
    Ok(())
}
