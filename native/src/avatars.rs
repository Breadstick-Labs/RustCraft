use crate::terrain::Vertex;
use glam::Vec3;
use rustcraft_net::Peer;

/// Emit six yaw-aligned cuboids per explorer into a shared depth-tested draw call.
pub fn mesh(peers: &[Peer]) -> Vec<Vertex> {
    let mut vertices = Vec::with_capacity(peers.len() * 216);
    for p in peers.iter().take(32) {
        let skin = [0.73, 0.49, 0.32];
        let shirt = [0.18, 0.48, 0.45];
        let trousers = [0.17, 0.23, 0.36];
        for (offset, half, color) in [
            ([0., 1.55, 0.], [0.22, 0.22, 0.22], skin),
            ([0., 1.01, 0.], [0.24, 0.32, 0.13], shirt),
            ([-0.32, 1., 0.], [0.08, 0.32, 0.1], shirt),
            ([0.32, 1., 0.], [0.08, 0.32, 0.1], shirt),
            ([-0.125, 0.34, 0.], [0.11, 0.34, 0.12], trousers),
            ([0.125, 0.34, 0.], [0.11, 0.34, 0.12], trousers),
        ] {
            for axis in 0..3 {
                let u = (axis + 1) % 3;
                let v = (axis + 2) % 3;
                for sign in [-1., 1.] {
                    for (a, b) in [
                        (-1., -1.),
                        (1., -1.),
                        (1., 1.),
                        (-1., -1.),
                        (1., 1.),
                        (-1., 1.),
                    ] {
                        let mut corner = Vec3::from(offset);
                        corner[axis] += half[axis] * sign;
                        corner[u] += half[u] * a * sign;
                        corner[v] += half[v] * b;
                        let (s, c) = p.yaw.sin_cos();
                        let pos = Vec3::from(p.feet)
                            + Vec3::new(
                                c * corner.x - s * corner.z,
                                corner.y,
                                s * corner.x + c * corner.z,
                            );
                        vertices.push(Vertex {
                            pos: pos.to_array(),
                            color: color
                                .map(|x| x * if axis == 1 && sign > 0. { 1. } else { 0.84 }),
                        });
                    }
                }
            }
        }
    }
    vertices
}
