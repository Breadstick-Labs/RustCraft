use crate::terrain::Vertex;
use glam::Vec3;
use rustcraft_net::Peer;

/// Emit six yaw-aligned cuboids per explorer into a shared depth-tested draw call.
pub fn append_peer(vertices: &mut Vec<Vertex>, p: &Peer) {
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
        cuboid(vertices, p.feet, p.yaw, offset, half, color);
    }
}

pub(crate) fn cuboid(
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
                    tile: u32::MAX,
                    pos: pos.to_array(),
                    color: color.map(|x| x * if axis == 1 && sign > 0. { 1. } else { 0.84 }),
                });
            }
        }
    }
}
/// Creature shape and base colors are shared across positions, light levels,
/// and damage flashes. Vehicles and projectiles have per-instance orientations.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreatureModel {
    Adult(rustcraft_survival::life::Creature, u8),
    Young(rustcraft_survival::life::Creature, u8),
    SaddledPig,
    ChargedCreeper,
}

impl CreatureModel {
    pub fn of(entity: &rustcraft_survival::life::Entity) -> Option<Self> {
        use rustcraft_survival::life::{Body, Creature};
        let fleece = |kind| {
            if kind == Creature::Sheep {
                entity.fleece & 31
            } else {
                0
            }
        };
        Some(match entity.body {
            Body::Creature(kind) => Self::Adult(kind, fleece(kind)),
            Body::Young(kind) => Self::Young(kind, fleece(kind)),
            Body::SaddledPig => Self::SaddledPig,
            Body::ChargedCreeper => Self::ChargedCreeper,
            _ => return None,
        })
    }
}
pub fn append_entity(vertices: &mut Vec<Vertex>, e: &rustcraft_survival::life::Entity) {
    use rustcraft_survival::life::{Body, Creature};
    match e.body {
        Body::Missile { arrow, .. } => {
            cuboid(
                vertices,
                e.at,
                0.,
                [0.; 3],
                if arrow { [0.03, 0.03, 0.22] } else { [0.09; 3] },
                if arrow {
                    [0.45, 0.28, 0.14]
                } else {
                    [0.9, 0.93, 1.]
                },
            );
        }
        Body::Thrown { item, velocity } => {
            let arrow = item == 262;
            cuboid(
                vertices,
                e.at,
                velocity[0].atan2(velocity[2]),
                [0.; 3],
                if arrow {
                    [0.035, 0.035, 0.24]
                } else {
                    [0.1; 3]
                },
                if arrow {
                    [0.47, 0.32, 0.16]
                } else if matches!(item, 51 | 377) {
                    [1., 0.38, 0.06]
                } else if item == 373 {
                    [0.65, 0.36, 0.86]
                } else if item == 344 {
                    [0.86, 0.80, 0.69]
                } else if item == 368 {
                    [0.12, 0.41, 0.39]
                } else {
                    [0.89, 0.95, 1.]
                },
            );
        }
        Body::Vehicle(kind, yaw) => crate::machine_art::vehicle(vertices, e.at, yaw, kind),
        Body::Drop(s) => {
            let col = match s.id {
                4 | 1 => [0.49, 0.5, 0.5],
                17 | 5 => [0.56, 0.39, 0.2],
                35 => [0.9, 0.87, 0.8],
                _ => [0.72, 0.58, 0.32],
            };
            cuboid(vertices, e.at, 0.6, [0., 0.18, 0.], [0.14; 3], col);
        }
        Body::Creature(Creature::Ghast) => {
            cuboid(
                vertices,
                e.at,
                0.,
                [0., 0.9, 0.],
                [0.95; 3],
                [0.84, 0.83, 0.8],
            );
            for x in [-0.55, 0., 0.55] {
                for z in [-0.48, 0.48] {
                    cuboid(
                        vertices,
                        e.at,
                        0.,
                        [x, -0.34, z],
                        [0.12, 0.38, 0.12],
                        [0.7, 0.67, 0.64],
                    );
                }
            }
        }
        Body::Creature(Creature::MagmaCube) => {
            for i in 0..4 {
                cuboid(
                    vertices,
                    e.at,
                    0.,
                    [0., 0.12 + i as f32 * 0.25, 0.],
                    [0.47, 0.11, 0.47],
                    if i % 2 == 0 {
                        [0.3, 0.05, 0.02]
                    } else {
                        [0.89, 0.28, 0.02]
                    },
                );
            }
        }
        Body::Creature(Creature::Blaze) => {
            cuboid(
                vertices,
                e.at,
                0.,
                [0., 1.26, 0.],
                [0.24; 3],
                [0.92, 0.68, 0.12],
            );
            for i in 0..6 {
                let angle = i as f32 * 1.047;
                cuboid(
                    vertices,
                    e.at,
                    angle,
                    [
                        angle.cos() * 0.4,
                        0.65 + 0.12 * (i % 2) as f32,
                        angle.sin() * 0.4,
                    ],
                    [0.075, 0.38, 0.075],
                    [1., 0.48, 0.04],
                );
            }
        }
        Body::Creature(Creature::Pigman | Creature::Zombie) => {
            cuboid(
                vertices,
                e.at,
                0.,
                [0., 1.4, 0.],
                [0.23, 0.23, 0.23],
                if matches!(e.body, Body::Creature(Creature::Pigman)) {
                    [0.78, 0.48, 0.39]
                } else {
                    [0.31, 0.46, 0.22]
                },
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
        Body::Creature(_) | Body::Young(_) | Body::SaddledPig | Body::ChargedCreeper => {
            let kind = match e.body {
                Body::Creature(k) | Body::Young(k) => k,
                Body::ChargedCreeper => Creature::Creeper,
                _ => Creature::Pig,
            };
            if matches!(e.body, Body::SaddledPig) {
                cuboid(
                    vertices,
                    e.at,
                    0.,
                    [0., 1., 0.05],
                    [0.34, 0.05, 0.23],
                    [0.38, 0.19, 0.09],
                );
            }
            if draw_wild(vertices, e, kind) {
                return;
            }
            let start = vertices.len();
            let col = match kind {
                Creature::Sheep if e.fleece & 16 != 0 => [0.68, 0.62, 0.57],
                Creature::Sheep => {
                    crate::item_art::DYES[usize::from(e.fleece & 15)].map(|v| f32::from(v) / 255.)
                }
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

fn draw_wild(
    vertices: &mut Vec<Vertex>,
    e: &rustcraft_survival::life::Entity,
    kind: rustcraft_survival::life::Creature,
) -> bool {
    use rustcraft_survival::life::Creature::*;
    let mut part = |pos, half, colour| cuboid(vertices, e.at, 0., pos, half, colour);
    match kind {
        Enderman | Skeleton | Villager | SnowGolem => {
            let (height, col) = match kind {
                Enderman => (2.8, [0.06, 0.05, 0.08]),
                Skeleton => (1.85, [0.77, 0.76, 0.68]),
                SnowGolem => (1.8, [0.94, 0.97, 0.98]),
                _ => (1.9, [0.48, 0.31, 0.21]),
            };
            part([0., height * 0.61, 0.], [0.24, height * 0.18, 0.15], col);
            part(
                [0., height * 0.87, 0.],
                [0.21; 3],
                if kind == SnowGolem {
                    [0.91, 0.47, 0.10]
                } else {
                    col
                },
            );
            for x in [-0.14, 0.14] {
                part([x, height * 0.22, 0.], [0.07, height * 0.22, 0.08], col);
            }
            if kind == Enderman {
                for x in [-0.10, 0.10] {
                    part(
                        [x, height * 0.90, -0.213],
                        [0.055, 0.018, 0.01],
                        [0.79, 0.25, 0.87],
                    );
                }
            }
            if kind == Villager {
                part(
                    [0., height * 0.84, -0.23],
                    [0.07, 0.10, 0.06],
                    [0.73, 0.51, 0.39],
                );
            }
        }
        Slime => {
            part([0., 0.46, 0.], [0.45; 3], [0.44, 0.70, 0.25]);
        }
        Squid => {
            part([0., 0.55, 0.], [0.27, 0.33, 0.27], [0.17, 0.24, 0.37]);
            for x in [-0.20, 0.20] {
                for z in [-0.20, 0.20] {
                    part([x, 0.12, z], [0.05, 0.20, 0.05], [0.19, 0.29, 0.42]);
                }
            }
        }
        Spider | CaveSpider | Silverfish => {
            let col = if kind == CaveSpider {
                [0.12, 0.29, 0.25]
            } else if kind == Silverfish {
                [0.48, 0.47, 0.44]
            } else {
                [0.20, 0.15, 0.15]
            };
            part([0., 0.27, 0.], [0.30, 0.19, 0.42], col);
            for z in [-0.27, -0.09, 0.09, 0.27] {
                part([0., 0.13, z], [0.52, 0.045, 0.045], col);
            }
        }
        Creeper => {
            if matches!(e.body, rustcraft_survival::life::Body::ChargedCreeper) {
                for x in [-0.25, 0.25] {
                    part([x, 0.85, 0.], [0.028, 0.58, 0.2], [0.36, 0.76, 1.]);
                }
                part([0., 1.58, 0.], [0.27, 0.032, 0.25], [0.68, 0.88, 1.]);
            }
            part([0., 0.75, 0.], [0.21, 0.42, 0.15], [0.26, 0.55, 0.18]);
            part([0., 1.35, 0.], [0.23; 3], [0.36, 0.61, 0.24]);
            for z in [-0.16, 0.16] {
                part([0., 0.17, z], [0.24, 0.17, 0.14], [0.19, 0.38, 0.11]);
            }
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::life::{Body, Creature, Entity};
    use std::collections::HashMap;

    #[test]
    fn shared_creature_models_preserve_shape_and_fleece() {
        let mut e: Entity = serde_json::from_value(serde_json::json!({
            "body": {"Creature":"Sheep"}, "id": 1, "health": 8,
            "at": [0., 0., 0.], "age": 0
        }))
        .unwrap();
        let mut models = HashMap::<CreatureModel, Vec<Vertex>>::new();
        for body in [
            Body::Creature(Creature::Sheep),
            Body::Young(Creature::Sheep),
            Body::Creature(Creature::Pig),
            Body::SaddledPig,
            Body::Creature(Creature::Creeper),
            Body::ChargedCreeper,
        ] {
            e.body = body;
            for fleece in [0, 1, 15, 16, 31] {
                e.fleece = fleece;
                e.at = [5.25, 64.125, -8.5];
                let mut direct = Vec::new();
                append_entity(&mut direct, &e);
                let at = Vec3::from(e.at);
                e.at = [0.; 3];
                let model = models
                    .entry(CreatureModel::of(&e).unwrap())
                    .or_insert_with(|| {
                        let mut local = Vec::new();
                        append_entity(&mut local, &e);
                        local
                    });
                assert_eq!(model.len(), direct.len());
                for (local, world) in model.iter().zip(direct) {
                    assert_eq!(local.color, world.color);
                    assert_eq!(local.tile, world.tile);
                    assert!((Vec3::from(local.pos) + at).abs_diff_eq(Vec3::from(world.pos), 1e-5));
                }
            }
        }
    }
}
