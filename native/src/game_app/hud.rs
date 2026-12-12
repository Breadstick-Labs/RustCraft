//! In-world overlays, active stations and frame statistics.
use super::{Desktop, Menu, theme::panel, view::ViewMode, weapon};
use eframe::egui::{self, Color32, Key};
use rustcraft_survival::life::{Command, Station};

#[derive(Default)]
pub(super) struct FrameStats {
    samples: Vec<f32>,
    seconds: f32,
    summary: String,
}

impl FrameStats {
    fn record(&mut self, dt: f32) {
        self.samples.push(dt * 1000.);
        self.seconds += dt;
        if self.seconds >= 1. {
            let fps = self.samples.len() as f32 / self.seconds;
            let p99 = crate::benchmark::percentile(&mut self.samples, 99);
            self.summary = format!("{fps:.0} FPS | {:.2} ms avg | {p99:.2} ms p99", 1000. / fps);
            self.samples.clear();
            self.seconds = 0.;
        }
    }
}

#[test]
fn fps_counts_elapsed_time_including_slow_frames() {
    let mut stats = FrameStats::default();
    for _ in 0..7 {
        stats.record(0.125);
    }
    stats.record(0.25);
    assert_eq!(stats.summary, "7 FPS | 140.62 ms avg | 250.00 ms p99");
    assert!(stats.samples.is_empty());
}

impl Desktop {
    pub(super) fn hud(&mut self, ctx: &egui::Context) {
        if self.explorer.journey.ending == rustcraft_survival::encounter::Ending::Reading {
            if crate::ending::credits(ctx) {
                self.input.command = Some(Command::DismissEnding);
            }
            return;
        }
        crate::ending::boss_bar(ctx, self.encounter.dragon.as_ref());
        if self.hide_hud
            && matches!(self.explorer.station, Station::Closed)
            && self.explorer.vitals.health > 0
        {
            return;
        }
        if let Station::Sign(p) = self.explorer.station {
            if let Some(cmd) = self.inscription.panel(ctx, p, &self.furnishings) {
                self.input.command = Some(cmd);
            }
            return;
        }
        self.inscription.reset();
        if let Some(hit) = self.player.target(&mut self.world)
            && let Some(lines) = self.furnishings.signs.get(&hit.cell.to_array())
            && lines.iter().any(|s| !s.is_empty())
        {
            crate::field_art::read_sign(ctx, lines);
        }

        self.aim_overlay(ctx);
        self.inventory_hud(ctx);
    }

    fn aim_overlay(&mut self, ctx: &egui::Context) {
        let area = ctx.screen_rect();
        let paint = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("aim"),
        ));
        let aiming =
            matches!(self.explorer.station, Station::Closed) && self.explorer.vitals.health > 0;
        if aiming {
            self.paint_weather(&paint, area);
        }
        let c = area.center();
        if aiming && self.view_mode != ViewMode::Facing {
            for d in [egui::vec2(4., 0.), egui::vec2(0., 4.)] {
                paint.line_segment([c - d, c + d], (2., Color32::from_white_alpha(230)));
            }
        }
        if self.view_mode == ViewMode::FirstPerson
            && matches!(self.explorer.station, Station::Closed)
        {
            let motion = self.walking_motion();
            let sway = egui::vec2(motion.x * 8., motion.y * 5.) * (area.height() / 720.);
            weapon::paint(
                &paint,
                area.translate(sway),
                self.explorer.pack.items.belt[self.player.slot],
                self.explorer.weapon_pose,
                self.wardrobe.texture.id(),
                self.input.swing_progress(),
            );
        }
        if let Some(charge) = self.explorer.weapon_pose {
            let left = c + egui::vec2(-10., 11.);
            let right = left + egui::vec2(20., 0.);
            paint.line_segment([left, right], (3., Color32::BLACK));
            let (width, color) = match charge {
                0 => (20., Color32::LIGHT_BLUE),
                21.. => (20., Color32::GOLD),
                draw => (f32::from(draw - 1), Color32::WHITE),
            };
            paint.line_segment([left, left + egui::vec2(width, 0.)], (2., color));
        }
    }

    fn inventory_hud(&mut self, ctx: &egui::Context) {
        let furnace = if self.online.playing {
            self.remote.furnace.as_ref()
        } else if let Station::Furnace(p) = self.explorer.station {
            self.life.furnace_at(p)
        } else {
            None
        };

        let local_chest = if !self.online.playing
            && let Station::Chest(p) = self.explorer.station
        {
            self.life.chest_view(p)
        } else {
            None
        };
        let chest = if self.online.playing {
            self.remote.chest.as_deref()
        } else {
            local_chest.as_deref()
        };
        self.chime
            .update(&self.life.notes, self.life.time, self.player.feet);
        crate::navigation::hud(
            ctx,
            &self.explorer,
            &self.player,
            self.life.world_time(),
            &self.world,
        );
        if let Some(cmd) = crate::survival_ui::hud(
            ctx,
            &self.explorer,
            &mut self.player.slot,
            &mut self.palette,
            &self.wardrobe,
            furnace,
            chest,
        ) {
            self.input.command = Some(cmd);
        }
    }

    pub(super) fn debug_hud(&mut self, ctx: &egui::Context, dt: f32) {
        if self.menu == Menu::Play && ctx.input(|i| i.key_pressed(Key::F3)) {
            self.debug_overlay = !self.debug_overlay;
        }
        if self.debug_overlay && self.menu == Menu::Play {
            self.frame_stats.record(dt);
            egui::Area::new("frame-times".into())
                .default_width(350.)
                .anchor(egui::Align2::LEFT_TOP, [12., 10.])
                .show(ctx, |ui| {
                    let m = self.scene.metrics;
                    let display = ctx.screen_rect().size() * ctx.pixels_per_point();
                    let [w, h] = crate::resolution::pixels(
                        [display.x.round() as u32, display.y.round() as u32],
                        self.prefs.world_resolution,
                    );
                    panel().show(ui, |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(format!(
                            "{}\n{w}×{h} | {} jobs | {} columns\n{} meshes | {:.1} MiB\nXYZ  {:.1}  {:.1}  {:.1}",
                            if self.frame_stats.summary.is_empty() { "Measuring FPS…" } else { &self.frame_stats.summary },
                            m.jobs,
                            m.columns,
                            m.meshes,
                            m.mesh_bytes as f32 / 1048576.,
                            self.player.feet[0], self.player.feet[1], self.player.feet[2]
                        )).monospace().color(egui::Color32::WHITE)).extend())
                    });
                });
        } else if !self.frame_stats.samples.is_empty() || !self.frame_stats.summary.is_empty() {
            self.frame_stats = Default::default();
        }
    }
}
