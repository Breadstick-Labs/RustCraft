//! Keep the ordinary line-oriented script as the only saved timeline.
use super::*;
use packs::Mode;

pub(super) struct Dialog {
    film: Arc<Script>,
    index: usize,
    frame: u32,
    target: String,
    mode: Mode,
    duration: u32,
    alias: String,
    error: String,
}

impl Dialog {
    fn select(&mut self, frame: u32) {
        self.frame = frame;
        self.error.clear();
        if let Some(cue) = self.film.shots[self.index].packs.0.get(&frame) {
            self.target.clone_from(&cue.name);
            self.mode = cue.mode;
            self.duration = cue.duration.max(2);
        }
    }

    fn edit(&self, source: &str, remove: bool) -> Result<(String, usize)> {
        let shot = &self.film.shots[self.index];
        let cue = shot.packs.0.get(&self.frame);
        ensure!(!remove || cue.is_some(), "No pack change at this frame");
        let line = cue.map_or_else(
            || {
                self.film
                    .shots
                    .get(self.index + 1)
                    .map_or_else(|| source.lines().count() + 1, |next| next.line)
            },
            |cue| cue.line,
        );
        let mut text = source.to_owned();
        let start: usize = source
            .split_inclusive('\n')
            .take(line - 1)
            .map(str::len)
            .sum();
        let end = start
            + source[start..]
                .split_inclusive('\n')
                .next()
                .map_or(0, str::len);
        if remove {
            text.replace_range(start..end, "");
        } else {
            let mut command = format!("at {} pack {} {}", self.frame, self.target, self.mode.key());
            if self.mode != Mode::Instant {
                command.push_str(&format!(" {}", self.duration));
            }
            if cue.is_some() {
                let row = source[start..end].split("//").next().unwrap();
                let offset = start + row.len() - row.trim_start().len();
                text.replace_range(offset..start + row.trim_end().len(), &command);
            } else {
                let newline = if source.contains("\r\n") {
                    "\r\n"
                } else {
                    "\n"
                };
                if start == source.len() && !source.ends_with('\n') {
                    command.insert_str(0, newline);
                }
                command.push_str(newline);
                text.insert_str(start, &command);
            }
        }
        // An overlap, overflow or bad duration leaves the draft untouched.
        Script::parse(&text)?;
        Ok((text, line))
    }

    fn show(&mut self, ui: &mut Ui, editor: &mut Editor) -> Result<bool> {
        ui.set_width(440.);
        ui.heading("Pack changes");
        let shot = &self.film.shots[self.index];
        let last = shot.length - 1;
        let mut frame = self.frame;
        ui.horizontal_wrapped(|ui| {
            ui.label(&shot.name);
            ui.separator();
            ui.label("Local frame");
            ui.add(egui::DragValue::new(&mut frame).range(0..=last));
            ui.colored_label(SOFT, format!("of {last}"));
            if !shot.packs.0.is_empty() {
                ui.menu_button("Go to change", |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(180.)
                        .show(ui, |ui| {
                            for (&n, cue) in &shot.packs.0 {
                                if ui
                                    .selectable_label(n == frame, format!("{n}   {}", cue.name))
                                    .clicked()
                                {
                                    frame = n;
                                    ui.close_menu();
                                }
                            }
                        });
                });
            }
        });
        if self.frame != frame {
            self.select(frame);
        }
        let shot = &self.film.shots[self.index];
        let existing = shot.packs.0.contains_key(&frame);
        ui.horizontal(|ui| {
            ui.label("Target");
            egui::ComboBox::from_id_salt("pack")
                .width(260.)
                .selected_text(&self.target)
                .show_ui(ui, |ui| {
                    for name in editor.library.names() {
                        ui.selectable_value(&mut self.target, name.to_owned(), name);
                    }
                });
        });
        ui.horizontal(|ui| {
            for (mode, label) in
                Mode::ALL
                    .into_iter()
                    .zip(["Instant", "Swipe Left", "Swipe Right", "Diagonal"])
            {
                ui.selectable_value(&mut self.mode, mode, label);
            }
        });
        let room = self.mode == Mode::Instant || last - frame >= 2;
        if !room {
            ui.colored_label(
                Color32::LIGHT_RED,
                "A swipe needs two more frames. Choose an earlier start or Instant.",
            );
        } else if self.mode != Mode::Instant {
            ui.horizontal(|ui| {
                ui.label("Duration");
                ui.add(
                    egui::DragValue::new(&mut self.duration)
                        .range(2..=last.saturating_sub(frame).max(2))
                        .suffix(" frames"),
                );
                ui.colored_label(
                    SOFT,
                    format!(
                        "Fully visible at {}",
                        u64::from(frame) + u64::from(self.duration)
                    ),
                );
            });
        }
        ui.colored_label(
            SOFT,
            match self.mode {
                Mode::Instant => "The new pack fills the screen on the selected frame.",
                Mode::Left => "The new pack enters from the right edge and moves left.",
                Mode::Right => "The new pack enters from the left edge and moves right.",
                Mode::Diagonal => "Reveal from top left to bottom right.",
            },
        );
        ui.separator();
        ui.label("Named PNGs for this Studio session");
        let known = editor.library.names().any(|name| name == self.target);
        if !known {
            ui.colored_label(
                Color32::LIGHT_RED,
                format!("Bind a PNG for '{}'.", self.target),
            );
        }
        ui.horizontal(|ui| -> Result<()> {
            ui.add(
                egui::TextEdit::singleline(&mut self.alias)
                    .hint_text("Pack name")
                    .desired_width(190.)
                    .char_limit(48),
            );
            let replace = editor.library.files.contains_key(&self.alias);
            if ui
                .button(if replace {
                    "Replace PNG…"
                } else {
                    "Bind PNG…"
                })
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Terrain atlas", &["png"])
                    .pick_file()
            {
                editor.library.load(&self.alias, path)?;
                self.target.clone_from(&self.alias);
                self.error.clear();
                editor.reload();
            }
            Ok(())
        })
        .inner?;
        if let Some((path, _)) = editor.library.files.get(&self.target) {
            ui.colored_label(SOFT, path.file_name().unwrap_or_default().to_string_lossy())
                .on_hover_text(path.display().to_string());
        }
        ui.colored_label(
            SOFT,
            "Each shot starts with current, the selected terrain and look.",
        );
        if !self.error.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &self.error);
        }
        ui.separator();
        let mut close = false;
        let mut action = None;
        ui.horizontal(|ui| {
            let label = if existing {
                "Update change"
            } else {
                "Add change"
            };
            if ui
                .add_enabled(
                    known && room,
                    egui::Button::new(RichText::new(label).color(INK)).fill(MINT),
                )
                .clicked()
            {
                action = Some(false);
            }
            if existing && ui.button("Remove change").clicked() {
                action = Some(true);
            }
            close = ui.button("Close").clicked();
        });
        if let Some(remove) = action {
            let (text, line) = self.edit(&editor.doc.text, remove)?;
            editor.pages = source::Pages::new(&text);
            editor.pages.show(line);
            editor.doc.text = text;
            editor.number = self.film.number(shot, self.frame);
            editor.reload();
            close = true;
        }
        Ok(close)
    }
}

impl Editor {
    pub(super) fn open_changes(&mut self) -> Result<()> {
        self.playing = false;
        let film = match &self.playback {
            Some(p) if !self.apply => p.film.clone(),
            _ => Arc::new(Script::parse(&self.doc.text)?),
        };
        let (index, frame) = film.locate(self.number.min(film.length - 1));
        let alias = film
            .shots
            .iter()
            .flat_map(|s| s.packs.0.values())
            .find(|c| !self.library.names().any(|n| n == c.name))
            .map(|c| c.name.clone())
            .unwrap_or_default();
        let mut dialog = Dialog {
            film,
            index,
            frame,
            target: "storybook".into(),
            mode: Mode::Instant,
            duration: 12,
            alias,
            error: String::new(),
        };
        dialog.select(frame);
        self.changes = Some(dialog);
        Ok(())
    }

    pub(super) fn pack_changes(&mut self, ctx: &egui::Context) {
        if let Some(mut dialog) = self.changes.take() {
            let response = egui::Modal::new("pack changes".into()).show(ctx, |ui| {
                dialog.show(ui, self).unwrap_or_else(|e| {
                    dialog.error = format!("{e:#}");
                    false
                })
            });
            if !response.inner && !response.should_close() {
                self.changes = Some(dialog);
            }
        }
    }
}

#[test]
fn change_lines_preserve_comments_other_cues_and_rotated_shot_boundaries() -> Result<()> {
    let source = format!("film 1\r\nstart 8\r\n{}",
        ["East", "West"].map(|s| format!("shot {s} 12\r\nworld 1 8 92 8 1\r\ncamera 0,2,5 | 0,1,0 | 45\r\nat 4 expect 0 0 0 Air\r\n")).concat()
    ).replace("shot West", "  at 4 pack classic instant  // 雪\r\nshot West");
    let mut e = Editor::new();
    e.doc.text = source.clone();
    e.number = 20;
    e.open_changes()?;
    let mut changes = e.changes.take().unwrap();
    assert_eq!(changes.frame, 4);
    assert_eq!(changes.target, "classic");
    changes.target = "storybook".into();
    changes.mode = Mode::Diagonal;
    changes.duration = 6;
    let text = changes.edit(&source, false)?.0;
    assert_eq!(
        text,
        source.replace("classic instant", "storybook diagonal 6")
    );
    let removed = changes.edit(&source, true)?.0;
    assert_eq!(
        removed,
        source.replace("  at 4 pack classic instant  // 雪\r\n", "")
    );
    changes.select(2);
    assert!(changes.edit(&source, false).is_err());
    changes.duration = 2;
    changes.select(7);
    let (added, line) = changes.edit(&source, false)?;
    assert_eq!(line, 8);
    assert!(added.contains("雪\r\nat 7 pack storybook diagonal 2\r\nshot West"));
    e.doc.text = source.trim_end().to_owned();
    e.number = 9;
    e.open_changes()?;
    let west = e.changes.take().unwrap();
    assert_eq!(west.index, 1);
    assert!(
        west.edit(&e.doc.text, false)?
            .0
            .ends_with("Air\r\nat 5 pack storybook instant\r\n")
    );
    Ok(())
}
