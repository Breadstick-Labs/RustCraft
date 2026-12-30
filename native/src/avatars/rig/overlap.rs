//! Resolve coincident paint once, as each creature mesh enters the cache.
//! Moving the vertices themselves would pull apart hinges, change sockets
//! and shift the key used to look up a custom skin.
use super::{Vertex, uv::Face};
use glam::Vec2;

struct Panel {
    depth: f32,
    lo: Vec2,
    hi: Vec2,
    layer: u8,
}

#[derive(Default)]
pub(super) struct Panels([Vec<Panel>; 6]);

impl Panels {
    pub(super) fn add(&mut self, face: Face, vertices: &[Vertex; 6]) -> u8 {
        let axis = face as usize / 2;
        let depth = vertices[0].pos[axis];
        // Small enough to distinguish a deliberate 1/4096-block relief.
        const EPS: f32 = 0.00001;
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = Vec2::splat(f32::NEG_INFINITY);
        for k in [0, 1, 2, 5] {
            let p = vertices[k].pos;
            if (p[axis] - depth).abs() > EPS {
                return 0;
            }
            let q = Vec2::new(p[(axis + 1) % 3], p[(axis + 2) % 3]);
            lo = lo.min(q);
            hi = hi.max(q);
        }
        let plane = &mut self.0[face as usize];
        let mut used = 0u8;
        for other in plane.iter() {
            if (depth - other.depth).abs() <= EPS
                && (hi.min(other.hi) - lo.max(other.lo)).min_element() > EPS
            {
                used |= 1 << other.layer;
            }
        }
        // Prefer later paint, as in the ordinary LessEqual pass. Long
        // chains of partially overlapping rectangles can reuse a free
        // layer once a face leaves the overlap.
        let next = u8::BITS - used.leading_zeros();
        let layer = if next < 4 {
            next
        } else {
            used.trailing_ones().min(3)
        } as u8;
        plane.push(Panel {
            depth,
            lo,
            hi,
            layer,
        });
        layer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_overlapping_faces_in_the_same_plane_take_a_layer() {
        let mut panels = Panels::default();
        let panel = |x: f32, z: f32| {
            [(0., 0.), (0., 1.), (1., 1.), (0., 0.), (1., 1.), (1., 0.)].map(|(u, v)| Vertex {
                pos: [x + u, v, z],
                ..Vertex::default()
            })
        };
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
}
