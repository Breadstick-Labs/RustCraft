//! Shared pixel edges for inventory wells, menu borders and raised controls.
use eframe::egui::{self, Color32, Painter, Rect, vec2};

pub(crate) const INK: Color32 = Color32::from_gray(55);
pub(crate) const FACE: Color32 = Color32::from_gray(198);
pub(crate) const WELL: Color32 = Color32::from_gray(139);

pub(crate) fn bevel(p: &Painter, r: Rect, depth: f32, light: Color32, dark: Color32) {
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

pub(super) const SLATE: Color32 = Color32::from_gray(42);
pub(super) const MOSS: Color32 = Color32::from_rgb(151, 205, 107);
const SHADE: Color32 = Color32::from_gray(85);

/// Draw inside the existing margin so even compact menus keep the same hit areas.
pub(crate) struct Frame(pub(super) i8);

impl Frame {
    pub(crate) fn inner_margin(self, margin: i8) -> Self {
        Self(margin)
    }

    pub(crate) fn show<R>(
        self,
        ui: &mut egui::Ui,
        contents: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::InnerResponse<R> {
        let response = egui::Frame::new()
            .inner_margin(self.0)
            .fill(SLATE)
            .stroke((1., Color32::BLACK))
            .shadow(egui::epaint::Shadow {
                offset: [0, 4],
                blur: 0,
                spread: 0,
                color: Color32::from_black_alpha(120),
            })
            .show(ui, contents);
        let r = response.response.rect;
        let p = ui.painter();
        let depth = if self.0 < 12 { 1. } else { 2. };
        bevel(p, r, 2., Color32::BLACK, Color32::BLACK);
        bevel(p, r.shrink(2.), depth, Color32::WHITE, SHADE);
        bevel(p, r.shrink(2. + depth), 2. * depth, FACE, FACE);
        bevel(p, r.shrink(2. + 3. * depth), depth, SHADE, Color32::WHITE);
        response
    }
}

pub(super) fn button(p: &Painter, r: Rect, main: bool, hover: bool, pressed: bool) {
    let (face, light, dark) = if main {
        (
            MOSS,
            Color32::from_rgb(208, 247, 162),
            Color32::from_rgb(66, 106, 41),
        )
    } else {
        (FACE, Color32::WHITE, SHADE)
    };
    p.rect_filled(r, 0., Color32::BLACK);
    let r = r.shrink(2.);
    let fill = if pressed {
        face.lerp_to_gamma(Color32::BLACK, 0.14)
    } else if hover {
        face.lerp_to_gamma(Color32::WHITE, 0.28)
    } else {
        face
    };
    p.rect_filled(r, 0., fill);
    if pressed {
        bevel(p, r, 3., dark, light);
    } else {
        bevel(p, r, 3., light, dark);
    }
}

/// A notched wheel, drawn on an integer grid even at fractional UI scales.
pub(super) fn gear(p: &Painter, rect: Rect) {
    let teeth = [
        0x0e0, 0x4e4, 0x7fc, 0x3f8, 0x7fc, 0x1f1f, 0x1f1f, 0x1f1f, 0x7fc, 0x3f8, 0x7fc, 0x4e4,
        0x0e0,
    ];
    let unit = (rect.width() / 13.).floor().max(1.);
    let top = (rect.center() - egui::Vec2::splat(unit * 6.5)).round();
    for (y, bits) in teeth.into_iter().enumerate() {
        for x in 0..13 {
            if bits & (1 << x) != 0 {
                let pos = top + vec2(x as f32, y as f32) * unit;
                p.rect_filled(Rect::from_min_size(pos, egui::Vec2::splat(unit)), 0., INK);
            }
        }
    }
}
