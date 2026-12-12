use super::*;
use rustcraft_survival::progress::{GOALS, Goal, Mode};
use std::time::SystemTime;

pub(crate) fn mode_select(ui: &mut egui::Ui, mode: &mut Mode, structures: &mut bool, single: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.radio_value(mode, Mode::Survival, "Survival");
        ui.radio_value(mode, Mode::Creative, "Creative");
        if single {
            ui.radio_value(mode, Mode::Hardcore, "Hardcore");
        }
    });
    if *mode == Mode::Hardcore {
        ui.label("Hard difficulty. Death ends this world.");
    }
    ui.checkbox(structures, "Generate structures");
}
impl Desktop {
    pub(super) fn self_avatar(&self) -> Option<rustcraft_net::Peer> {
        (self.view_mode != 0).then(|| rustcraft_net::Peer {
            name: String::new(),
            skin: None,
            armor: self
                .explorer
                .gear
                .armor
                .map(|piece| piece.map_or(0, |s| s.id)),
            held: self.explorer.pack.items.belt[self.player.slot],
            sneak: self.player.sneaking,
            pitch: self.player.pitch,
            feet: self.player.feet,
            yaw: self.player.yaw,
        })
    }
    pub(super) fn special_keys(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(Key::F2)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(
                "player-screenshot",
            )));
        }
        for image in ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| {
                    if let egui::Event::Screenshot {
                        user_data, image, ..
                    } = e
                        && user_data.data.as_ref()?.downcast_ref::<&str>()
                            == Some(&"player-screenshot")
                    {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        }) {
            let folder = self.root.join("screenshots");
            let ts = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            let path = folder.join(format!("RustCraft-{ts}.png"));
            let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
            self.feedback = Some((
                Instant::now(),
                match std::fs::create_dir_all(&folder).and_then(|()| {
                    image::save_buffer(
                        &path,
                        &bytes,
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    )
                    .map_err(std::io::Error::other)
                }) {
                    Ok(()) => format!("Saved {}", path.display()),
                    Err(e) => e.to_string(),
                },
            ));
        }
        if matches!(self.menu, Menu::Play) {
            if ctx.input(|i| i.key_pressed(Key::F1)) {
                self.hide_hud = !self.hide_hud;
            }
            if ctx.input(|i| i.key_pressed(Key::F5)) {
                self.view_mode = (self.view_mode + 1) % 3;
            }
            if self.explorer.mode == Mode::Hardcore && self.explorer.vitals.health == 0 {
                self.capture(ctx, false);
                self.menu = Menu::Fallen;
            }
            let earned = self.explorer.journal.bits();
            let new = earned & !self.seen_goals;
            if new != 0
                && let Some(g) = GOALS
                    .iter()
                    .rev()
                    .find(|g| new & (1u32 << (**g as u8)) != 0)
            {
                self.feedback = Some((
                    Instant::now(),
                    format!("Achievement unlocked · {}", g.title()),
                ));
            }
            self.seen_goals = earned;
        }
        if let Some((start, msg)) = &self.feedback
            && start.elapsed().as_secs() < 4
            && !self.hide_hud
        {
            egui::Area::new("player_feedback".into())
                .anchor(egui::Align2::RIGHT_TOP, [-12., 12.])
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_black_alpha(215))
                        .inner_margin(8)
                        .show(ui, |ui| {
                            ui.label(msg);
                        });
                });
        }
    }
    pub(super) fn journal_window(&mut self, ctx: &egui::Context) {
        egui::Window::new("Player journal")
            .anchor(egui::Align2::CENTER_CENTER, [0., 0.])
            .open(&mut self.journal_open)
            .default_width(470.)
            .max_height(ctx.screen_rect().height() * 0.8)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.stats_page, false, "Achievements");
                    ui.selectable_value(&mut self.stats_page, true, "Statistics");
                });
                let j = &self.explorer.journal;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.stats_page {
                        ui.label(format!("Time played   {:.1} min", j.ticks as f64 / 1200.));
                        ui.label(format!(
                            "Distance travelled   {:.1} m",
                            j.travel_cm as f64 / 100.
                        ));
                        ui.label(format!(
                            "Jumps   {}   ·   Defeated creatures   {}   ·   Deaths   {}",
                            j.jumps, j.kills, j.deaths
                        ));
                        for (category, counts) in
                            [("Mined", &j.mined), ("Crafted", &j.made), ("Used", &j.used)]
                        {
                            ui.collapsing(category, |ui| {
                                for (id, count) in counts {
                                    ui.label(format!(
                                        "{}   {count}",
                                        rustcraft_survival::item(*id).map_or("Block", |i| i.name)
                                    ));
                                }
                            });
                        }
                    } else {
                        for &g in GOALS {
                            let done = j.has(g);
                            let accessible = g.parent().is_none_or(|p| j.has(p));
                            let label = if done {
                                format!("✓  {}", g.title())
                            } else {
                                g.title().into()
                            };
                            let color = if done {
                                Color32::LIGHT_GREEN
                            } else if accessible {
                                Color32::WHITE
                            } else {
                                Color32::GRAY
                            };
                            ui.colored_label(color, label).on_hover_text(
                                g.parent().map_or("Starting achievement", Goal::title),
                            );
                        }
                    }
                });
            });
    }
    pub(super) fn camera_pose(&mut self) -> (glam::Vec3, glam::Vec3) {
        let mut eye = self.player.eye();
        if self.explorer.flying
            && !self.online.playing
            && matches!(self.menu, Menu::Play)
            && let Some(previous) = self.previous_flight_feet
        {
            let step = glam::Vec3::from(self.player.feet) - glam::Vec3::from(previous);
            if step.length_squared() < 1. {
                eye -= step * (1. - (self.elapsed * 60.).clamp(0., 1.));
            }
        }
        let forward = self.player.forward();
        if self.view_mode == 0 || !matches!(self.menu, Menu::Play | Menu::Paused) {
            return (eye, forward);
        }
        let look = if self.view_mode == 1 {
            forward
        } else {
            -forward
        };
        let mut pos = eye;
        for i in 1..=16 {
            let p = eye - look * (i as f32 * 0.23);
            let c = p.floor().as_ivec3();
            if self.world.get(c.x, c.y, c.z).is_solid() {
                break;
            }
            pos = p;
        }
        (pos, look)
    }
}
