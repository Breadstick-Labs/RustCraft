use super::*;

impl Editor {
    pub(super) fn toolbar(
        &mut self,
        ui: &mut Ui,
        pack_path: Option<&Path>,
        skins: bool,
        look: Look,
    ) -> Tab {
        let mut tab = Tab::Scripts;
        let working = self.working();
        // A frame in flight is normal playback, so never dim the toolbar for it.
        let ready = self.playback.is_some() && !working;
        ui.horizontal_wrapped(|ui| {
            let compact = ui.available_width() < 1080.;
            if compact {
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
                ui.spacing_mut().item_spacing.x = 2.;
                if ui
                    .add(egui::Button::new(RichText::new("Export…").strong().color(INK)).fill(MINT))
                    .on_hover_text("Save a WebM video at the script’s resolution and frame rate")
                    .clicked()
                {
                    self.export_movie(movie::Format::WebM);
                }
                let menu = ui.menu_button(RichText::new("⏷").color(MINT), |ui| {
                    ui.set_min_width(172.);
                    for (label, format) in [
                        ("WebM video…", movie::Format::WebM),
                        ("MP4 video…", movie::Format::Mp4),
                    ] {
                        if ui.button(label).clicked() {
                            ui.close_menu();
                            self.export_movie(format);
                        }
                    }
                    ui.separator();
                    ui.weak("Frame folders");
                    for (label, selection) in [
                        ("PNG sequence…", Selection::default()),
                        (
                            "Current frame…",
                            Selection {
                                range: Some((self.number, self.number)),
                                ..Default::default()
                            },
                        ),
                        (
                            "Preview PNGs · 640 px…",
                            Selection {
                                preview: true,
                                ..Default::default()
                            },
                        ),
                    ] {
                        if ui.button(label).clicked() {
                            ui.close_menu();
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title("Choose an empty folder for PNGs and the script")
                                .pick_folder()
                            {
                                self.request(Request::Export(selection, path));
                            }
                        }
                    }
                });
                menu.response
                    .on_hover_text("More export options · MP4 or PNG frames");
                if menu.inner.is_some() {
                    self.playing = false;
                }
            });
            if compact {
                ui.end_row();
            }
            ui.add_enabled_ui(!working, |ui| {
                if ui
                    .button("Pack changes…")
                    .on_hover_text("Change the look at the playhead or bind a terrain PNG")
                    .clicked()
                    && let Err(err) = self.open_changes()
                {
                    self.note = Err(format!("{err:#}"));
                }
                self.agent_menu(ui, pack_path, look);
                if let Some(action) = pack::menu(ui, pack_path.is_some(), skins, look) {
                    self.terrain = Some(action);
                }
            });
            if ui.button("Help").clicked() {
                self.help = true;
            }
        });
        tab
    }

    fn export_movie(&mut self, format: movie::Format) {
        self.playing = false;
        if let Err(e) = movie::Encoder::find(format) {
            self.note = Err(format!("{e:#}"));
            return;
        }
        let mut dialog = rfd::FileDialog::new()
            .set_title(format!("Export {} video", format.name()))
            .set_can_create_directories(true)
            .add_filter(format!("{} video", format.name()), &[format.extension()])
            .set_file_name(self.movie_name(format));
        if let Some(dir) = self.movie_dir.as_ref().filter(|d| d.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.save_file() {
            match movie::Destination::from_dialog(path, format) {
                Ok(dest) => {
                    self.movie_dir = dest.path.parent().map(Path::to_owned);
                    self.request(Request::Movie(dest));
                }
                Err(err) => self.note = Err(format!("{err:#}")),
            }
        }
    }

    pub(super) fn movie_name(&self, format: movie::Format) -> String {
        let title = Path::new(&self.doc.title);
        let stem = if title
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("shot"))
        {
            title.file_stem().and_then(|s| s.to_str()).unwrap_or("Film")
        } else {
            &self.doc.title
        };
        format!("{stem}.{}", format.extension())
    }
}

fn dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("RustCraft shot scripts", &["shot"])
}
