use super::*;

impl Editor {
    pub(super) fn toolbar(&mut self, ui: &mut Ui, pack_path: Option<&Path>) -> Tab {
        let mut tab = Tab::Scripts;
        let working = self.working();
        // A frame in flight is normal playback, so never dim the toolbar for it.
        let ready = self.playback.is_some() && !working;
        ui.horizontal_wrapped(|ui| {
            if ui.available_width() < 970. {
                ui.spacing_mut().button_padding.x = 6.;
                ui.spacing_mut().item_spacing.x = 5.;
            }
            ui.add_enabled_ui(!working, |ui| {
                tab = Tab::Scripts.selector(ui);
                ui.separator();
                if ui
                    .button("New")
                    .on_hover_text("Start a shot with a log and a moving camera")
                    .clicked()
                {
                    self.open_example("Untitled", STARTER.into());
                }
                ui.menu_button("Examples", |ui| {
                    for &(_, name, text) in EXAMPLES {
                        if ui.button(name).clicked() {
                            self.open_example(name, text.into());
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
                let menu = ui.menu_button("Export", |ui| {
                    for (label, selection) in [
                        ("Full film", Selection::default()),
                        (
                            "WebM + frames · FFmpeg",
                            Selection {
                                webm: true,
                                ..Default::default()
                            },
                        ),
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
                // Freeze the frame while its export menu is open.
                if menu.inner.is_some() {
                    self.playing = false;
                }
            });
            ui.add_enabled_ui(!working, |ui| {
                self.agent_menu(ui, pack_path);
                if let Some(action) = pack::menu(ui, pack_path.is_some()) {
                    self.terrain = Some(action);
                }
            });
            if ui.button("Help").clicked() {
                self.help = true;
            }
        });
        tab
    }
}

fn dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("RustCraft shot scripts", &["shot"])
}
