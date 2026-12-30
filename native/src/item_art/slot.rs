//! Same slot, count and durability overlay in the game and Studio.
use eframe::egui::{self, Align2, Color32};
use rustcraft_survival::{Slot, Stack, labels::durability};

// Leave a visible mark even when the last point is narrower than a pixel.
fn wear_width(track: f32, remaining: f32) -> f32 {
    if remaining > 0. {
        (track * remaining).max(2.).min(track)
    } else {
        0.
    }
}

#[test]
fn first_and_last_points_are_visible_even_on_compact_slots() {
    for track in [15., 19., 34.] {
        assert_eq!(wear_width(track, 1.), track);
        assert!(wear_width(track, 1560. / 1561.) < track);
        assert_eq!(wear_width(track, 0.5), track / 2.);
        assert_eq!(wear_width(track, 1. / 1561.), 2.);
        assert_eq!(wear_width(track, 0.), 0.);
    }
}

pub(crate) fn paint_slot(
    painter: &egui::Painter,
    rect: egui::Rect,
    index: Slot,
    value: Option<Stack>,
) {
    let side = rect.width();
    if let Some(s) = value {
        crate::item_art::icon(painter, rect.shrink(side * 0.1), s);
        if s.count > 1 {
            let anchor = rect.right_bottom() - egui::vec2(3., 2.);
            let n = s.count.to_string();
            painter.text(
                anchor + egui::vec2(1., 1.),
                Align2::RIGHT_BOTTOM,
                &n,
                egui::FontId::monospace((side * 0.32).clamp(10., 21.)),
                Color32::BLACK,
            );
            painter.text(
                anchor,
                Align2::RIGHT_BOTTOM,
                n,
                egui::FontId::monospace((side * 0.32).clamp(10., 21.)),
                Color32::WHITE,
            );
        }
        if s.damage() > 0
            && let Some(points) = durability(s)
        {
            let remaining = f32::from(points.remaining) / f32::from(points.total);
            let fill = wear_width(side - 6., remaining);
            let base = rect.left_bottom() + egui::vec2(3., -4.);
            painter.rect_filled(
                egui::Rect::from_min_size(base, egui::vec2(side - 6., 2.)),
                0.,
                Color32::BLACK,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(base, egui::vec2(fill, 2.)),
                0.,
                Color32::from_rgb(
                    (210. * (1. - remaining)) as u8,
                    (100. + 120. * remaining) as u8,
                    69,
                ),
            );
        }
    } else if matches!(index, Slot::Armor(_) | Slot::Offhand) {
        let placeholder = if let Slot::Armor(i) = index {
            306 + u16::from(i)
        } else {
            700
        };
        crate::item_art::icon(painter, rect.shrink(side * 0.11), Stack::one(placeholder));
        painter.rect_filled(
            rect.shrink((side / 18.).round() * 2.),
            0.,
            Color32::from_rgba_unmultiplied(139, 139, 139, 161),
        );
    }
}
