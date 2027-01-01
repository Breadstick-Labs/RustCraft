use eframe::egui::{self, Align2, Color32, Pos2, Stroke};
use rustcraft_survival::life::Explorer;
use rustcraft_voxel::{maps::WINDOW, player::Player};

pub(crate) fn instrument(id: u16) -> bool {
    matches!(id, 345 | 347 | 358 | 692)
}

fn bearing(player: &Player, x: f32, z: f32) -> (f32, f32) {
    let (east, north) = player.yaw.sin_cos();
    let x = x - player.feet[0];
    let z = z - player.feet[2];
    let length = x.hypot(z).max(0.001);
    (
        (north * x + east * z) / length,
        (north * z - east * x) / length,
    )
}

fn lodestone(player: &Player, target: Option<[i32; 3]>, time: u64) -> (f32, f32) {
    if let Some([x, _, z]) = target {
        return bearing(player, x as f32 + 0.5, z as f32 + 0.5);
    }
    // Wander without depending on the player yaw or consuming game RNG.
    let t = (time % 24000) as f32 * std::f32::consts::TAU / 24000.;
    (1439. * t + 2. * (571. * t).sin()).sin_cos()
}

pub fn hud(
    ctx: &egui::Context,
    actor: &Explorer,
    player: &Player,
    time: u64,
    world: &rustcraft_voxel::World,
) {
    let Some(held) = actor
        .pack
        .items
        .belt
        .get(player.slot)
        .copied()
        .flatten()
        .filter(|s| instrument(s.id))
        .or(actor.gear.offhand)
    else {
        return;
    };
    if !instrument(held.id) {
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
                .show(ui, |ui| match held.id {
                    358 => {
                        if let Some(origin) = held.map_dimension()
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
                        ui.label(match held.id {
                            345 => "Compass · world spawn",
                            692 => "Lodestone Compass",
                            _ => "Clock",
                        });
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(82., 69.), egui::Sense::hover());
                        let c = r.center();
                        ui.painter()
                            .circle_filled(c, 29., Color32::from_rgb(54, 60, 60));
                        let (dx, dy) = if held.id == 345 {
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
                            bearing(player, spawn[0] as f32, spawn[2] as f32)
                        } else if held.id == 692 {
                            ui.painter().circle_stroke(
                                c,
                                29.,
                                Stroke::new(2_f32, Color32::from_rgb(201, 145, 255)),
                            );
                            lodestone(player, held.lodestone_target(world), time)
                        } else {
                            let a = (time % 24000) as f32 / 24000. * std::f32::consts::TAU;
                            (-a.cos(), -a.sin())
                        };
                        ui.painter().line_segment(
                            [c, Pos2::new(c.x + dx * 23., c.y + dy * 23.)],
                            Stroke::new(
                                3_f32,
                                if held.id != 347 {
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

#[test]
fn passage_compass_tracks_target_not_spawn_then_spins_without_one() {
    let mut player = Player::new(19);
    player.feet = [-0.5, 102., 0.5];
    player.yaw = 0.;
    let east = Some([3, -12, 0]);
    assert!(instrument(692));
    assert!(!instrument(4383));
    assert_eq!(lodestone(&player, east, 0), (1., 0.));
    player.yaw = std::f32::consts::FRAC_PI_2;
    let (x, y) = lodestone(&player, east, 50);
    assert!(x.abs() < 0.001 && y < -0.999);
    assert_eq!(lodestone(&player, east, 150), (x, y));
    let lost = lodestone(&player, None, 50);
    assert_ne!(lost, lodestone(&player, None, 55));
    assert!((lost.0.hypot(lost.1) - 1.).abs() < 0.001);
}
