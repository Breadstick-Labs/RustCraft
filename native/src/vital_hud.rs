use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use rustcraft_survival::life::Explorer;

// Triplets run empty, half and full. The last cell holds a 9px air bubble.
const ART: &[u8] = include_bytes!("../assets/classic/vitals.png");
const CELL: u32 = 13;
const SIZE: [u32; 2] = [13 * CELL, 12];
const AIR: u32 = 12;

#[derive(Clone, Copy)]
enum Meter {
    Health,
    Absorption,
    Food,
    Hurt,
}

struct Icons<'a> {
    pen: &'a egui::Painter,
    sheet: egui::TextureHandle,
}

impl<'a> Icons<'a> {
    fn new(pen: &'a egui::Painter) -> Self {
        let ctx = pen.ctx();
        let key = egui::Id::new("classic-vitals");
        let sheet = ctx
            .data(|d| d.get_temp::<egui::TextureHandle>(key))
            .unwrap_or_else(|| {
                let image = image::load_from_memory(ART)
                    .expect("Classic status symbols")
                    .into_rgba8();
                let handle = ctx.load_texture(
                    "Vital signs",
                    egui::ColorImage::from_rgba_unmultiplied(
                        SIZE.map(|n| n as usize),
                        image.as_raw(),
                    ),
                    egui::TextureOptions::NEAREST,
                );
                ctx.data_mut(|d| d.insert_temp(key, handle.clone()));
                handle
            });
        Self { pen, sheet }
    }

    fn stamp(&self, cell: u32, at: Pos2, scale: f32) {
        let [w, h] = SIZE.map(|v| v as f32);
        let extent = if cell == AIR {
            Vec2::splat(9.)
        } else {
            egui::vec2(CELL as f32, h)
        };
        let uv = Rect::from_min_size(
            egui::pos2((cell * CELL) as f32 / w, 0.),
            egui::vec2(extent.x / w, extent.y / h),
        );
        self.pen.image(
            self.sheet.id(),
            Rect::from_min_size(at, extent * scale),
            uv,
            Color32::WHITE,
        );
    }

    fn meter(&self, origin: Pos2, value: u8, kind: Meter, scale: f32) {
        let slots = if matches!(kind, Meter::Absorption) {
            value.div_ceil(2)
        } else {
            10
        };
        for i in 0..slots {
            let at = origin + egui::vec2(f32::from(i) * 14. * scale, 0.);
            let filled = value.saturating_sub(i * 2).min(2);
            self.stamp(3 * kind as u32 + u32::from(filled), at, scale);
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
    let icons = Icons::new(p);
    if bonus > 0 {
        icons.meter(
            egui::pos2(r.left() + 2., y - lift),
            bonus,
            Meter::Absorption,
            scale,
        );
    }
    icons.meter(
        egui::pos2(r.left() + 2., y),
        actor.vitals.health,
        if matches!((actor.vitals.hurt_phase() * 10.).round() as u8, 8..=10 | 3..=5) {
            Meter::Hurt
        } else {
            Meter::Health
        },
        scale,
    );
    icons.meter(
        egui::pos2(r.right() - 140. * scale, y),
        actor.vitals.food,
        Meter::Food,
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
                icons.stamp(AIR, center - Vec2::splat(4.5), 1.);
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

#[test]
fn half_status_symbols_keep_the_filled_left_and_empty_right_at_native_resolution() {
    let strip = image::load_from_memory(ART).unwrap().into_rgba8();
    assert_eq!([strip.width(), strip.height()], SIZE);
    for kind in [Meter::Health, Meter::Absorption, Meter::Food, Meter::Hurt] {
        let left = 3 * (kind as u32) * CELL;
        let mut distinct = [0; 2];
        for y in 0..SIZE[1] {
            for x in 0..CELL {
                let [empty, half, full] = [0, 1, 2].map(|n| strip[(left + n * CELL + x, y)]);
                assert_eq!(empty[3], full[3]);
                assert_eq!(half, if x < CELL.div_ceil(2) { full } else { empty });
                if full != empty {
                    distinct[usize::from(x >= CELL.div_ceil(2))] += 1;
                }
            }
        }
        assert!(distinct.into_iter().all(|n| n >= 12));
    }
    let bubble = |x: u32, y: u32| strip[(AIR * CELL + x, y)][3];
    assert_eq!(bubble(4, 4), 0);
    for (x, y) in [(4, 0), (0, 4), (8, 4), (4, 8)] {
        assert_eq!(bubble(x, y), 255)
    }
}

#[test]
fn survival_belt_keeps_half_points_and_air_when_the_window_narrows() {
    let mut actor = Explorer::default();
    actor.mode = rustcraft_survival::progress::Mode::Survival;
    actor.vitals.health = 13;
    actor.vitals.food = 9;
    actor.vitals.air = 120;
    let ctx = egui::Context::default();
    for (frame, width) in [348., 216., 432.].into_iter().enumerate() {
        let area = Rect::from_min_size(Pos2::ZERO, egui::vec2(width + 20., 180.));
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(area),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_width(width);
                    draw(ui, &actor);
                });
            },
        );
        let id = ctx
            .data(|d| d.get_temp::<egui::TextureHandle>(egui::Id::new("classic-vitals")))
            .unwrap()
            .id();
        assert_eq!(
            out.textures_delta.set.iter().any(|(key, _)| *key == id),
            frame == 0
        );
        let mut slots = Vec::new();
        for shape in &out.shapes {
            if let egui::Shape::Mesh(m) = &shape.shape
                && m.texture_id == id
            {
                assert!(
                    shape
                        .clip_rect
                        .intersect(area)
                        .contains_rect(m.calc_bounds())
                );
                slots.push((m.vertices[0].uv.x * SIZE[0] as f32 / CELL as f32).round() as u32);
            }
        }
        assert_eq!(&slots[..10], &[2, 2, 2, 2, 2, 2, 1, 0, 0, 0]);
        assert_eq!(&slots[10..20], &[8, 8, 8, 8, 7, 6, 6, 6, 6, 6]);
        assert_eq!(&slots[20..], &[AIR; 4]);
    }
}
