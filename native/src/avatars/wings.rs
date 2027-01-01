//! Two overlapping tapered shells, articulated at the shoulders.
use super::{Vertex, cuboid};
use glam::{Quat, Vec3};

pub(super) fn draw(mesh: &mut Vec<Vertex>, open: bool, place: impl Fn(Vec3) -> Vec3) {
    for side in [-1., 1.] {
        let hinge = Vec3::new(2.2 * side, 23., 2.8);
        let spread = Quat::from_rotation_z(side * if open { 1.25 } else { 0.19 })
            * Quat::from_rotation_x(if open { -0.16 } else { -0.10 });
        // Seven overlapping vanes fan from a single shoulder plate.
        // A folded wing shows the pale spar and the stepped dark hem.
        let start = mesh.len();
        let border = [0.16, 0.14, 0.25];
        let web = [0.32, 0.30, 0.44];
        let ridge = [0.41, 0.39, 0.56];
        let silver = [0.65, 0.66, 0.78];
        let mut panel = |u: f32, top: f32, end: f32, z: f32, w: f32, depth: f32, tint| {
            cuboid(
                mesh,
                [0.; 3],
                0.,
                [u * side, -0.5 * (top + end), z],
                [w * 0.5, (end - top) * 0.5, depth],
                tint,
            );
        };
        for (i, (len, tint)) in [
            (10., border),
            (13., web),
            (15., ridge),
            (17., web),
            (19., ridge),
            (20., web),
            (18.5, silver),
        ]
        .into_iter()
        .enumerate()
        {
            let u = i as f32 - 1.7;
            let z = 0.11 * i as f32;
            let top = u.max(0.) * 0.70;
            panel(u, top, len - 1., z, 1.02, 0.46, tint);
            panel(u, len - 1., len, z, 1.02, 0.49, border);
            if (2..=5).contains(&i) {
                panel(
                    u,
                    top + 1.,
                    top + 3.,
                    z + 0.44,
                    1.02,
                    0.16,
                    [0.55, 0.55, 0.72],
                );
            }
        }
        panel(0., -0.25, 2.1, 0.19, 4.2, 0.72, border);
        panel(0.15, 0., 1.38, 0.73, 3.2, 0.33, silver);
        panel(2.4, 1.0, 3., 0.61, 2.16, 0.58, [0.74, 0.76, 0.84]);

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
