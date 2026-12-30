//! Resolve coincident paint once, as each creature mesh enters the cache.
//! Moving the vertices themselves would pull apart hinges, change sockets
//! and shift the key used to look up a custom skin.
use super::{Vertex, uv::Face};
use glam::{Vec3, Vec4};

// Small enough to distinguish a deliberate 1/4096-block relief.
const EPS: f32 = 0.00001;

struct Panel {
    corners: [Vec3; 4],
    // Outward unit normal and signed distance from the model origin.
    plane: Vec4,
    layer: u8,
}

impl Panel {
    fn new(vertices: &[Vertex; 6]) -> Option<Self> {
        let corners = [0, 1, 2, 5].map(|i| Vec3::from(vertices[i].pos));
        let [a, b, c, d] = corners;
        let normal = (b - a).cross(c - a).try_normalize()?;
        // A bent strip can have two different planes.
        ((d - a).dot(normal).abs() <= EPS).then_some(Self {
            corners,
            plane: normal.extend(a.dot(normal)),
            layer: 0,
        })
    }

    // A separating edge of either convex panel rules out overlap.
    // Count an adjoining seam as outside, even on a tilted part.
    fn separates(&self, other: &Self) -> bool {
        (0..4).any(|i| {
            let a = self.corners[i];
            let edge = self.corners[(i + 1) % 4] - a;
            let inward = self.plane.truncate().cross(edge);
            let tolerance = EPS * edge.length();
            other
                .corners
                .iter()
                .all(|p| (*p - a).dot(inward) <= tolerance)
        })
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.plane.abs_diff_eq(other.plane, EPS) && !self.separates(other) && !other.separates(self)
    }
}

#[derive(Default)]
pub(super) struct Panels([Vec<Panel>; 6]);

impl Panels {
    pub(super) fn add(&mut self, face: Face, vertices: &[Vertex; 6]) -> u8 {
        let Some(mut panel) = Panel::new(vertices) else {
            return 0;
        };
        let faces = &mut self.0[face as usize];
        let mut used = 0u8;
        for other in faces.iter() {
            if panel.overlaps(other) {
                used |= 1 << other.layer;
            }
        }
        // Prefer later paint, as in the ordinary LessEqual pass. Long
        // chains of partially overlapping panels can reuse a free
        // layer once a face leaves the overlap.
        let next = u8::BITS - used.leading_zeros();
        let layer = if next < 4 {
            next
        } else {
            used.trailing_ones().min(3)
        } as u8;
        panel.layer = layer;
        faces.push(panel);
        layer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(x: f32, z: f32) -> [Vertex; 6] {
        [(0., 0.), (0., 1.), (1., 1.), (0., 0.), (1., 1.), (1., 0.)].map(|(u, v)| Vertex {
            pos: [x + u, v, z],
            ..Vertex::default()
        })
    }

    #[test]
    fn only_overlapping_faces_in_the_same_plane_take_a_layer() {
        let mut panels = Panels::default();
        assert_eq!(panels.add(Face::Front, &panel(0., 0.)), 0);
        assert_eq!(panels.add(Face::Front, &panel(1., 0.)), 0);
        assert_eq!(panels.add(Face::Back, &panel(0., 0.)), 0);
        assert_eq!(panels.add(Face::Front, &panel(0., 1. / 4096.)), 0);
        assert_eq!(panels.add(Face::Front, &panel(0.5, 0.)), 1);
        assert_eq!(panels.add(Face::Front, &panel(1., 0.)), 2);
        assert_eq!(panels.add(Face::Front, &panel(1.4, 0.)), 3);
        assert_eq!(panels.add(Face::Front, &panel(2., 0.)), 0);
        let mut slanted = panel(0., 0.);
        slanted[5].pos[2] = 1.;
        assert_eq!(panels.add(Face::Front, &slanted), 0);
    }

    #[test]
    fn tilted_paint_overlaps_but_a_shared_edge_or_recess_does_not() {
        let turn = glam::Quat::from_rotation_x(0.6) * glam::Quat::from_rotation_z(0.7);
        let panel = |x, z| {
            panel(x, z).map(|v| Vertex {
                pos: (turn * Vec3::from(v.pos)).to_array(),
                ..v
            })
        };
        let mut panels = Panels::default();
        assert_eq!(panels.add(Face::Front, &panel(0., 0.)), 0);
        assert_eq!(panels.add(Face::Front, &panel(1., 0.)), 0);
        assert_eq!(panels.add(Face::Front, &panel(0., 1. / 4096.)), 0);
        assert_eq!(panels.add(Face::Front, &panel(0.5, 0.)), 1);
    }

    #[test]
    fn overlapping_bounds_can_hide_a_gap_at_the_corner() {
        // A diamond centered at (1.5, 1.5). Its bottom and left corners
        // reach inside the square's bounds, but the nearest edge misses.
        let diamond = panel(0., 0.).map(|mut v| {
            let [x, y, z] = v.pos;
            v.pos = [1.5 + (x - y) * 0.75, 1.5 + (x + y - 1.) * 0.75, z];
            v
        });
        let square = panel(0., 0.);
        for [a, b] in [[square, diamond], [diamond, square]] {
            let mut panels = Panels::default();
            assert_eq!(panels.add(Face::Front, &a), 0);
            assert_eq!(panels.add(Face::Front, &b), 0);
        }
    }
}
