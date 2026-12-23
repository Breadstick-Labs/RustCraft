//! The site's RustCraft lettering as vector shapes, so the title stays sharp
//! at any display scale without decoding an image or depending on a font.
use eframe::egui::{self, Color32, Mesh, Rect, pos2, vec2};

// Local [left, top, right, bottom] edges in the 81 x 14 wordmark.svg grid.
type Glyph = &'static [[f32; 4]];
const R: Glyph = &[
    [0., 0., 3., 10.],
    [3., 0., 7., 2.],
    [5., 1., 8., 6.],
    [3., 5., 6., 7.],
    [4., 7., 7., 8.],
    [5., 8., 8., 10.],
];
const U: Glyph = &[[0., 0., 3., 9.], [5., 0., 8., 9.], [1., 7.5, 7., 10.]];
const S: Glyph = &[
    [1., 0., 8., 2.5],
    [0., 1., 3., 5.],
    [1., 4., 7., 6.],
    [5., 5., 8., 9.],
    [0., 7.5, 7., 10.],
];
const T: Glyph = &[[0., 0., 8., 3.], [2.5, 3., 5.5, 10.]];
const C: Glyph = &[[1., 0., 8., 2.5], [0., 1., 3., 9.], [1., 7.5, 8., 10.]];
const A: Glyph = &[
    [0., 1., 3., 10.],
    [5., 1., 8., 10.],
    [1., 0., 7., 2.5],
    [3., 4.8, 5., 7.],
];
const F: Glyph = &[[0., 0., 3., 10.], [3., 0., 7., 2.5], [3., 4., 6.5, 6.5]];

fn band(mesh: &mut Mesh, rect: Rect, top: Color32, bottom: Color32) {
    let start = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(start, start + 1, start + 2);
    mesh.add_triangle(start + 1, start + 3, start + 2);
}

pub fn show(ui: &mut egui::Ui) {
    let unit = (ui.available_width() / 81.).clamp(1., 7.25);
    let (rect, _) = ui.allocate_exact_size(vec2(81., 13.) * unit, egui::Sense::hover());
    let painter = ui.painter();
    let mut mesh = Mesh::default();
    let outline = Color32::from_rgb(12, 18, 30);
    let mut x = 1.;
    for (i, glyph) in [R, U, S, T, C, R, A, F, T].into_iter().enumerate() {
        let (light, dark, side, shadow) = if i < 4 {
            (
                Color32::from_rgb(255, 253, 241),
                Color32::from_rgb(248, 231, 200),
                Color32::from_rgb(189, 166, 129),
                Color32::from_rgb(133, 94, 74),
            )
        } else {
            (
                Color32::from_rgb(255, 189, 123),
                Color32::from_rgb(255, 136, 68),
                Color32::from_rgb(192, 90, 43),
                Color32::from_rgb(131, 62, 36),
            )
        };
        let shade = |y| light.lerp_to_gamma(dark, y / 10.);
        let origin = rect.min + vec2(x, 0.65) * unit;
        for layer in 0..4 {
            for &[left, top, right, bottom] in glyph {
                let face = Rect::from_min_max(
                    origin + vec2(left, top) * unit,
                    origin + vec2(right, bottom) * unit,
                );
                match layer {
                    0 => {
                        let mut back = face.expand(unit * 0.6);
                        back.max.y += unit * 1.65;
                        band(&mut mesh, back, outline, outline);
                    }
                    1 => band(
                        &mut mesh,
                        face.translate(vec2(0., unit * 1.65)),
                        shadow,
                        shadow,
                    ),
                    2 => band(&mut mesh, face.translate(vec2(0., unit * 0.85)), side, side),
                    _ => {
                        band(&mut mesh, face, shade(top), shade(bottom));
                        if top == 0. {
                            let shine = light.lerp_to_gamma(Color32::WHITE, 0.42);
                            band(
                                &mut mesh,
                                Rect::from_min_max(
                                    face.min,
                                    pos2(face.right(), face.top() + unit * 0.4),
                                ),
                                shine,
                                shine,
                            );
                        }
                    }
                }
            }
        }
        x += if i == 7 { 8. } else { 9. };
    }
    painter.add(mesh);
    if ui.ctx().screen_rect().height() >= 480. {
        let tag = painter.layout_no_wrap(
            "Meet at the well!".into(),
            egui::FontId::monospace((unit * 3.2).max(13.)),
            Color32::PLACEHOLDER,
        );
        let pos = rect.right_bottom() + vec2(-tag.size().x, unit * 3.8);
        for offset in [
            vec2(0., 2.),
            vec2(1., 1.),
            vec2(-1., 0.),
            vec2(0., -1.),
            egui::Vec2::ZERO,
        ] {
            let color = if offset == egui::Vec2::ZERO {
                Color32::from_rgb(255, 224, 76)
            } else {
                outline
            };
            painter.add(
                egui::epaint::TextShape::new(pos + offset, tag.clone(), color).with_angle(-0.22),
            );
        }
    }
}
