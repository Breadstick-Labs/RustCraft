//! The stock of a rod stays straight at every wrist angle. Work in the
//! same local texels as the hand models, with the palm at the origin.
use super::{Quat, Stack, Vec3, Vertex};
use crate::{avatars, item_art};

fn piece(out: &mut Vec<Vertex>, center: [f32; 3], half: [f32; 3], color: u32) {
    let [_, r, g, b] = color.to_be_bytes();
    let start = out.len();
    avatars::cuboid(
        out,
        [0.; 3],
        0.,
        center,
        half,
        [r, g, b].map(|v| f32::from(v) / 255.),
    );
    // Separate the two long faces when viewed down a corner.
    for vertex in &mut out[start..start + 12] {
        vertex.color = vertex.color.map(|v| v * 0.72);
    }
}

pub(super) fn shaft(out: &mut Vec<Vertex>, id: u16) {
    let start = out.len();
    match id {
        280 => {
            piece(out, [0., 4.75, 0.], [0.92, 9.75, 0.92], 0x985129);
            for side in [-1., 1.] {
                piece(
                    out,
                    [-0.51, 4.74, side * 0.93],
                    [0.39, 9.71, 0.03],
                    0xbb7338,
                );
                piece(out, [0.48, 8.3, side * 0.93], [0.39, 1.6, 0.03], 0x763d21);
                piece(
                    out,
                    [0., 4.75 + side * 9.77, 0.],
                    [0.86, 0.07, 0.86],
                    0xe0a45c,
                );
            }
        }
        352 => {
            piece(out, [0., 4., 0.], [0.88, 7.53, 0.88], 0xf6eaca);
            for end in [-1., 1.] {
                piece(out, [0., 4. + end * 7.54, 0.], [1.27, 0.55, 1.12], 0xe5c693);
                for side in [-1., 1.] {
                    piece(
                        out,
                        [side * 1.02, 4. + end * 8.55, 0.],
                        [1., 0.89 + side * end * 0.24, 1.17],
                        0xffefcf,
                    );
                }
            }
        }
        369 | 591 => {
            let [core, ridge, edge, cap] = if id == 369 {
                [0xdb5014, 0xffaf10, 0xc7460a, 0xfff789]
            } else {
                [0x6c73cb, 0x98cbff, 0x463d89, 0xe0ffff]
            };
            piece(out, [0., 4.75, 0.], [0.86, 9.72, 0.86], core);
            for i in 0..4 {
                let at = -4.5 + 5. * i as f32;
                piece(out, [0., at + 1.63, 0.], [1.04, 1.79, 1.04], ridge);
                piece(out, [0., at + 3.35, 0.], [1.09, 0.31, 1.09], edge);
                for side in [-1., 1.] {
                    piece(out, [-0.57, at + 1.6, side * 1.04], [0.4, 1.46, 0.04], cap);
                }
            }
            piece(out, [0., 14.36, 0.], [0.91, 0.23, 0.91], cap);
        }
        _ => unreachable!(),
    }
    let angle = Quat::from_rotation_y(0.61);
    for v in &mut out[start..] {
        v.pos = (angle * Vec3::from(v.pos)).into();
    }
}

// Chamfer a square cross-section, then sweep it from the narrow mouthpiece
// to the flared lip and back down the inside. Adjacent bands share vertices.
pub(super) fn horn(out: &mut Vec<Vertex>, stack: Stack) {
    let [x, y] = item_art::sprite_origin(stack);
    let band = |dx, dy| u32::from_be_bytes(item_art::sprite_sheet()[(x + dx, y + dy)].0) >> 8;
    let rest = Quat::from_rotation_x(0.22);
    let ring = |x: f32, y: f32, angle: f32, r: f32| {
        let (s, c) = angle.sin_cos();
        let center = Vec3::new(x, y, 0.);
        let right = Vec3::new(c, -s, 0.);
        [
            (1., -0.52),
            (1., 0.52),
            (0.52, 1.),
            (-0.52, 1.),
            (-1., 0.52),
            (-1., -0.52),
            (-0.52, -1.),
            (0.52, -1.),
        ]
        .map(|(a, b)| rest * (center + r * (right * a + Vec3::Z * b)))
    };
    let mut face = |pts: &[Vec3], paint: u32, shade: f32| {
        let [_, r, g, b] = paint.to_be_bytes();
        let color = [r, g, b].map(|n| f32::from(n) * shade / 255.);
        out.extend(pts.iter().map(|p| Vertex {
            pos: p.to_array(),
            tile: u32::MAX,
            color,
        }));
    };
    let mut previous = ring(-6.9, -5.9, 1.24, 0.84);
    let mouth = rest * Vec3::new(-6.9, -5.9, 0.);
    for i in 0..8 {
        face(&[mouth, previous[i], previous[(i + 1) % 8]], 0x6c402f, 1.);
    }
    for (x, y, angle, r, paint) in [
        (-5.8, -5.5, 1.21, 0.86, 0xe3b376),
        (-5.6, -5.43, 1.21, 0.72, 0x9d633f),
        (-4.0, -4.85, 1.12, 1.13, 0xc28956),
        (-3.7, -4.67, 1.12, 1.19, 0x764434),
        (-1.78, -3.52, 0.91, 1.63, 0xb07045),
        (-1.51, -3.29, 0.91, 1.65, 0x794238),
        (-0.15, -2., 0.67, 1.83, 0xcb8951),
        (0.05, -1.78, 0.67, 2.01, 0x643a32),
        (0.71, -0.77, 0.51, 2.21, band(8, 9)),
        (0.93, -0.32, 0.49, 2.31, band(6, 9)),
        (1.18, 0.21, 0.46, 2.22, 0x76452d),
        (1.93, 2.22, 0.28, 2.7, 0xb9754d),
        (2.03, 2.56, 0.28, 2.76, 0x8a5437),
        (2.28, 3.88, 0.13, 3.18, 0xc38858),
        (2.32, 4.2, 0.06, 3.46, 0x7a4934),
        (2.36, 5.47, 0.02, 3.62, 0xeabe82),
        (2.36, 5.47, 0.02, 2.53, 0xffe3a8),
        (2.26, 4., 0.13, 2.19, 0x7e4835),
        (1.93, 2.22, 0.28, 1.6, 0x54303a),
        (1.18, 0.21, 0.46, 1.1, 0x311b25),
    ] {
        let next = ring(x, y, angle, r);
        for (i, shade) in [0.62, 0.81, 0.95, 1., 0.87, 0.70, 0.74, 0.58]
            .into_iter()
            .enumerate()
        {
            let j = (i + 1) % 8;
            face(
                &[
                    previous[i],
                    next[i],
                    next[j],
                    previous[i],
                    next[j],
                    previous[j],
                ],
                paint,
                shade,
            );
        }
        previous = next;
    }
    let end = rest * Vec3::new(1.18, 0.21, 0.);
    for i in 0..8 {
        face(&[end, previous[(i + 1) % 8], previous[i]], 0x211322, 1.);
    }
}

#[test]
fn every_band_survives_in_the_solid_horn() {
    let mut variants = std::collections::BTreeSet::new();
    for note in rustcraft_survival::life::GoatHorn::ALL {
        let mut mesh = Vec::new();
        horn(&mut mesh, note.stack());
        let colors = mesh
            .into_iter()
            .map(|v| v.color.map(f32::to_bits))
            .collect::<Vec<_>>();
        assert!(variants.insert(colors));
    }
}
