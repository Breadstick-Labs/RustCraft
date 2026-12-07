use eframe::egui::{self, Key};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub field_of_view: f32,
    pub sensitivity: f32,
    pub gui_scale: f32,
    pub sound: f32,
    pub music: f32,
    pub invert_y: bool,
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
            sound: 0.7,
            music: 0.35,
            invert_y: false,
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
        s.field_of_view = s.field_of_view.clamp(45., 110.);
        s.sensitivity = s.sensitivity.clamp(0.15, 3.);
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
    pub fn panel(&mut self, ctx: &egui::Context) -> bool {
        let mut done = false;
        egui::Window::new("Settings")
            .collapsible(false)
            .resizable(true)
            .max_height(ctx.screen_rect().height() * 0.86)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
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
                    ui.add(egui::Slider::new(&mut self.sound, 0.0..=1.0).text("Sound"));
                    ui.add(egui::Slider::new(&mut self.music, 0.0..=1.0).text("Music"));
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
