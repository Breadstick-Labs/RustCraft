use crate::{avatars::cuboid, terrain::Vertex};
use eframe::egui::{self, Color32};
use glam::Vec3;
use rustcraft_survival::furnishings::Furnishings;

mod inscription;
pub use inscription::Inscription;

pub fn read_sign(ctx: &egui::Context, lines: &[String; 4]) {
    egui::Area::new("placed sign text".into())
        .anchor(egui::Align2::CENTER_CENTER, [0., -60.])
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(118, 83, 49))
                .inner_margin(5)
                .show(ui, |ui| {
                    for line in lines.iter().filter(|s| !s.is_empty()) {
                        ui.colored_label(Color32::WHITE, line);
                    }
                });
        });
}
// Three-column strokes fit the fifteen-character board without a texture atlas.
fn glyph(ch: char) -> [u8; 5] {
    match ch.to_ascii_uppercase() {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [6, 1, 2, 4, 7],
        '3' => [6, 1, 2, 1, 6],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 6, 1, 6],
        '6' => [3, 4, 7, 5, 7],
        '7' => [7, 1, 2, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 6],
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [3, 4, 4, 4, 3],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [3, 4, 5, 5, 3],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'J' => [1, 1, 1, 5, 2],
        'K' => [5, 5, 6, 5, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [5, 7, 7, 7, 5],
        'O' => [2, 5, 5, 5, 2],
        'P' => [6, 5, 6, 4, 4],
        'Q' => [2, 5, 5, 3, 1],
        'R' => [6, 5, 6, 5, 5],
        'S' => [3, 4, 2, 1, 6],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 5, 2],
        'W' => [5, 5, 7, 7, 5],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        ' ' => [0, 0, 0, 0, 0],
        '!' => [2, 2, 2, 0, 2],
        '?' => [6, 1, 2, 0, 2],
        '.' => [0, 0, 0, 0, 2],
        ',' => [0, 0, 0, 2, 4],
        '-' => [0, 0, 7, 0, 0],
        '/' => [1, 1, 2, 4, 4],
        ':' => [0, 2, 0, 2, 0],
        '+' => [0, 2, 7, 2, 0],
        _ => [7, 5, 2, 0, 2],
    }
}
fn lettering(v: &mut Vec<Vertex>, text: &str, origin: Vec3, normal: Vec3) {
    let pixel = 0.014;
    let across = Vec3::Y.cross(normal) * pixel;
    let down = Vec3::NEG_Y * pixel;
    let start = origin - across * (text.chars().count() as f32 * 2. - 0.5);
    for (i, ch) in text.chars().enumerate() {
        for (row, bits) in glyph(ch).into_iter().enumerate() {
            for col in 0..3 {
                if bits & (4 >> col) == 0 {
                    continue;
                }
                let corner = start + across * (4 * i + col) as f32 + down * row as f32;
                for (x, y) in [(0., 0.), (0., 1.), (1., 1.), (0., 0.), (1., 1.), (1., 0.)] {
                    v.push(Vertex {
                        pos: (corner + across * x + down * y).to_array(),
                        color: [0.12, 0.075, 0.035],
                        tile: u32::MAX,
                    });
                }
            }
        }
    }
}
// Shared by the signed world object and its uninscribed miniature.
// The border stays clear of the four rows of text at depth 0.047.
pub(crate) fn sign_board(vertices: &mut Vec<Vertex>, base: Vec3, yaw: f32, wall: bool) {
    let mut part = |offset, half, rgb| cuboid(vertices, base.to_array(), yaw, offset, half, rgb);
    if !wall {
        part([0., 0.213, 0.], [0.054, 0.213, 0.038], [0.41, 0.26, 0.15]);
    }
    // Tuck the pale writing surface inside the trim so their end faces
    // never coincide. The joint between lines two and three ends at the pegs.
    part([0., 0.65, 0.], [0.457, 0.218, 0.041], [0.76, 0.54, 0.32]);
    part([0., 0.44, 0.], [0.46, 0.02, 0.043], [0.44, 0.27, 0.15]);
    part([0., 0.859, 0.], [0.46, 0.021, 0.043], [0.86, 0.64, 0.37]);
    part([0., 0.645, 0.], [0.437, 0.008, 0.043], [0.57, 0.37, 0.21]);
    for x in [-0.437, 0.437] {
        part([x, 0.645, 0.], [0.016, 0.018, 0.045], [0.25, 0.23, 0.22]);
    }
}

pub fn mesh(
    vertices: &mut Vec<Vertex>,
    view: &Furnishings,
    tick: u64,
    illuminate: impl Fn(&mut [Vertex], [f32; 3]),
) {
    for (p, lines) in &view.signs {
        let start = vertices.len();
        let placed = view
            .attachments
            .get(p)
            .copied()
            .unwrap_or([p[0], p[1] - 1, p[2]]);
        let normal = Vec3::from_array(std::array::from_fn(|i| (p[i] - placed[i]) as f32));
        let wall = normal.y == 0.;
        let base = Vec3::from_array(p.map(|v| v as f32)) + Vec3::new(0.5, 0., 0.5)
            - if wall { normal * 0.44 } else { Vec3::ZERO };
        let yaw = if wall { normal.x.atan2(normal.z) } else { 0. };
        sign_board(vertices, base, yaw, wall);
        for (i, line) in lines.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
            let side = if wall { normal } else { Vec3::Z };
            let at = base + side * 0.047 + Vec3::Y * (0.82 - i as f32 * 0.094);
            lettering(vertices, line, at, side);
        }
        illuminate(&mut vertices[start..], p.map(|v| v as f32 + 0.5));
    }
    for (p, painting) in &view.paintings {
        let start = vertices.len();
        let normal = Vec3::new(
            f32::from(painting.normal[0]),
            0.,
            f32::from(painting.normal[1]),
        );
        let base = Vec3::from_array(p.map(|v| v as f32)) + Vec3::splat(0.5) - normal * 0.478;
        let yaw = normal.x.atan2(normal.z);
        cuboid(
            vertices,
            base.to_array(),
            yaw,
            [0.; 3],
            [0.48, 0.48, 0.018],
            [0.33, 0.21, 0.12],
        );
        let hue = f32::from(painting.motif) / 25.;
        let at = (base + normal * 0.021).to_array();
        cuboid(
            vertices,
            at,
            yaw,
            [0.; 3],
            [0.43, 0.43, 0.002],
            [0.27 + 0.3 * hue, 0.44, 0.53 - 0.12 * hue],
        );
        let tangent = Vec3::new(normal.z, 0., -normal.x);
        for i in 0..8 {
            let offset = (i as f32 - 3.5) * 0.102;
            let height = 0.10 + (hue * 18. + i as f32 * 0.6).sin().abs() * 0.28;
            let hill = base + normal * 0.026 + tangent * offset + Vec3::Y * (-0.42 + height * 0.5);
            cuboid(
                vertices,
                hill.to_array(),
                yaw,
                [0.; 3],
                [0.052, height * 0.5, 0.002],
                [0.14 + 0.14 * hue, 0.29 + 0.03 * i as f32, 0.22],
            );
        }
        let sun =
            base + tangent * (-0.25 + 0.5 * hue) + normal * 0.028 + Vec3::Y * (0.19 + 0.12 * hue);
        cuboid(
            vertices,
            sun.to_array(),
            yaw,
            [0.; 3],
            [0.07, 0.07, 0.002],
            [0.96, 0.76, 0.41],
        );
        illuminate(&mut vertices[start..], p.map(|v| v as f32 + 0.5));
    }
    for line in view.lines.values() {
        let vertex_start = vertices.len();
        let pos = line.position(tick);
        cuboid(
            vertices,
            pos,
            0.,
            [0., 0.03, 0.],
            [0.07, 0.07, 0.07],
            [0.91, 0.88, 0.74],
        );
        cuboid(
            vertices,
            pos,
            0.,
            [0., 0.12, 0.],
            [0.05, 0.04, 0.05],
            [0.87, 0.22, 0.13],
        );
        let end = Vec3::from_array(pos);
        let start = Vec3::from_array(line.hand);
        let len = end.distance(start);
        if len > 0.01 && len < 36. {
            let mut prior = start;
            for i in 1..=8 {
                let u = i as f32 / 8.;
                let next = start.lerp(end, u) - Vec3::Y * (u * (1. - u) * 0.7);
                crate::ending::spar(vertices, prior, next, 0.009, [0.64, 0.64, 0.63]);
                prior = next;
            }
        }
        illuminate(&mut vertices[vertex_start..], pos);
    }
}
