//! The panel is 176 design pixels wide. Positions include its 7 pixel rim.
//! Use the same transform for the art, hit areas and drag destinations.
use super::*;
use egui::{Painter, Pos2, Rect, vec2};

pub(super) const INK: Color32 = Color32::from_gray(55);
pub(super) const FACE: Color32 = Color32::from_gray(198);
pub(super) const WELL: Color32 = Color32::from_gray(139);
pub(super) const BOARD: Color32 = Color32::from_rgb(81, 72, 56);

pub(super) fn bevel(p: &Painter, r: Rect, depth: f32, light: Color32, dark: Color32) {
    for (pos, size, color) in [
        (r.min, vec2(r.width(), depth), light),
        (r.min, vec2(depth, r.height()), light),
        (
            r.right_top() - vec2(depth, 0.),
            vec2(depth, r.height()),
            dark,
        ),
        (
            r.left_bottom() - vec2(0., depth),
            vec2(r.width(), depth),
            dark,
        ),
    ] {
        p.rect_filled(Rect::from_min_size(pos, size), 0., color);
    }
}

pub(super) fn well(p: &Painter, r: Rect, active: bool, selected: bool) {
    if !p.clip_rect().intersects(r) {
        return;
    }
    let edge = (r.width() / 18.).round().max(1.);
    let fill = if active {
        Color32::from_gray(202)
    } else {
        WELL
    };
    p.rect(
        r,
        0.,
        fill,
        (edge, Color32::from_gray(55)),
        egui::StrokeKind::Inside,
    );
    let shine = if selected {
        Color32::from_rgb(255, 232, 148)
    } else {
        Color32::WHITE
    };
    bevel(p, r, edge, INK, shine);
    if selected || active {
        bevel(p, r.shrink(edge), edge, shine, shine);
    }
}

pub(super) fn scale(ctx: &egui::Context) -> f32 {
    side(ctx) / 18.
}

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub origin: Pos2,
    pub unit: f32,
}

impl Layout {
    /// Reserve one station diagram, independent of its live contents.
    pub fn new(ui: &mut egui::Ui, height: f32) -> Self {
        let unit = scale(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(vec2(162., height) * unit, egui::Sense::hover());
        Self {
            origin: rect.min.round() - vec2((7. * unit).round(), 0.),
            unit,
        }
    }

    pub fn rect(self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(
            self.origin + (vec2(x, y) * self.unit).round(),
            (vec2(w, h) * self.unit).round(),
        )
    }

    pub fn cell(self, x: f32, y: f32) -> Rect {
        self.rect(x, y, 18., 18.)
    }

    pub fn arrow(self, ui: &egui::Ui, x: f32, y: f32, progress: f32) {
        arrow(ui.painter(), self.rect(x, y, 22., 16.), progress);
    }

    pub fn plus(self, ui: &egui::Ui, x: f32, y: f32) {
        for (w, h) in [(13., 3.), (3., 13.)] {
            ui.painter().rect_filled(
                self.rect(x + (13. - w) / 2., y + (13. - h) / 2., w, h),
                0.,
                WELL,
            );
        }
    }
}

// A single stepped silhouette. Fill from the tail with the live recipe fraction.
pub(super) fn arrow(p: &Painter, r: Rect, progress: f32) {
    let fill = (r.width() * progress.clamp(0., 1.)).ceil();
    for row in 0..16 {
        let inset = row.min(15 - row) as f32;
        let start = if (6..10).contains(&row) { 0. } else { 14. };
        let end = 15. + inset;
        let min = r.min + (r.size() * vec2(start / 22., row as f32 / 16.)).round();
        let max = r.min + (r.size() * vec2(end / 22., (row + 1) as f32 / 16.)).round();
        p.rect_filled(Rect::from_min_max(min, max), 0., WELL);
        if min.x < r.left() + fill {
            p.rect_filled(
                Rect::from_min_max(min, egui::pos2(max.x.min(r.left() + fill), max.y)),
                0.,
                Color32::WHITE,
            );
        }
    }
}

#[cfg(test)]
pub(super) fn is_slot(ctx: &egui::Context, r: &egui::epaint::RectShape) -> bool {
    r.stroke.width > 0.
        && [18., 26.]
            .into_iter()
            .any(|width| r.rect.size() == egui::Vec2::splat((width * scale(ctx)).round()))
}
