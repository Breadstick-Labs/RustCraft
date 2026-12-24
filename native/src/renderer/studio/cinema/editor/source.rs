use super::*;

// A single egui galley for a generated script can cost far more memory
// than the scene. Keep editing local, while Apply and Save see all bytes.
pub(super) struct Pages {
    starts: Vec<(usize, usize)>,
    current: usize,
    revision: u64,
}

impl Pages {
    pub(super) fn new(source: &str) -> Self {
        let mut starts = vec![(0, 1)];
        let mut byte = 0;
        let mut line = 1;
        while source.len() - byte > 64 * 1024 {
            let limit = source.floor_char_boundary(byte + 64 * 1024);
            let chunk = &source[byte..limit];
            let len = chunk.rfind('\n').map_or(chunk.len(), |i| i + 1);
            line += chunk[..len].matches('\n').count();
            byte += len;
            starts.push((byte, line));
        }
        // An undo record belongs to exactly one partition of one document.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self {
            starts,
            current: 0,
            revision: NEXT.fetch_add(1, Ordering::Relaxed),
        }
    }

    fn range(&self, source: &str) -> std::ops::Range<usize> {
        self.starts[self.current].0
            ..self
                .starts
                .get(self.current + 1)
                .map_or(source.len(), |p| p.0)
    }

    // Keep the same bytes on either side of the edit. Repartitioning at
    // every keystroke would feed a different slice into the page's undo stack.
    fn replace(&mut self, source: &mut String, text: &str) -> Result<()> {
        let range = self.range(source);
        capacity::source_size(source.len() - range.len() + text.len())?;
        let old = source[range.clone()].matches('\n').count();
        let new = text.matches('\n').count();
        source.replace_range(range.clone(), text);
        if text.len() > 96 * 1024 {
            *self = Self::new(source);
            self.current = self
                .starts
                .partition_point(|&(offset, _)| offset <= range.start)
                - 1;
        } else {
            for (offset, line) in &mut self.starts[self.current + 1..] {
                *offset = *offset - range.len() + text.len();
                *line = *line - old + new;
            }
        }
        Ok(())
    }

    pub(super) fn show(&mut self, line: usize) {
        self.current = self
            .starts
            .partition_point(|&(_, n)| n < line)
            .saturating_sub(1);
        if self
            .starts
            .get(self.current + 1)
            .is_some_and(|&(_, n)| n == line)
        {
            self.current += 1;
        }
    }
}

impl Editor {
    pub(super) fn source(&mut self, ui: &mut Ui, working: bool) {
        let line = self.playback.as_ref().map(|p| {
            let (index, local) = p.film.locate(self.number);
            let shot = &p.film.shots[index];
            shot.markers
                .range(..=local)
                .next_back()
                .map_or(shot.line, |(_, v)| v.0)
        });
        let mut reveal = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("SCRIPT").small().color(MINT));
            let dirty = if self.doc.text == self.saved {
                ""
            } else {
                " •"
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(n) = line {
                    reveal = ui
                        .small_button(format!("Show line {n}"))
                        .on_hover_text("Scroll to the current shot or its most recent cue")
                        .clicked();
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(format!("{}{dirty}", self.doc.title)).truncate());
                });
            });
        });
        if self.pages.starts.len() > 1 {
            if reveal && let Some(n) = line {
                self.pages.show(n);
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.pages.current > 0, egui::Button::new("Previous"))
                    .clicked()
                {
                    self.pages.current -= 1;
                }
                let mut page = self.pages.current + 1;
                ui.add(
                    egui::DragValue::new(&mut page)
                        .range(1..=self.pages.starts.len())
                        .prefix("Page "),
                );
                self.pages.current = page - 1;
                ui.label(format!("of {}", self.pages.starts.len()));
                if ui
                    .add_enabled(page < self.pages.starts.len(), egui::Button::new("Next"))
                    .clicked()
                {
                    self.pages.current += 1;
                }
            });
        }
        let page = self.pages.current;
        let first = self.pages.starts[page].1;
        let range = self.pages.range(&self.doc.text);
        let mut text = self.doc.text[range].to_owned();
        let line = line.and_then(|n| n.checked_sub(first)).map(|n| n + 1);
        ui.separator();
        egui::ScrollArea::both()
            .id_salt(("script", self.pages.revision, page))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let w = ui.available_width();
                let height = ui.available_height();
                let font = FontId::monospace(13.);
                let line_height = ui.fonts(|f| f.row_height(&font));
                let at = ui.cursor().min;
                let lines = text.lines().count().max(1);
                let gutter = if first + lines <= 1000 { 36. } else { 82. };
                let clip = ui.clip_rect();
                if let Some(n) = line.filter(|&n| n <= lines) {
                    let start = at + vec2(0., (n - 1) as f32 * line_height);
                    let highlight = egui::Rect::from_min_size(start, vec2(w, line_height));
                    ui.painter().rect_filled(highlight, 1., SELECTED);
                    if reveal {
                        ui.scroll_to_rect(
                            egui::Rect::from_min_size(start, vec2(1., line_height)),
                            Some(egui::Align::Center),
                        );
                    }
                }
                for n in (((clip.top() - at.y) / line_height).max(0.) as usize)
                    ..lines.min(((clip.bottom() - at.y) / line_height).ceil() as usize + 1)
                {
                    ui.painter().text(
                        at + vec2(gutter - 8., n as f32 * line_height),
                        egui::Align2::RIGHT_TOP,
                        (first + n).to_string(),
                        font.clone(),
                        if line == Some(n + 1) { MINT } else { SOFT },
                    );
                }
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    ui.add_space(gutter);
                    let mut layouter = |ui: &Ui, source: &str, _: f32| {
                        let mut job = egui::text::LayoutJob::default();
                        let mut color = |text: &str, c| {
                            job.append(text, 0., egui::TextFormat::simple(font.clone(), c))
                        };
                        for line in source.split_inclusive('\n') {
                            let token = line.split_whitespace().next().unwrap_or("");
                            let cut = line.find(token).unwrap_or(0) + token.len();
                            if token.starts_with("//") {
                                color(line, SOFT);
                            } else if token == "at" {
                                color(&line[..cut], MINT);
                                let rest = line[cut..].trim_start();
                                let when = rest.split_whitespace().next().unwrap_or("");
                                let end = line.len() - rest.len() + when.len();
                                color(&line[cut..end], GOLD);
                                let rest = line[end..].trim_start();
                                let cmd = rest.split_whitespace().next().unwrap_or("");
                                let tail = line.len() - rest.len() + cmd.len();
                                color(&line[end..tail], MINT);
                                color(&line[tail..], Color32::from_gray(223));
                            } else {
                                color(&line[..cut], if token == "shot" { GOLD } else { MINT });
                                color(&line[cut..], Color32::from_gray(223));
                            }
                        }
                        ui.fonts(|f| f.layout_job(job))
                    };
                    let response = ui.add_enabled(
                        !working,
                        egui::TextEdit::multiline(&mut text)
                            .id_salt(("lines", self.pages.revision, page))
                            .code_editor()
                            .font(font.clone())
                            .frame(false)
                            .margin(0.)
                            .min_size(vec2((w - gutter).max(80.), height))
                            .layouter(&mut layouter),
                    );
                    if response.changed() {
                        if let Err(err) = self.pages.replace(&mut self.doc.text, &text) {
                            self.note = Err(err.to_string());
                            return;
                        }
                        self.playback = None;
                        self.playing = false;
                        self.note = Ok("Draft changed. Apply to preview.".into());
                    }
                });
            });
    }
}

#[test]
fn source_pages_round_trip_utf8_and_reveal_the_active_line() {
    let text = format!(
        "{}{}{}",
        "// walk 🦊\n".repeat(60000),
        "// path ☀".repeat(10000),
        "\nshot Second 1\n"
    );
    let mut pages = Pages::new(&text);
    let mut total = String::new();
    for i in 0..pages.starts.len() {
        pages.current = i;
        let page = &text[pages.range(&text)];
        assert!(page.len() <= 64 * 1024);
        total.push_str(page);
    }
    assert_eq!(total, text);
    pages.show(60002);
    assert!(text[pages.range(&text)].contains("shot Second"));
    pages.show(1);
    assert_eq!(pages.current, 0);
}

#[test]
fn revising_a_full_page_does_not_steal_or_duplicate_the_next_line() {
    let notes = "// a\n".repeat(13107);
    let tail = "shot Second 1\n";
    let mut text = format!("{notes}{tail}");
    let mut pages = Pages::new(&text);
    for edited in [
        format!("// more\n{notes}"),
        "// short\n".into(),
        notes.clone(),
    ] {
        pages.replace(&mut text, &edited).unwrap();
        assert_eq!(&text[pages.range(&text)], edited);
        assert_eq!(text, format!("{edited}{tail}"));
        pages.show(edited.lines().count() + 1);
        assert_eq!(&text[pages.range(&text)], tail);
        pages.show(1);
    }
    pages.replace(&mut text, &notes.repeat(5)).unwrap();
    assert_eq!(text, format!("{}{tail}", notes.repeat(5)));
    assert!(pages.starts.len() >= 5);
}
