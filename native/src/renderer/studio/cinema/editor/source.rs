use super::*;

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
        ui.separator();
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let w = ui.available_width();
                let height = ui.available_height();
                let font = FontId::monospace(13.);
                let line_height = ui.fonts(|f| f.row_height(&font));
                let at = ui.cursor().min;
                let lines = self.doc.text.lines().count().max(1);
                let gutter = if lines < 1000 { 36. } else { 58. };
                let clip = ui.clip_rect();
                if let Some(n) = line {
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
                        (n + 1).to_string(),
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
                        egui::TextEdit::multiline(&mut self.doc.text)
                            .code_editor()
                            .font(font.clone())
                            .frame(false)
                            .margin(0.)
                            .min_size(vec2((w - gutter).max(80.), height))
                            .char_limit(script::MAX_SOURCE)
                            .layouter(&mut layouter),
                    );
                    if response.changed() {
                        self.playback = None;
                        self.playing = false;
                        self.note = Ok("Draft changed. Apply to preview.".into());
                    }
                });
            });
    }
}
