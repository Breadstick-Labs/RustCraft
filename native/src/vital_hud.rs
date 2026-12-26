use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use rustcraft_survival::life::Explorer;

#[derive(Clone, Copy)]
enum Meter {
    Health,
    Absorption,
    Food,
}

fn meter(p: &egui::Painter, origin: Pos2, value: u8, kind: Meter, flash: bool, scale: f32) {
    let heart = !matches!(kind, Meter::Food);
    let bonus = matches!(kind, Meter::Absorption);
    let shape: &[[f32; 2]] = if heart {
        &[
            [0., 2.],
            [2., 0.],
            [4., 0.],
            [6., 2.],
            [8., 0.],
            [10., 0.],
            [12., 2.],
            [12., 5.],
            [6., 11.],
            [0., 5.],
        ]
    } else {
        &[
            [0., 7.],
            [2., 6.],
            [5., 6.],
            [6., 3.],
            [9., 1.],
            [12., 2.],
            [13., 5.],
            [12., 8.],
            [9., 10.],
            [6., 10.],
            [4., 9.],
            [2., 11.],
            [0., 10.],
        ]
    };
    let slots = if bonus { value.div_ceil(2) } else { 10 };
    for i in 0..slots {
        let at = origin + egui::vec2(f32::from(i) * 14. * scale, 0.);
        let polygon: Vec<_> = shape
            .iter()
            .map(|[x, y]| at + egui::vec2(*x, *y) * scale)
            .collect();
        let filled = value.saturating_sub(i * 2).min(2);
        p.add(egui::Shape::convex_polygon(
            polygon.clone(),
            if flash {
                Color32::from_rgb(247, 170, 161)
            } else {
                Color32::from_rgb(56, 43, 42)
            },
            Stroke::new(1.3_f32, Color32::from_black_alpha(235)),
        ));
        if filled > 0 {
            let fill = if flash {
                Color32::WHITE
            } else if bonus {
                Color32::from_rgb(255, 202, 69)
            } else if heart {
                Color32::from_rgb(220, 76, 67)
            } else {
                Color32::from_rgb(205, 137, 70)
            };
            let clip = Rect::from_min_size(
                at - Vec2::splat(1.),
                egui::vec2(if filled == 1 { 7. } else { 16. }, 15.) * scale,
            );
            let pen = p.with_clip_rect(p.clip_rect().intersect(clip));
            pen.add(egui::Shape::convex_polygon(
                polygon,
                fill,
                Stroke::new(1.1_f32, Color32::from_rgb(68, 41, 38)),
            ));
            let a = if heart {
                egui::vec2(2., 2.)
            } else {
                egui::vec2(8., 3.)
            };
            pen.rect_filled(
                Rect::from_min_size(at + a * scale, egui::vec2(2.4, 1.3) * scale),
                0.,
                Color32::from_rgb(248, 213, 161),
            );
        }
    }
}
pub fn draw(ui: &mut egui::Ui, actor: &Explorer) {
    let width = ui.available_width();
    let scale = width / 348.;
    if let Some(label) = actor.condition_label() {
        let pen = ui.painter();
        let color = Color32::from_rgb(246, 237, 207);
        let text = pen.layout(
            label,
            egui::FontId::proportional((11. * scale).clamp(10., 15.)),
            color,
            (width - 12.).max(1.),
        );
        let (area, _) =
            ui.allocate_exact_size(egui::vec2(width, text.size().y + 10.), egui::Sense::hover());
        let frame = Rect::from_center_size(area.center(), text.size() + egui::vec2(12., 5.));
        ui.painter()
            .rect_filled(frame, 3., Color32::from_black_alpha(197));
        ui.painter()
            .galley(area.center() - text.size() * 0.5, text, color);
    }
    if actor.mode == rustcraft_survival::progress::Mode::Creative {
        return;
    }
    let armor = actor.gear.armor.iter().flatten().count();
    let extra = actor.vitals.air < 300 || armor > 0;
    let bonus = actor.gear.absorption();
    let lift = if bonus > 0 { 13. * scale } else { 0. };
    let (r, response) = ui.allocate_exact_size(
        egui::vec2(width, lift + 22. * scale + if extra { 15. } else { 4. }),
        egui::Sense::hover(),
    );
    let p = ui.painter();
    let y = r.top() + lift + if extra { 12. } else { 2. };
    if bonus > 0 {
        meter(
            p,
            egui::pos2(r.left() + 2., y - lift),
            bonus,
            Meter::Absorption,
            false,
            scale,
        );
    }
    meter(
        p,
        egui::pos2(r.left() + 2., y),
        actor.vitals.health,
        Meter::Health,
        matches!((actor.vitals.hurt_phase() * 10.).round() as u8, 8..=10 | 3..=5),
        scale,
    );
    meter(
        p,
        egui::pos2(r.right() - 140. * scale, y),
        actor.vitals.food,
        Meter::Food,
        false,
        scale,
    );
    if extra {
        if armor > 0 {
            p.text(
                r.left_top(),
                egui::Align2::LEFT_TOP,
                format!("Armor {armor}/4"),
                egui::FontId::monospace(9.),
                Color32::LIGHT_BLUE,
            );
        }
        let bubbles = (i32::from(actor.vitals.air.max(0)) + 29) / 30;
        if actor.vitals.air < 300 {
            for i in 0..bubbles {
                let center = egui::pos2(r.right() - 6. - 10. * i as f32, r.top() + 4.);
                p.circle_stroke(
                    center,
                    3.6,
                    Stroke::new(1.1_f32, Color32::from_rgb(143, 220, 235)),
                );
            }
        }
    }
    let track = Rect::from_min_max(
        egui::pos2(r.left(), r.bottom() - 7.),
        egui::pos2(r.right(), r.bottom() - 2.),
    );
    p.rect_filled(track.expand(1.), 0., Color32::from_black_alpha(212));
    p.rect_filled(track, 0., Color32::from_rgb(40, 48, 43));
    let ratio = (actor.gear.progress as f32 / (7 + actor.gear.levels.saturating_mul(7) / 2) as f32)
        .clamp(0., 1.);
    p.rect_filled(
        Rect::from_min_size(track.min, egui::vec2(track.width() * ratio, track.height())),
        0.,
        Color32::from_rgb(133, 206, 76),
    );
    for i in 1..18 {
        let x = track.left() + track.width() * i as f32 / 18.;
        p.line_segment(
            [egui::pos2(x, track.top()), egui::pos2(x, track.bottom())],
            Stroke::new(0.6_f32, Color32::from_black_alpha(120)),
        );
    }
    if actor.gear.levels > 0 {
        p.text(
            egui::pos2(r.center().x, r.bottom() - 8.),
            egui::Align2::CENTER_BOTTOM,
            actor.gear.levels.to_string(),
            egui::FontId::monospace(15.),
            Color32::from_rgb(175, 233, 114),
        );
    }
    let shield = if bonus > 0 {
        format!(" + {bonus} absorption")
    } else {
        String::new()
    };
    response.on_hover_text(format!(
        "Health {}/20{shield} · Food {}/20 · Level {}",
        actor.vitals.health, actor.vitals.food, actor.gear.levels
    ));
}

#[test]
fn food_status_wraps_in_creative_without_showing_vitals() {
    use rustcraft_survival::alchemy::{Dose, Effect};
    let mut actor = Explorer::default();
    actor.mode = rustcraft_survival::progress::Mode::Creative;
    for (effect, amplifier, ticks) in [
        (Effect::Poison, 1, 1200),
        (Effect::Hunger, 2, 300),
        (Effect::Nausea, 0, 300),
        (Effect::Regeneration, 1, 100),
    ] {
        actor.gear.effects.push(Dose {
            effect,
            amplifier,
            ticks,
            splash: false,
        });
    }
    let ctx = egui::Context::default();
    crate::game_app::theme::configure_theme(&ctx);
    let area = Rect::from_min_size(Pos2::ZERO, egui::vec2(320., 240.));
    let out = ctx.run(
        egui::RawInput {
            screen_rect: Some(area),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                // CentralPanel already spans the whole window. Constrain
                // the actual belt child, as in the in-game overlay.
                ui.allocate_ui(egui::vec2(216., 120.), |ui| {
                    assert_eq!(ui.available_width(), 216.);
                    draw(ui, &actor);
                });
            });
        },
    );
    let mut found = false;
    for shape in &out.shapes {
        assert!(!matches!(shape.shape, egui::Shape::Path(_)));
        if let egui::Shape::Text(t) = &shape.shape {
            assert_eq!(
                t.galley.text(),
                "Poison II 60s · Hunger III 15s · Nausea 15s · Regen II 5s"
            );
            assert!(t.galley.rows.len() > 1, "{:?}", t.galley.size());
            assert!(t.galley.size().x <= 216.);
            assert!(shape.clip_rect.contains_rect(t.visual_bounding_rect()));
            found = true;
        }
    }
    assert!(found);
}
