//! The same material belt and survival instruments serve local and network play.
use crate::{
    panorama::rgb,
    terrain_art::{NAMES, hue, tint},
};
use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, StrokeKind, pos2, vec2,
};
use rustcraft::expedition::{DAY_LENGTH, Expedition, ITEM_MATERIALS};

pub fn top(ctx: &egui::Context, g: &Expedition, players: Option<usize>, notice: &str) -> bool {
    let mut clicked = false;
    let p = g.explorer();
    egui::TopBottomPanel::top("expedition compass")
        .frame(egui::Frame::NONE.fill(rgb(0x1e333a)).inner_margin(8))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                let action = if players.is_some() {
                    "Leave game"
                } else {
                    "Menu"
                };
                clicked = ui.button(action).clicked();
                ui.strong(g.seed());
                ui.separator();
                let tick = g.tick();
                let phase = match (tick % DAY_LENGTH) * 8 / DAY_LENGTH {
                    0 => "Dawn",
                    1 => "Morning",
                    2 | 3 => "Afternoon",
                    4 => "Dusk",
                    5 | 6 => "Night",
                    _ => "Predawn",
                };
                ui.label(
                    RichText::new(format!("Day {} · {phase}", tick / DAY_LENGTH + 1))
                        .color(rgb(0xe4c694)),
                );
                if let Some(n) = players {
                    ui.label(format!("{n} online"));
                }
                ui.separator();
                let hp = p.health.div_ceil(3);
                ui.colored_label(rgb(0xf2a180), format!("Health {hp}%"));
                if p.breath < 240 {
                    ui.colored_label(rgb(0x85d5df), format!("Air {}s", p.breath.div_ceil(30)));
                }
                if p.deaths > 0 {
                    ui.label(format!("Respawns {}", p.deaths));
                }
                if !notice.is_empty() {
                    ui.label(notice);
                }
            });
        });
    clicked
}

fn cube(p: &egui::Painter, center: Pos2, size: f32, material: u8) {
    let c = hue(material);
    let at = |x: f32, y: f32| center + vec2(x, y) * size;
    for (points, shade) in [
        ([at(0., -1.), at(1., -0.52), at(0., 0.), at(-1., -0.52)], 20),
        ([at(-1., -0.52), at(0., 0.), at(0., 1.), at(-1., 0.5)], -4),
        ([at(0., 0.), at(1., -0.52), at(1., 0.5), at(0., 1.)], -24),
    ] {
        p.add(egui::Shape::convex_polygon(
            points.to_vec(),
            tint(c, shade),
            Stroke::NONE,
        ));
    }
    for i in 0..3 {
        let pt = at(-0.77 + 0.23 * i as f32, -0.22 + (i % 2) as f32 * 0.35);
        p.rect_filled(
            Rect::from_min_size(pt, vec2(size / 6., size / 6.)),
            0.,
            tint(c, -27),
        );
    }
}

pub fn belt(ctx: &egui::Context, g: &Expedition, enabled: bool) -> Option<usize> {
    let mut picked = None;
    let e = g.explorer();
    egui::TopBottomPanel::bottom("material belt")
        .frame(egui::Frame::NONE.fill(rgb(0x1a2b32)).inner_margin(6))
        .show(ctx, |ui| {
            let size = ((ui.available_width() - 30.) / 7.).clamp(32., 55.);
            let span = 7. * size + 6. * 4.;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                ui.add_space(((ui.available_width() - span) / 2. - 4.).max(0.));
                for (i, &kind) in ITEM_MATERIALS.iter().enumerate() {
                    let (r, resp) =
                        ui.allocate_exact_size(vec2(size, size * 0.85), egui::Sense::click());
                    let selected = e.selected == i;
                    let p = ui.painter();
                    p.rect_filled(
                        r,
                        1.,
                        rgb(if selected {
                            0x574b3c
                        } else if resp.hovered() {
                            0x3a5054
                        } else {
                            0x2b3e45
                        }),
                    );
                    p.rect_stroke(
                        r,
                        1.,
                        Stroke::new(
                            if selected { 2.0_f32 } else { 1.0_f32 },
                            rgb(if selected { 0xe7b16b } else { 0x51616a }),
                        ),
                        StrokeKind::Inside,
                    );
                    cube(p, r.center(), size * 0.22, kind);
                    p.text(
                        r.left_top() + vec2(4., 3.),
                        Align2::LEFT_TOP,
                        (i + 1).to_string(),
                        FontId::monospace(10.),
                        rgb(0xc0b9a6),
                    );
                    p.text(
                        r.right_bottom() - vec2(4., 2.),
                        Align2::RIGHT_BOTTOM,
                        e.inventory[i].to_string(),
                        FontId::monospace(11.),
                        Color32::WHITE,
                    );
                    if enabled && resp.clicked() {
                        picked = Some(i);
                    }
                    resp.on_hover_text(format!(
                        "{} · {} held",
                        NAMES[kind as usize], e.inventory[i]
                    ));
                }
            });
            let label = format!(
                "{}   ·   {} held",
                NAMES[ITEM_MATERIALS[e.selected] as usize], e.inventory[e.selected]
            );
            let (r, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 14.), egui::Sense::hover());
            ui.painter().text(
                pos2(r.center().x, r.top()),
                Align2::CENTER_TOP,
                label,
                FontId::monospace(11.),
                rgb(0xe5c69d),
            );
        });
    picked
}
