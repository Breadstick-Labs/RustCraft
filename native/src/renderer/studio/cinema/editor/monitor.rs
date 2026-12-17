use super::*;

impl Editor {
    pub(super) fn monitor(&mut self, ui: &mut Ui) {
        let Some(p) = &mut self.playback else {
            ui.centered_and_justified(|ui| ui.label("Apply the script to see the scene here."));
            return;
        };
        let film = &p.film;
        let displayed = if self.playing {
            p.shown.as_ref().map_or(self.number, |s| s.0)
        } else {
            self.number
        };
        let (i, local) = film.locate(displayed);
        let shot = &film.shots[i];
        ui.horizontal_wrapped(|ui| {
            ui.heading(&shot.name);
            ui.label(
                RichText::new(format!(
                    "{} × {}   ·   {} fps   ·   {:.2} s",
                    film.size[0],
                    film.size[1],
                    film.fps,
                    film.length as f64 / f64::from(film.fps)
                ))
                .color(SOFT),
            );
        });
        let (rect, _) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                (ui.available_height() - 166.).max(140.),
            ),
            egui::Sense::hover(),
        );
        ui.painter().rect_filled(rect, 3., INK);
        if let Some((_, image, _, _)) = &p.shown {
            let size = image.size_vec2();
            let scale = (rect.width() / size.x).min(rect.height() / size.y);
            ui.painter().image(
                image.id(),
                egui::Rect::from_center_size(rect.center(), size * scale),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        if p.shown.is_none()
            || (!self.playing && p.shown.as_ref().is_some_and(|s| s.0 != self.number))
        {
            let badge = egui::Rect::from_center_size(rect.center(), vec2(166., 32.));
            ui.painter().rect_filled(badge, 4., INK);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("Rendering frame {}", self.number),
                FontId::proportional(14.),
                MINT,
            );
        }
        if let Some((n, total)) = p.progress {
            let cancelling = p.worker.cancel.load(Ordering::Relaxed);
            let cancel = if let Some(name) = &p.movie {
                movie_progress(ui, name, n, total, cancelling)
            } else {
                ui.horizontal(|ui| {
                    let stop = ui.add_enabled(!cancelling, egui::Button::new("Cancel"));
                    let label = if cancelling {
                        "Cancelling…".into()
                    } else if total == 0 {
                        "Preparing…".into()
                    } else {
                        format!("{n} / {total} frames")
                    };
                    ui.add(egui::ProgressBar::new(n as f32 / total.max(1) as f32).text(label));
                    stop.clicked()
                })
                .inner
            };
            if cancel {
                p.cancel_job();
                self.note = Ok(if p.progress.is_none() {
                    "Cancelled"
                } else {
                    "Cancelling…"
                }
                .into());
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.monospace(format!(
                "{}  ·  frame {local} / {}",
                shot.name,
                shot.length - 1
            ));
            if let Some((n, _, camera, digest)) = &p.shown
                && *n == displayed
            {
                ui.label(
                    RichText::new(format!(
                        "FOV {:.1}°   ·   clock {}",
                        camera.fov, camera.clock
                    ))
                    .color(SOFT),
                )
                .on_hover_text(format!(
                    "Eye {:?}\nAim {:?}\nScene {digest}",
                    camera.eye, camera.aim
                ));
            }
        });
        if self.changes.is_none() && !ui.ctx().wants_keyboard_input() {
            ui.input(|input| {
                if input.key_pressed(Key::Space) {
                    self.playing = !self.playing;
                }
                if input.key_pressed(Key::ArrowLeft) {
                    self.playing = false;
                    self.number = self.number.saturating_sub(1);
                }
                if input.key_pressed(Key::ArrowRight) {
                    self.playing = false;
                    self.number = (self.number + 1).min(film.length - 1);
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(if self.playing { "Pause" } else { "▶  Play" })
                            .strong()
                            .color(INK),
                    )
                    .fill(MINT),
                )
                .clicked()
            {
                self.playing = !self.playing;
            }
            if ui.button("Prev").clicked() {
                self.playing = false;
                self.number = self.number.saturating_sub(1);
            }
            if ui.button("Next").clicked() {
                self.playing = false;
                self.number = (self.number + 1).min(film.length - 1);
            }
            ui.label("Frame");
            if ui
                .add(egui::DragValue::new(&mut self.number).range(0..=film.length - 1))
                .changed()
            {
                self.playing = false;
            }
            ui.label(format!("/ {}", film.length - 1));
            ui.monospace(format!(
                "{:02}:{:02}:{:02}",
                self.number / film.fps / 60,
                self.number / film.fps % 60,
                self.number % film.fps
            ));
        });
        if timeline(ui, film, &mut self.number) {
            self.playing = false;
        }
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("shots")
                .selected_text("Jump to shot")
                .width(146.)
                .show_ui(ui, |ui| {
                    for scene in &film.shots {
                        if ui
                            .selectable_label(
                                false,
                                format!("{}   ·   {} frames", scene.name, scene.length),
                            )
                            .clicked()
                        {
                            self.number = film.number(scene, 0);
                            self.playing = false;
                        }
                    }
                });
            if ui.button("Start").clicked() {
                self.playing = false;
                self.number = 0;
            }
            ui.label(
                RichText::new(format!(
                    "Seed {}   ·   {} {}",
                    shot.seed,
                    shot.cast.len(),
                    if shot.cast.len() == 1 {
                        "actor"
                    } else {
                        "actors"
                    }
                ))
                .color(SOFT),
            );
        });
    }
}

// Hide the paused frame counter during export. The progress here is the
// number of complete frames handed to the encoder, even while it buffers.
fn movie_progress(ui: &mut Ui, name: &str, n: u32, total: u32, cancelling: bool) -> bool {
    ui.add_space(6.);
    let cancel = ui
        .allocate_ui_with_layout(
            vec2(ui.available_width(), 28.),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let button = ui.add_enabled(!cancelling, egui::Button::new("Cancel"));
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let title = RichText::new(format!("Exporting {name}"))
                        .strong()
                        .size(16.);
                    ui.add(egui::Label::new(title).truncate())
                        .on_hover_text(name);
                });
                button.clicked()
            },
        )
        .inner;
    ui.add(
        egui::ProgressBar::new(n as f32 / total.max(1) as f32)
            .fill(MINT)
            .desired_height(7.),
    );
    ui.horizontal(|ui| {
        if cancelling || n == total {
            ui.spinner();
            ui.colored_label(
                SOFT,
                if cancelling {
                    "Cancelling…"
                } else if total == 0 {
                    "Preparing video…"
                } else {
                    "Finishing video…"
                },
            );
        } else {
            ui.colored_label(SOFT, format!("{n} of {total} frames"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.colored_label(MINT, format!("{}%", 100 * u64::from(n) / u64::from(total)));
            });
        }
    });
    cancel
}

fn timeline(ui: &mut Ui, film: &Script, number: &mut u32) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), 34.),
        egui::Sense::click_and_drag(),
    );
    let x = |n: u32| rect.left() + rect.width() * n as f32 / film.length as f32;
    let painter = ui.painter();
    let (current, _) = film.locate(*number);
    for (i, shot) in film.shots.iter().enumerate() {
        let start = film.number(shot, 0);
        let tail = shot.length.min(film.length - start);
        for (lo, hi) in [(start, start + tail), (0, shot.length - tail)] {
            if hi == lo {
                continue;
            }
            let tile = egui::Rect::from_min_max(
                egui::pos2(x(lo), rect.top()),
                egui::pos2(x(hi), rect.bottom()),
            )
            .shrink(1.);
            if tile.width() <= 0. {
                continue;
            }
            painter.rect_filled(tile, 3., if current == i { SELECTED } else { INK });
            if tile.width() > shot.name.len() as f32 * 7. + 10. {
                painter.text(
                    tile.center(),
                    egui::Align2::CENTER_CENTER,
                    &shot.name,
                    FontId::proportional(12.),
                    if current == i { MINT } else { SOFT },
                );
            }
        }
    }
    let position = |pos: egui::Pos2| {
        (((pos.x - rect.left()) / rect.width() * film.length as f32) as u32).min(film.length - 1)
    };
    for shot in &film.shots {
        for (local, (_, cmd)) in &shot.markers {
            let n = film.number(shot, *local);
            let tone = if cmd.contains("camera") { GOLD } else { SOFT };
            let center = egui::pos2((x(n) + x(n + 1)) * 0.5, rect.bottom() - 4.);
            painter.circle_filled(center, 1.65, tone);
        }
    }
    if let Some(pos) = response.hover_pos() {
        let n = position(pos);
        let (i, local) = film.locate(n);
        let shot = &film.shots[i];
        let mut label = format!("{} · frame {local}  /  output {n}", shot.name);
        if let Some((line, cmd)) = shot.markers.get(&local) {
            label.push_str(&format!("\nLine {line} · {cmd}"));
        }
        response.clone().on_hover_text(label);
    }
    let head = x(*number) + rect.width() * 0.5 / film.length as f32;
    painter.vline(head, rect.y_range(), egui::Stroke::new(2_f32, MINT));
    if (response.clicked() || response.dragged())
        && let Some(pos) = response.interact_pointer_pos()
    {
        *number = position(pos);
        return true;
    }
    false
}

#[test]
fn compact_export_keeps_the_frame_count_and_percentage_in_view() {
    check_progress(73, 219, "33%");
    check_progress(u32::MAX - 1, u32::MAX, "99%");
}

#[cfg(test)]
fn check_progress(n: u32, total: u32, percent: &str) {
    let ctx = egui::Context::default();
    let size = vec2(375., 142.);
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.spacing_mut().button_padding = vec2(9., 6.);
                ui.spacing_mut().item_spacing = vec2(7., 6.);
                let name = format!("{}.webm", "Gallery".repeat(20));
                assert!(!movie_progress(ui, &name, n, total, false));
                assert!(ui.min_rect().bottom() <= size.y);
            });
        },
    );
    for label in ["Cancel", &format!("{n} of {total} frames"), percent] {
        assert!(
            output
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t) if
                    t.galley.text() == label && s.clip_rect.contains_rect(t.visual_bounding_rect())
                )),
            "offscreen: {label}"
        );
    }
}
