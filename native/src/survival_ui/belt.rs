//! The in-world belt scales independently from inventory grids. The same
//! hit rectangles remain clickable while the Creative palette is open.
use super::{Align2, Color32, Explorer, Slot, Station, egui, interact_hint, paint_slot, sweep};
use rustcraft_survival::{progress::Mode, travel::Dimension};

fn slot_size(screen: egui::Vec2) -> f32 {
    (screen.y * 0.078)
        .clamp(24., 76.)
        .min((screen.x - 12.) / 9.)
        .floor()
        .max(1.)
}

pub(super) fn draw(
    ctx: &egui::Context,
    actor: &Explorer,
    active: usize,
    actions: &mut sweep::Grid,
    preview: Option<&[Option<super::Stack>; 9]>,
) {
    let side = slot_size(ctx.screen_rect().size());
    // Give short, wide touch displays finger-sized slots. The palette has
    // separate height constraints, so retain its existing layout.
    #[cfg(target_arch = "wasm32")]
    let side = if crate::web::mobile_layout() && matches!(actor.station, Station::Closed) {
        side.max(42. / ctx.zoom_factor())
            .min((ctx.screen_rect().width() - 12.) / 9.)
            .floor()
    } else {
        side
    };
    let show_left = actor.gear.offhand.is_some() || actor.station == Station::Pack;
    let side = if show_left {
        side.min(((ctx.screen_rect().width() - 12.) / 11.5).floor().max(1.))
    } else {
        side
    };
    let width = 9. * side;
    let rim = (side * 0.048).round().max(1.);
    let interactive = matches!(actor.station, Station::Pack);
    // Reserve the actual hit area in the palette. The nine selectable
    // slots stay centered for touch and number-key selection.
    let offset = (1.18 * side).round();
    let margin = if interactive { offset } else { 0. };
    egui::Area::new("survival_belt".into())
        .movable(false)
        .interactable(interactive)
        .anchor(Align2::CENTER_BOTTOM, [0., 0.])
        .show(ctx, |ui| {
            ui.set_width(width + 2. * margin);
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            if actor.journey.dimension != Dimension::Overworld {
                ui.label(format!("{:?}", actor.journey.dimension));
            }
            if !interactive {
                super::beacon::status(ui, actor);
            }
            if !interactive || actor.mode != Mode::Creative {
                crate::vital_hud::draw(ui, actor);
            }
            ui.add_space(2. * rim);
            let bar = ui
                .allocate_space(egui::vec2(width + 2. * margin, side))
                .1
                .shrink2(egui::vec2(margin, 0.));
            #[cfg(target_arch = "wasm32")]
            if !interactive && crate::web::mobile_layout() {
                let zoom = ctx.zoom_factor();
                crate::web::touch_belt(
                    width * zoom,
                    (side + 2. * rim) * zoom,
                    actor.mode == Mode::Creative,
                );
            }
            let p = ui.painter();
            let edge = Color32::from_black_alpha(226);
            p.rect_stroke(bar.expand(rim), 0., (rim, edge), egui::StrokeKind::Inside);
            p.rect_filled(bar, 0., Color32::from_rgba_unmultiplied(22, 24, 32, 166));
            let slot = |i: usize| {
                egui::Rect::from_min_size(
                    bar.min + egui::vec2(i as f32 * side, 0.),
                    egui::Vec2::splat(side),
                )
            };
            for (i, stack) in actor.pack.items.belt.iter().enumerate() {
                let rect = slot(i);
                let index = Slot::Belt(i as u8);
                let button = ui.interact(rect, ui.id().with(i), super::slot_sense());
                let hovered = interactive && button.contains_pointer();
                p.rect_stroke(
                    rect,
                    0.,
                    (rim, Color32::from_white_alpha(95)),
                    egui::StrokeKind::Inside,
                );
                p.rect_stroke(
                    rect.shrink(rim),
                    0.,
                    ((rim * 0.5).max(1.), Color32::from_black_alpha(100)),
                    egui::StrokeKind::Inside,
                );
                if hovered {
                    p.rect_filled(rect.shrink(rim / 2.), 0., Color32::from_white_alpha(48));
                }
                // Only the in-world count is speculative. Clicks and
                // transfers always reference the authoritative stack.
                let shown = preview
                    .filter(|_| !interactive)
                    .map_or(*stack, |belt| belt[i]);
                paint_slot(p, rect, index, shown);
                if interactive {
                    actions
                        .slots
                        .push((index, rect.intersect(ui.clip_rect()), *stack));
                    interact_hint(
                        button,
                        *stack,
                        index,
                        &mut actions.cmd,
                        stack.and_then(|s| actor.books.tag_name(s)),
                    );
                }
            }
            if show_left {
                let rect = slot(0).translate(egui::vec2(-offset, 0.));
                let stack = actor.gear.offhand;
                let painter = p.with_clip_rect(ctx.screen_rect());
                painter.rect_filled(rect, 0., Color32::from_rgba_unmultiplied(22, 24, 32, 190));
                painter.rect_stroke(rect.expand(rim), 0., (rim, edge), egui::StrokeKind::Inside);
                paint_slot(&painter, rect, Slot::Offhand, stack);
                if interactive {
                    let button = ui.interact(rect, ui.id().with("offhand"), super::slot_sense());
                    actions.slots.push((Slot::Offhand, rect, stack));
                    interact_hint(
                        button,
                        stack,
                        Slot::Offhand,
                        &mut actions.cmd,
                        stack.and_then(|s| actor.books.tag_name(s)),
                    );
                }
            }
            // Draw the raised edge last so adjacent slots never occlude it.
            let selected = slot(active).expand(rim);
            p.rect_stroke(
                selected.expand(rim),
                0.,
                (rim, edge),
                egui::StrokeKind::Inside,
            );
            p.rect_stroke(
                selected,
                0.,
                (rim * 1.75, Color32::from_rgb(191, 183, 161)),
                egui::StrokeKind::Inside,
            );
            let [a, b, c] = [
                selected.left_bottom(),
                selected.left_top(),
                selected.right_top(),
            ];
            let glint = (rim, Color32::from_rgb(255, 248, 220));
            p.line_segment([a, b], glint);
            p.line_segment([b, c], glint);
            let shade = (rim, Color32::from_rgb(151, 143, 126));
            let end = selected.right_bottom();
            p.line_segment([c, end], shade);
            p.line_segment([end, a], shade);
            ui.add_space(2. * rim);
        });
}

#[test]
fn belt_fits_short_and_narrow_windows() {
    for [w, h] in [[320., 480.], [800., 400.], [1280., 720.], [2560., 1440.]] {
        let side = slot_size(egui::vec2(w, h));
        assert!(side * 9. + 12. <= w);
        assert!((24. ..=76.).contains(&side));
    }
}
