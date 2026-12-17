//! Hold edits locally until the world confirms each line. Only one write
//! may be in flight, including when Done saves several rows on a slow host.
use eframe::egui::{self, Color32, Key};
use rustcraft_survival::{
    furnishings::Furnishings,
    life::{Cell, Command},
};

#[derive(Default)]
pub struct Inscription {
    target: Option<Cell>,
    row: usize,
    original: [String; 4],
    draft: [String; 4],
    pending: Option<(usize, f64)>,
    finishing: bool,
    closing: bool,
    confirm_discard: bool,
    retry: bool,
}

fn valid(line: &str) -> bool {
    line.chars().count() <= 15 && !line.chars().any(char::is_control)
}

impl Inscription {
    pub fn reset(&mut self) {
        if self.target.is_some() {
            *self = Self::default();
        }
    }

    fn sync(&mut self, p: Cell, lines: &[String; 4], now: f64) {
        if self.target != Some(p) {
            *self = Self {
                target: Some(p),
                original: lines.clone(),
                draft: lines.clone(),
                ..Default::default()
            };
            return;
        }
        if let Some((row, then)) = self.pending {
            if lines[row] == self.draft[row] {
                self.pending = None;
                self.retry = false;
            } else if lines[row] != self.original[row] || now - then >= 3. {
                self.pending = None;
                self.finishing = false;
                self.retry = true;
                self.row = row;
            }
        }
        for (i, live) in lines.iter().enumerate() {
            if self.draft[i] == self.original[i] || self.draft[i] == *live {
                self.original[i].clone_from(live);
                self.draft[i].clone_from(live);
            }
        }
    }

    fn next(&mut self, lines: &[String; 4], now: f64, save: bool) -> Option<Command> {
        if self.pending.is_some() || self.closing {
            return None;
        }
        if self.finishing {
            let Some(row) = (0..4).find(|&i| self.draft[i] != self.original[i]) else {
                self.closing = true;
                return Some(Command::Close);
            };
            self.row = row;
        } else if !save {
            return None;
        }
        let row = self.row;
        let line = &self.draft[row];
        if !valid(line) || lines[row] != self.original[row] || line == &lines[row] {
            self.finishing = false;
            return None;
        }
        let pack = |value: &str| {
            let mut chars = ['\0'; 15];
            for (dest, c) in chars.iter_mut().zip(value.chars()) {
                *dest = c;
            }
            chars
        };
        self.pending = Some((row, now));
        self.retry = false;
        Some(Command::EditSign {
            row: row as u8,
            expected: pack(&self.original[row]),
            text: pack(line),
        })
    }

    pub fn panel(&mut self, ctx: &egui::Context, p: Cell, marks: &Furnishings) -> Option<Command> {
        let lines = marks.signs.get(&p).cloned().unwrap_or_default();
        let now = ctx.input(|i| i.time);
        self.sync(p, &lines, now);
        if self.closing {
            return None;
        }
        let mut save = false;
        let mut discard = false;
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.draft == self.original {
                self.finishing = true;
            } else {
                self.confirm_discard = true;
            }
        }
        crate::game_app::dialog(ctx, "Edit sign", 354., |ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    for i in 0..4 {
                        let changed = if self.draft[i] != self.original[i] {
                            "*"
                        } else {
                            ""
                        };
                        ui.selectable_value(&mut self.row, i, format!("Line {}{changed}", i + 1));
                    }
                });
                let row = self.row;
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.draft[row])
                        .id(egui::Id::new(("sign_line", p, row)))
                        .desired_width(f32::INFINITY),
                );
                if field.changed() {
                    self.retry = false;
                    self.confirm_discard = false;
                }
                let enter = field.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter));
                let conflict = self.original[row] != lines[row];
                let fits = valid(&self.draft[row]);
                if conflict {
                    ui.colored_label(Color32::YELLOW, format!("Sign changed to “{}”", lines[row]));
                    ui.horizontal(|ui| {
                        if ui.button("Use sign text").clicked() {
                            self.draft[row].clone_from(&lines[row]);
                            self.original[row].clone_from(&lines[row]);
                        }
                        if ui.button("Keep my edit").clicked() {
                            self.original[row].clone_from(&lines[row]);
                        }
                    });
                } else if !fits {
                    ui.colored_label(Color32::LIGHT_RED, "Use up to 15 characters on one line.");
                } else if self.retry {
                    ui.colored_label(
                        Color32::YELLOW,
                        "Save unconfirmed. Check your aim and retry.",
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    let can_save = fits && !conflict;
                    save = ui
                        .add_enabled(
                            can_save && self.draft[row] != self.original[row],
                            egui::Button::new("Save line"),
                        )
                        .clicked()
                        || (enter && can_save);
                    if ui
                        .add_enabled(can_save, egui::Button::new("Done"))
                        .clicked()
                    {
                        self.finishing = true;
                    }
                    if self.draft != self.original && ui.button("Cancel").clicked() {
                        self.confirm_discard = true;
                    }
                });
                if self.confirm_discard && self.draft != self.original {
                    ui.label("Done saves all edits. Discard unsaved lines?");
                    ui.horizontal(|ui| {
                        discard = ui.button("Discard").clicked();
                        if ui.button("Keep editing").clicked() {
                            self.confirm_discard = false;
                        }
                    });
                }
            });
            if let Some((i, _)) = self.pending {
                ui.label(format!("Saving line {}…", i + 1));
            }
            let pad = (ui.available_width() - 280.).max(0.) * 0.5;
            ui.horizontal(|ui| {
                ui.add_space(pad);
                egui::Frame::new()
                    .fill(Color32::from_rgb(133, 86, 52))
                    .stroke(egui::Stroke::new(2_f32, Color32::from_rgb(73, 44, 35)))
                    .inner_margin(5)
                    .show(ui, |ui| {
                        ui.set_width(256.);
                        ui.vertical_centered(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.;
                            for (i, line) in self.draft.iter().enumerate() {
                                let color = if self.row == i {
                                    Color32::from_rgb(255, 225, 139)
                                } else {
                                    Color32::WHITE
                                };
                                ui.colored_label(
                                    color,
                                    egui::RichText::new(line.chars().take(15).collect::<String>())
                                        .monospace()
                                        .size(16.),
                                );
                            }
                        });
                    });
            });
        });
        if discard {
            self.closing = true;
            return Some(Command::Close);
        }
        self.next(&lines, now, save)
    }
}

#[cfg(test)]
mod tests;
