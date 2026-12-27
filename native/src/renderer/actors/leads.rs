//! A rope has a square cross section, with slack at short distances.
//! Share vertices between adjacent lengths so turns do not open seams.
use super::{ActorFrame, Columns, Vertex, avatars};
use glam::Vec3;

pub(super) fn append(vertices: &mut Vec<Vertex>, columns: &Columns, frame: &ActorFrame<'_>) {
    let (s, c) = frame.view_yaw.sin_cos();
    for line in frame.leads.iter().take(super::MAX_ACTORS) {
        let from = Vec3::from(line.from);
        if !from.is_finite() || from.distance_squared(frame.listener.into()) > 100. * 100. {
            continue;
        }
        let to = if line.local {
            Vec3::from(frame.listener) + Vec3::new(0.34 * c + 0.38 * s, 1.05, 0.34 * s - 0.38 * c)
        } else {
            Vec3::from(line.to)
        };
        let start = vertices.len();
        if !rope(vertices, from, to) {
            continue;
        }
        columns.illuminate_at(&mut vertices[start..], line.from);
        if line.knot && !line.local {
            let start = vertices.len();
            for (height, width) in [(0., 0.176), (-0.075, 0.158), (0.075, 0.158)] {
                avatars::cuboid(
                    vertices,
                    line.to,
                    0.,
                    [0., height, 0.],
                    [width, 0.04, width],
                    if height == 0. {
                        [0.73, 0.43, 0.19]
                    } else {
                        [0.46, 0.245, 0.105]
                    },
                );
            }
            columns.illuminate_at(&mut vertices[start..], line.to);
        }
    }
}

fn rope(vertices: &mut Vec<Vertex>, from: Vec3, to: Vec3) -> bool {
    let delta = to - from;
    let length = delta.length();
    // The Happy Ghast attaches at its feet, below the point used to
    // measure its 16-block leash. Include the local hand offset too.
    if !(0.01..=19.).contains(&length) {
        return false;
    }
    let flat = delta.x.hypot(delta.z);
    let sag = (1. - length / 12.).max(0.) * (flat * 0.13).min(0.59);
    let axis = if flat > 0.001 { Vec3::Y } else { Vec3::X };
    let side = delta.cross(axis).normalize() * 0.024;
    let up = side.cross(delta).normalize() * 0.024;
    let corners = [side + up, up - side, -side - up, side - up];
    let steps = (length * 4.).ceil().clamp(4., 32.) as usize;
    let mut a = from;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let b = from.lerp(to, t) - Vec3::Y * (4. * t * (1. - t) * sag);
        for face in 0..4 {
            let left = corners[face];
            let right = corners[(face + 1) % 4];
            let brightness = [1., 0.76, 0.57, 0.81][face] * if i % 2 == 0 { 0.84 } else { 1. };
            let color = [0.84, 0.52, 0.24].map(|v| v * brightness);
            for p in [
                a + left,
                b + right,
                a + right,
                a + left,
                b + left,
                b + right,
            ] {
                vertices.push(Vertex {
                    pos: p.to_array(),
                    color,
                    tile: u32::MAX,
                });
            }
        }
        a = b;
    }
    true
}

#[test]
fn tether_keeps_its_ends_and_loses_slack_under_tension() {
    for end in [Vec3::X * 4., -Vec3::Z * 12., Vec3::Y * 7., Vec3::Y * 18.] {
        let mut v = vec![];
        assert!(rope(&mut v, Vec3::ZERO, end));
        assert!(v.iter().all(|p| Vec3::from(p.pos).is_finite()));
        let first = v[..24].iter().any(|p| Vec3::from(p.pos).length() < 0.04);
        let last = v[v.len() - 24..]
            .iter()
            .any(|p| Vec3::from(p.pos).distance(end) < 0.04);
        assert!(first && last);
        let low = v.iter().map(|p| p.pos[1]).fold(0., f32::min);
        assert_eq!(low < -0.1, end.x == 4.);
    }
    for end in [Vec3::NAN, Vec3::ZERO, Vec3::X * 500.] {
        let mut v = vec![];
        assert!(!rope(&mut v, Vec3::ZERO, end));
        assert!(v.is_empty());
    }
}
