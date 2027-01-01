use eframe::egui::{self, Align2, Color32, Pos2, Stroke};
use rustcraft_survival::{Stack, life::Explorer};
use rustcraft_voxel::{World, maps::WINDOW, player::Player};

/// Both the held window and the cartography preview contain a 31-cell
/// grid. Draw flags after the terrain so later cells cannot cover them.
pub(crate) fn draw_chart(ui: &egui::Ui, area: egui::Rect, chart: &[u8]) {
    use rustcraft_voxel::maps::{banner_color, ink};
    let width = WINDOW as usize;
    let cell = area.width() / WINDOW as f32;
    let size = egui::Vec2::splat(cell);
    let painter = ui.painter();
    let origin = |i: usize| area.min + egui::vec2((i % width) as f32, (i / width) as f32) * cell;
    let pixels = chart.iter().copied().take(width * width).enumerate();
    for (i, id) in pixels.clone() {
        if let Some([r, g, b]) = ink(id) {
            painter.rect_filled(
                egui::Rect::from_min_size(origin(i), size),
                0.,
                Color32::from_rgb(r, g, b),
            );
        }
    }
    let dark = Color32::from_rgb(41, 33, 27);
    for (i, id) in pixels {
        if banner_color(id).is_none() {
            continue;
        }
        let [r, g, b] = ink(id).unwrap();
        let foot = origin(i) + size * 0.5;
        // Fold the pennant inward at the north and east edges.
        let up = if foot.y - area.min.y >= 10. { -1. } else { 1. };
        let side = if area.max.x - foot.x >= 7. { 1. } else { -1. };
        let top = foot + egui::vec2(0., 9. * up);
        painter.line_segment([foot, top], Stroke::new(2.5_f32, dark));
        let flag = egui::Rect::from_two_pos(top, top + egui::vec2(6. * side, -5. * up));
        painter.rect_filled(flag.expand(1.), 0., dark);
        painter.rect_filled(flag, 0., Color32::from_rgb(r, g, b));
    }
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
    wander(time)
}

fn wander(time: u64) -> (f32, f32) {
    // Wander without depending on the player yaw or consuming game RNG.
    let t = (time % 24000) as f32 * std::f32::consts::TAU / 24000.;
    (1439. * t + 2. * (571. * t).sin()).sin_cos()
}

fn dial(
    ctx: &egui::Context,
    actor: &Explorer,
    player: &Player,
    world: &World,
    held: Stack,
    time: u64,
) -> (&'static str, (f32, f32)) {
    // Lodestones and a last death can belong to any dimension. Only the
    // ordinary spawn compass and daylight clock require the Overworld.
    match held.id {
        819 => (
            "Recovery Compass",
            lodestone(player, actor.journey.recovery_target(), time),
        ),
        692 => (
            "Lodestone Compass",
            lodestone(player, held.lodestone_target(world), time),
        ),
        345 if !world.generator().is_overworld() => ("Compass", wander(time)),
        345 => {
            let key = egui::Id::new(("compass-spawn", world.seed(), world.generator() as u16));
            let spawn = ctx.data_mut(|data| {
                *data.get_temp_mut_or_insert_with(key, || world.generator().spawn(world.seed()))
            });
            (
                "Compass · world spawn",
                bearing(player, spawn[0] as f32, spawn[2] as f32),
            )
        }
        _ if !world.generator().is_overworld() => ("Clock", wander(time)),
        _ => {
            let a = (time % 24000) as f32 / 24000. * std::f32::consts::TAU;
            ("Clock", (-a.cos(), -a.sin()))
        }
    }
}

/// Keep the mark on the edge along the actual bearing until both
/// displacements fit the survey's two blocks per screen pixel.
fn route_marker(feet: [f32; 3], target: [i32; 2]) -> (egui::Vec2, u32) {
    let ([east, south], distance) = rustcraft_voxel::maps::route_marker(feet, target);
    (egui::vec2(east, south) * 4., distance)
}

pub fn hud(ctx: &egui::Context, actor: &Explorer, player: &Player, time: u64, world: &World) {
    let Some(held) = actor.navigation_stack(player.slot) else {
        return;
    };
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
                    358 | 820..=835 => {
                        if let Some(origin) = held.map_dimension()
                            && origin != actor.journey.dimension
                        {
                            ui.label(format!("Map of {origin:?}"));
                            return;
                        }
                        let destination = if let Some(kind) = held.explorer_landmark() {
                            ui.label(kind.name());
                            if !world.generator().is_overworld() {
                                ui.label("Map of the Overworld");
                                return;
                            }
                            if !world.generator().has_landmarks() {
                                ui.label("Structures are disabled");
                                return;
                            }
                            let Some(target) = held.explorer_target() else {
                                ui.label("Use to mark a destination");
                                return;
                            };
                            let (offset, distance) = route_marker(player.feet, target);
                            ui.label(format!("{distance} blocks · north ↑"));
                            Some(offset)
                        } else {
                            ui.label("Survey map · north ↑");
                            None
                        };
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(124., 124.), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(r, 0., Color32::from_rgb(186, 169, 123));
                        draw_chart(ui, r, &actor.chart);
                        if let Some(offset) = destination {
                            let mark = r.center() + offset;
                            let painter = ui.painter();
                            for slope in [-1., 1.] {
                                let arm = egui::vec2(4., 4. * slope);
                                let line = [mark - arm, mark + arm];
                                painter.line_segment(
                                    line,
                                    Stroke::new(4_f32, Color32::from_rgb(61, 26, 20)),
                                );
                                painter.line_segment(
                                    line,
                                    Stroke::new(2.25_f32, Color32::from_rgb(248, 74, 55)),
                                );
                            }
                        }
                        ui.painter().circle_filled(r.center(), 2.6, Color32::WHITE);
                    }
                    _ => {
                        let (label, (dx, dy)) = dial(ctx, actor, player, world, held, time);
                        ui.label(label);
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(82., 69.), egui::Sense::hover());
                        let c = r.center();
                        ui.painter()
                            .circle_filled(c, 29., Color32::from_rgb(54, 60, 60));
                        let rim = match held.id {
                            819 => Some(Color32::from_rgb(66, 219, 205)),
                            692 => Some(Color32::from_rgb(201, 145, 255)),
                            _ => None,
                        };
                        if let Some(color) = rim {
                            ui.painter()
                                .circle_stroke(c, 29., Stroke::new(2_f32, color));
                        }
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
fn ordinary_compass_and_clock_lose_their_bearings_outside_the_overworld() {
    use rustcraft_voxel::Generator;
    let ctx = egui::Context::default();
    let mut actor = Explorer::default();
    let mut player = Player::new(24);
    let world = World::with_generator(24, Generator::Void);
    let [x, _, z] = world.generator().spawn(world.seed());
    player.feet = [x as f32 - 12., 77., z as f32];
    player.yaw = 0.;
    let compass = Stack::one(345);
    let clock = Stack::one(347);
    assert_eq!(dial(&ctx, &actor, &player, &world, compass, 0).1, (1., 0.));
    assert_eq!(dial(&ctx, &actor, &player, &world, clock, 0).1, (-1., 0.));
    for layer in [
        Generator::Nether,
        Generator::End,
        Generator::RegionalNether,
        Generator::RegionalEnd,
    ] {
        let world = World::with_generator(24, layer);
        actor
            .journey
            .teleported(rustcraft_survival::travel::Dimension::of(&world));
        for held in [compass, clock] {
            let (label, first) = dial(&ctx, &actor, &player, &world, held, 11);
            assert!(!label.contains("world spawn"));
            assert_eq!(first, wander(11));
            assert_ne!(first, dial(&ctx, &actor, &player, &world, held, 16).1);
        }
    }
}

#[test]
fn a_recovery_compass_remembers_its_own_dimension_after_restore() {
    use rustcraft_survival::travel::{Dimension, Journey};
    use rustcraft_voxel::Generator;
    let ctx = egui::Context::default();
    let mut actor = Explorer::default();
    let mut player = Player::new(24);
    player.feet = [0.5, 64., 0.5];
    player.yaw = 0.;
    let world = World::with_generator(24, Generator::RegionalNether);
    actor.journey.teleported(Dimension::Nether);
    let mut saved = serde_json::to_value(&actor.journey).unwrap();
    saved["last_death"] = serde_json::json!([Dimension::Nether, [9, 64, 0]]);
    actor.journey = serde_json::from_value::<Journey>(saved).unwrap();
    let compass = Stack::one(819);
    assert_eq!(dial(&ctx, &actor, &player, &world, compass, 11).1, (1., 0.));
    actor.journey.teleported(Dimension::Overworld);
    let home = World::with_generator(24, Generator::Void);
    assert_eq!(
        dial(&ctx, &actor, &player, &home, compass, 11).1,
        wander(11)
    );
}

#[test]
fn passage_compass_tracks_target_not_spawn_then_spins_without_one() {
    let mut player = Player::new(19);
    player.feet = [-0.5, 102., 0.5];
    player.yaw = 0.;
    let east = Some([3, -12, 0]);
    assert_eq!(lodestone(&player, east, 0), (1., 0.));
    player.yaw = std::f32::consts::FRAC_PI_2;
    let (x, y) = lodestone(&player, east, 50);
    assert!(x.abs() < 0.001 && y < -0.999);
    assert_eq!(lodestone(&player, east, 150), (x, y));
    let lost = lodestone(&player, None, 50);
    assert_ne!(lost, lodestone(&player, None, 55));
    assert!((lost.0.hypot(lost.1) - 1.).abs() < 0.001);
}

#[test]
fn explorer_cross_clamps_at_the_edge_and_preserves_direction() {
    let feet = [0.5, 70., 0.5];
    assert_eq!(route_marker(feet, [0, 0]), (egui::Vec2::ZERO, 0));
    assert_eq!(route_marker(feet, [6, -8]), (egui::vec2(3., -4.), 10));
    let (edge, _) = route_marker(feet, [-1100, 550]);
    assert_eq!(edge, egui::vec2(-55., 27.5));
}

#[test]
fn navigation_uses_the_first_valid_instrument_in_either_hand() {
    let mut actor = Explorer::default();
    actor.pack.items.belt[3] = Some(Stack::one(4383));
    assert_eq!(actor.navigation_stack(3), None);
    for id in [345, 347, 358, 692].into_iter().chain(819..=835) {
        actor.gear.offhand = Some(Stack::one(id));
        assert_eq!(actor.navigation_stack(3), actor.gear.offhand);
        actor.pack.items.belt[4] = Some(Stack::one(347));
        assert_eq!(actor.navigation_stack(4), actor.pack.items.belt[4]);
    }
    assert_eq!(actor.navigation_stack(9), None);
}
