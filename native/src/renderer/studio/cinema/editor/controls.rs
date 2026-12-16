use super::*;

impl Editor {
    pub(super) fn toolbar(&mut self, ui: &mut Ui, custom: bool) -> bool {
        let mut back = false;
        let working = self.working();
        let ready = self.playback.as_ref().is_some_and(|p| !p.busy);
        ui.horizontal_wrapped(|ui| {
            back = ui
                .add_enabled(!working, egui::Button::new("‹  Items"))
                .clicked();
            ui.heading("Shot scripts");
            ui.separator();
            ui.add_enabled_ui(!working, |ui| {
                if ui
                    .button("New")
                    .on_hover_text("Start a shot with a log and a moving camera")
                    .clicked()
                {
                    self.replace(Document {
                        title: "Untitled".into(),
                        text: STARTER.into(),
                    });
                }
                ui.menu_button("Examples", |ui| {
                    for (name, text) in [
                        ("Workshop", WORKSHOP),
                        ("Homecoming", DOORWAY),
                        ("Before Nightfall", HERO),
                        ("Gallery", GALLERY),
                    ] {
                        if ui.button(name).clicked() {
                            self.replace(Document {
                                title: name.into(),
                                text: text.into(),
                            });
                            ui.close_menu();
                        }
                    }
                });
                if ui.button("Open…").clicked()
                    && let Some(path) = dialog().pick_file()
                {
                    self.open(&path);
                }
                if ui.button("Save as…").clicked()
                    && let Some(path) = dialog()
                        .set_file_name(
                            self.doc.title.trim_end_matches(".shot").to_owned() + ".shot",
                        )
                        .save_file()
                {
                    self.note = self
                        .save(&path)
                        .map(|_| format!("Saved {}", path.display()))
                        .map_err(|e| format!("{e:#}"));
                }
                if ui
                    .button(RichText::new("Apply").color(MINT))
                    .on_hover_text("Compile and preview  ·  Ctrl/Cmd + Enter")
                    .clicked()
                {
                    self.reload();
                }
            });
            ui.add_enabled_ui(ready, |ui| {
                if ui
                    .button("Check all")
                    .on_hover_text("Rehearse every frame and test camera clearance")
                    .clicked()
                {
                    self.request(Request::Check);
                }
                let prepared = self.playback.as_ref().is_some_and(|p| p.prepared);
                let label = if prepared { "Prepared" } else { "Prepare" };
                if ui
                    .add_enabled(!prepared, egui::Button::new(label))
                    .on_hover_text("Render a temporary preview for smooth playback and seeking")
                    .clicked()
                {
                    self.request(Request::Prepare);
                }
                ui.menu_button("Export", |ui| {
                    for (label, selection) in [
                        ("Full film", Selection::default()),
                        (
                            "MP4 + frames · FFmpeg",
                            Selection {
                                mp4: true,
                                ..Default::default()
                            },
                        ),
                        (
                            "Current frame",
                            Selection {
                                range: Some((self.number, self.number)),
                                ..Default::default()
                            },
                        ),
                        (
                            "Preview film · 640 px",
                            Selection {
                                preview: true,
                                ..Default::default()
                            },
                        ),
                    ] {
                        if ui.button(label).clicked() {
                            ui.close_menu();
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title("Choose an empty folder for the PNG sequence")
                                .pick_folder()
                            {
                                self.request(Request::Export(selection, path));
                            }
                        }
                    }
                });
            });
            ui.add_enabled_ui(!working, |ui| {
                if let Some(action) = pack::menu(ui, custom) {
                    self.terrain = Some(action);
                }
            });
            if ui.button("Help").clicked() {
                self.help = true;
            }
        });
        back
    }
}

fn dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("RustCraft shot scripts", &["shot"])
}
