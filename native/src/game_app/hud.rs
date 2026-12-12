//! In-world overlays, active stations and frame statistics.
use super::{Desktop, Menu, theme::panel, view::ViewMode, weapon};
use eframe::egui::{self, Color32, Key};
use rustcraft_survival::life::{Command, Station};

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
            weapon::paint(
                &paint,
                area,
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
        if ctx.input(|i| i.key_pressed(Key::F3)) {
            self.debug_overlay = !self.debug_overlay;
        }
        if self.debug_overlay && matches!(self.menu, Menu::Play) {
            egui::Area::new("frame-times".into())
                .anchor(egui::Align2::LEFT_TOP, [12., 10.])
                .show(ctx, |ui| {
                    let m = self.scene.metrics;
                    let display = ctx.screen_rect().size() * ctx.pixels_per_point();
                    let [w, h] = crate::resolution::pixels(
                        [display.x.round() as u32, display.y.round() as u32],
                        self.prefs.world_resolution,
                    );
                    panel().show(ui, |ui| {
                        ui.monospace(format!(
                            "{:.1} ms | {w}×{h} | {} jobs\n{} columns | {} meshes | {:.1} MiB",
                            dt * 1000.,
                            m.jobs,
                            m.columns,
                            m.meshes,
                            m.mesh_bytes as f32 / 1048576.
                        ))
                    });
                });
        }
    }
}
