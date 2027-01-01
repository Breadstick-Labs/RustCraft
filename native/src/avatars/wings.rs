//! Two overlapping tapered shells, articulated at the shoulders.
use super::{Vertex, cuboid};
use glam::{Quat, Vec3};

pub(super) fn draw(mesh: &mut Vec<Vertex>, open: bool, place: impl Fn(Vec3) -> Vec3) {
    for side in [-1., 1.] {
        let hinge = Vec3::new(2.2 * side, 23., 2.8);
        let spread = Quat::from_rotation_z(side * if open { 1.25 } else { 0.19 })
            * Quat::from_rotation_x(if open { -0.16 } else { -0.10 });
        // Graduated vanes form a notched trailing edge. The raised leading
        // rib remains visible from above and from behind when folded.
        let start = mesh.len();
        for (i, len) in [11., 14., 16., 18., 19., 20.].into_iter().enumerate() {
            let k = i as f32;
            let tint = if i == 5 {
                [0.57, 0.59, 0.70]
            } else if i % 2 == 0 {
                [0.29, 0.29, 0.45]
            } else {
                [0.38, 0.38, 0.53]
            };
            cuboid(
                mesh,
                [0.; 3],
                0.,
                [(k - 1.9) * side, -len * 0.5, k * 0.12],
                [0.51, len * 0.5, 0.40],
                tint,
            );
        }
        cuboid(
            mesh,
            [0.; 3],
            0.,
            [0.5 * side, -1., 0.28],
            [2.9, 1.21, 0.71],
            [0.17, 0.18, 0.29],
        );
        for vertex in &mut mesh[start..] {
            vertex.pos = place(hinge + spread * Vec3::from(vertex.pos)).to_array();
        }
    }
}

#[test]
fn wing_tips_spread_at_the_shoulders_without_intersecting_the_floor() {
    let mut folded = Vec::new();
    let mut extended = Vec::new();
    draw(&mut folded, false, |p| p);
    draw(&mut extended, true, |p| p);
    assert!(folded.iter().all(|v| v.pos[1] > 0. && v.pos[2] > 1.));
    let span = |mesh: &[Vertex]| mesh.iter().map(|v| v.pos[0].abs()).fold(0., f32::max);
    assert!(span(&extended) > 2. * span(&folded));
    assert!(extended.iter().all(|v| Vec3::from(v.pos).is_finite()));
}
