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
            cuboid(&mut vertices, p.feet, p.yaw, offset, half, color);
        }
    }
    vertices
}

fn cuboid(
    vertices: &mut Vec<Vertex>,
    feet: [f32; 3],
    yaw: f32,
    offset: [f32; 3],
    half: [f32; 3],
    color: [f32; 3],
) {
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
                let (s, c) = yaw.sin_cos();
                let pos = Vec3::from(feet)
                    + Vec3::new(
                        c * corner.x - s * corner.z,
                        corner.y,
                        s * corner.x + c * corner.z,
                    );
                vertices.push(Vertex {
                    pos: pos.to_array(),
                    color: color.map(|x| x * if axis == 1 && sign > 0. { 1. } else { 0.84 }),
                });
            }
        }
    }
}
pub fn entities(vertices: &mut Vec<Vertex>, entities: &[rustcraft_survival::life::Entity]) {
    use rustcraft_survival::life::{Body, Creature};
    for e in entities.iter().take(256) {
        match e.body {
            Body::Drop(s) => {
                let col = match s.id {
                    4 | 1 => [0.49, 0.5, 0.5],
                    17 | 5 => [0.56, 0.39, 0.2],
                    35 => [0.9, 0.87, 0.8],
                    _ => [0.72, 0.58, 0.32],
                };
                cuboid(vertices, e.at, 0.6, [0., 0.18, 0.], [0.14; 3], col);
            }
            Body::Creature(Creature::Zombie) => {
                cuboid(
                    vertices,
                    e.at,
                    0.,
                    [0., 1.4, 0.],
                    [0.23, 0.23, 0.23],
                    [0.31, 0.46, 0.22],
                );
                cuboid(
                    vertices,
                    e.at,
                    0.,
                    [0., 0.88, 0.],
                    [0.29, 0.32, 0.18],
                    [0.15, 0.42, 0.43],
                );
                for x in [-0.14, 0.14] {
                    cuboid(
                        vertices,
                        e.at,
                        0.,
                        [x, 0.28, 0.],
                        [0.12, 0.28, 0.13],
                        [0.23, 0.23, 0.37],
                    );
                }
            }
            Body::Creature(kind) | Body::Young(kind) => {
                let start = vertices.len();
                let col = match kind {
                    Creature::Sheep => [0.86, 0.84, 0.77],
                    Creature::Mooshroom => [0.75, 0.09, 0.07],
                    Creature::Pig => [0.94, 0.57, 0.55],
                    Creature::Chicken => [0.9, 0.86, 0.74],
                    Creature::Spider => [0.22, 0.16, 0.17],
                    Creature::Creeper => [0.25, 0.53, 0.19],
                    _ => [0.45, 0.30, 0.21],
                };
                cuboid(vertices, e.at, 0., [0., 0.70, 0.], [0.34, 0.29, 0.49], col);
                cuboid(vertices, e.at, 0., [0., 0.89, -0.47], [0.23; 3], col);
                for x in [-0.21, 0.21] {
                    for z in [-0.32, 0.32] {
                        cuboid(
                            vertices,
                            e.at,
                            0.,
                            [x, 0.25, z],
                            [0.09, 0.24, 0.1],
                            [0.34, 0.27, 0.21],
                        );
                    }
                }
                if matches!(e.body, Body::Young(_)) || kind == Creature::Chicken {
                    for v in &mut vertices[start..] {
                        for axis in 0..3 {
                            v.pos[axis] = e.at[axis] + (v.pos[axis] - e.at[axis]) * 0.58;
                        }
                    }
                }
            }
        }
    }
}
