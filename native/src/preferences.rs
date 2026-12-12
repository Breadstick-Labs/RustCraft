use eframe::egui::{self, Key};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub field_of_view: f32,
    pub sensitivity: f32,
    pub gui_scale: f32,
    pub view_chunks: i32,
    pub world_resolution: u8,
    pub sound: f32,
    pub music: f32,
    pub invert_y: bool,
    pub texture_pack: String,
    pub skin: String,
    #[serde(skip)]
    packs: Vec<String>,
    #[serde(skip)]
    pack_notice: String,
    bindings: [String; 6],
    #[serde(skip)]
    waiting: Option<usize>,
}
const LABELS: [&str; 6] = [
    "Forward",
    "Back",
    "Left",
    "Right",
    "Jump / swim",
    "Inventory",
];
const DEFAULT_KEYS: [Key; 6] = [Key::W, Key::S, Key::A, Key::D, Key::Space, Key::E];

impl Default for Preferences {
    fn default() -> Self {
        Self {
            field_of_view: 70.,
            sensitivity: 1.,
            gui_scale: 1.,
            view_chunks: crate::streaming::VIEW_DISTANCE,
            world_resolution: 100,
            sound: 0.7,
            music: 0.35,
            invert_y: false,
            texture_pack: String::new(),
            skin: String::new(),
            packs: Vec::new(),
            pack_notice: String::new(),
            bindings: DEFAULT_KEYS.map(|k| k.name().into()),
            waiting: None,
        }
    }
}

impl Preferences {
    pub fn load(root: &Path) -> Self {
        let mut s: Self = fs::File::open(root.join("preferences.json"))
            .ok()
            .and_then(|f| serde_json::from_reader(f).ok())
            .unwrap_or_default();
        s.packs = crate::textures::installed(root);
        s.field_of_view = s.field_of_view.clamp(45., 110.);
        s.sensitivity = s.sensitivity.clamp(0.15, 3.);
        s.view_chunks = s.view_chunks.clamp(4, 12);
        s.world_resolution = crate::resolution::valid(s.world_resolution);
        s.gui_scale = s.gui_scale.clamp(0.75, 1.75);
        s.sound = s.sound.clamp(0., 1.);
        s.music = s.music.clamp(0., 1.);
        s
    }
    pub fn save(&self, root: &Path) -> io::Result<()> {
        fs::create_dir_all(root)?;
        let mut temp = tempfile::NamedTempFile::new_in(root)?;
        serde_json::to_writer_pretty(temp.as_file_mut(), self)?;
        temp.as_file().sync_all()?;
        temp.persist(root.join("preferences.json"))?;
        Ok(())
    }
    pub fn key(&self, i: usize) -> Key {
        Key::from_name(&self.bindings[i]).unwrap_or(DEFAULT_KEYS[i])
    }
    /// Returns true when the player presses Done. The caller persists settings on close.
    pub fn panel(&mut self, ctx: &egui::Context, root: &Path) -> bool {
        let mut done = self.waiting.is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        egui::Window::new("Settings")
            .frame(crate::game_app::menu_frame())
            .collapsible(false)
            .resizable(true)
            .max_height(ctx.screen_rect().height() * 0.86)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                crate::game_app::menu_style(ui);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Camera and display");
                    ui.add(
                        egui::Slider::new(&mut self.view_chunks, 4..=12)
                            .text("View distance (chunks)"),
                    )
                    .on_hover_text(
                        "Lower for faster rendering. Multiplayer worlds stream up to 8 chunks.",
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.label("World resolution");
                        for percent in crate::resolution::SCALES {
                            ui.selectable_value(
                                &mut self.world_resolution,
                                percent,
                                format!("{percent}%"),
                            );
                        }
                    })
                    .response
                    .on_hover_text(
                        "Lower for slower graphics cards. Text and inventory stay sharp.",
                    );
                    ui.add(
                        egui::Slider::new(&mut self.field_of_view, 45.0..=110.0)
                            .text("Field of view"),
                    );
                    ui.add(
                        egui::Slider::new(&mut self.sensitivity, 0.15..=3.0)
                            .text("Mouse sensitivity"),
                    );
                    ui.checkbox(&mut self.invert_y, "Invert mouse Y");
                    ui.add(
                        egui::Slider::new(&mut self.gui_scale, 0.75..=1.75).text("Interface scale"),
                    );
                    ui.separator();
                    ui.heading("Audio");
                    ui.add(egui::Slider::new(&mut self.sound, 0.0..=1.0).text("Sound"));
                    ui.add(egui::Slider::new(&mut self.music, 0.0..=1.0).text("Music"));
                    ui.separator();
                    egui::ComboBox::from_label("Texture pack")
                        .selected_text(if self.texture_pack.is_empty() {
                            "RustCraft original"
                        } else {
                            &self.texture_pack
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.texture_pack,
                                String::new(),
                                "RustCraft original",
                            );
                            for name in &self.packs {
                                ui.selectable_value(&mut self.texture_pack, name.clone(), name);
                            }
                        });
                    ui.horizontal(|ui| {
                        if ui.small_button("Refresh packs").clicked() {
                            self.packs = crate::textures::installed(root);
                        }
                        if ui.small_button("Export original atlas").clicked() {
                            let folder = root.join("texturepacks");
                            let result = fs::create_dir_all(&folder).and_then(|_| {
                                let file = fs::File::create_new(folder.join("Original.png"))?;
                                crate::textures::original()
                                    .write_to(
                                        &mut std::io::BufWriter::new(file),
                                        image::ImageFormat::Png,
                                    )
                                    .map_err(io::Error::other)
                            });
                            self.pack_notice = match result {
                                Ok(()) => {
                                    format!("Saved {}", folder.join("Original.png").display())
                                }
                                Err(e) => e.to_string(),
                            };
                            self.packs = crate::textures::installed(root);
                        }
                    });
                    if !self.pack_notice.is_empty() {
                        ui.label(&self.pack_notice);
                    }
                    ui.separator();
                    ui.heading("Key bindings");
                    for (i, label) in LABELS.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(*label);
                            if ui
                                .button(if self.waiting == Some(i) {
                                    "Press a key…"
                                } else {
                                    &self.bindings[i]
                                })
                                .clicked()
                            {
                                self.waiting = Some(i);
                            }
                        });
                    }
                    if let Some(index) = self.waiting
                        && let Some(key) = ctx.input(|i| {
                            i.events.iter().find_map(|e| match e {
                                egui::Event::Key {
                                    key,
                                    pressed: true,
                                    repeat: false,
                                    ..
                                } => Some(*key),
                                _ => None,
                            })
                        })
                    {
                        if key != Key::Escape {
                            if let Some(other) = self.bindings.iter().position(|v| v == key.name())
                            {
                                self.bindings.swap(index, other);
                            } else {
                                self.bindings[index] = key.name().into();
                            }
                        }
                        self.waiting = None;
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Restore defaults").clicked() {
                            *self = Self::default();
                        }
                        if ui.button("Done").clicked() {
                            self.waiting = None;
                            done = true;
                        }
                    });
                });
            });
        done
    }
}

#[test]
fn saves_looks_and_clamps_the_view_on_old_or_edited_profiles() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("preferences.json");
    fs::write(&path, r#"{"music":0.1}"#).unwrap();
    let mut prefs = Preferences::load(root.path());
    assert_eq!(prefs.view_chunks, 8);
    assert_eq!(prefs.world_resolution, 100);
    assert!(prefs.skin.is_empty());
    assert_eq!(prefs.music, 0.1);
    prefs.skin = "Dawn.png".into();
    prefs.view_chunks = 99;
    prefs.world_resolution = 75;
    prefs.save(root.path()).unwrap();
    let restored = Preferences::load(root.path());
    assert_eq!(restored.view_chunks, 12);
    assert_eq!(restored.world_resolution, 75);
    assert_eq!(restored.skin, "Dawn.png");
}
