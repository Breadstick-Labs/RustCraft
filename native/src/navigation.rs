use eframe::egui::{self, Align2, Color32, Pos2, Stroke};
use rustcraft_survival::life::Explorer;
use rustcraft_voxel::{maps::WINDOW, player::Player};

pub fn hud(
    ctx: &egui::Context,
    actor: &Explorer,
    player: &Player,
    time: u64,
    world: &rustcraft_voxel::World,
) {
    let held = actor
        .pack
        .items
        .belt
        .get(player.slot)
        .and_then(|s| *s)
        .map(|s| s.id);
    if !matches!(held, Some(345 | 347 | 358)) {
        return;
    }
    let top = 18.;
    #[cfg(target_arch = "wasm32")]
    let top = crate::web::hud_top(ctx, top, Some(166.));
    egui::Area::new("navigation-instrument".into())
        .anchor(Align2::RIGHT_TOP, [-16., top])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(210))
                .inner_margin(8)
                .show(ui, |ui| match held {
                    Some(358) => {
                        if let Some(origin) =
                            actor.pack.items.belt[player.slot].and_then(|s| s.map_dimension())
                            && origin != actor.journey.dimension
                        {
                            ui.label(format!("Map of {origin:?}"));
                            return;
                        }
                        ui.label("Survey map · north ↑");
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(124., 124.), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(r, 0., Color32::from_rgb(186, 169, 123));
                        for (i, &id) in actor.chart.iter().enumerate() {
                            let Some(col) = rustcraft_voxel::maps::ink(id) else {
                                continue;
                            };
                            let p = r.min
                                + egui::vec2(
                                    (i % WINDOW as usize) as f32 * 4.,
                                    (i / WINDOW as usize) as f32 * 4.,
                                );
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(p, egui::vec2(4., 4.)),
                                0.,
                                Color32::from_rgb(col[0], col[1], col[2]),
                            );
                        }
                        ui.painter().circle_filled(r.center(), 2.6, Color32::WHITE);
                    }
                    _ => {
                        let compass = held == Some(345);
                        ui.label(if compass {
                            "Compass · world spawn"
                        } else {
                            "Clock"
                        });
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(82., 69.), egui::Sense::hover());
                        let c = r.center();
                        ui.painter()
                            .circle_filled(c, 29., Color32::from_rgb(54, 60, 60));
                        let (dx, dy) = if compass {
                            let key = egui::Id::new((
                                "compass-spawn",
                                world.seed(),
                                world.generator() as u16,
                            ));
                            let spawn = ctx.data_mut(|data| {
                                *data.get_temp_mut_or_insert_with(key, || {
                                    world.generator().spawn(world.seed())
                                })
                            });
                            let f = player.forward();
                            let x = spawn[0] as f32 - player.feet[0];
                            let z = spawn[2] as f32 - player.feet[2];
                            let l = x.hypot(z).max(0.001) * f.x.hypot(f.z).max(0.001);
                            ((-f.z * x + f.x * z) / l, -(f.x * x + f.z * z) / l)
                        } else {
                            let a = (time % 24000) as f32 / 24000. * std::f32::consts::TAU;
                            (-a.cos(), -a.sin())
                        };
                        ui.painter().line_segment(
                            [c, Pos2::new(c.x + dx * 23., c.y + dy * 23.)],
                            Stroke::new(
                                3_f32,
                                if compass {
                                    Color32::LIGHT_RED
                                } else {
                                    Color32::GOLD
                                },
                            ),
                        );
                    }
                });
        });
}
