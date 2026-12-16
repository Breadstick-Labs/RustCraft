//! Everything needed to build a shared model is part of its cache key.
use super::{Vertex, animals, cuboid};
use rustcraft_survival::life::{Body, Creature, Entity, Point};

/// Creature shape and base colors are shared across positions, light levels,
/// and damage flashes. Vehicles and projectiles have per-instance orientations.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreatureModel {
    Adult(Creature, u8),
    Young(Creature, u8),
    SaddledPig,
    ChargedCreeper,
}

impl CreatureModel {
    pub fn of(entity: &Entity) -> Option<Self> {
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

    pub fn append(self, vertices: &mut Vec<Vertex>, at: Point) {
        let (kind, fleece) = match self {
            Self::Adult(Creature::Ghast, _) => return ghast(vertices, at),
            Self::Adult(Creature::MagmaCube, _) => return magma_cube(vertices, at),
            Self::Adult(Creature::Blaze, _) => return blaze(vertices, at),
            Self::Adult(Creature::Zombie, _) => return zombie(vertices, at, false),
            Self::Adult(Creature::Pigman, _) => return zombie(vertices, at, true),
            Self::Adult(kind, fleece) => (kind, fleece),
            // Size belongs to the instance's model, including species that
            // don't use the farm animal builder. Keep the feet anchored.
            Self::Young(kind, fleece) => {
                let start = vertices.len();
                Self::Adult(kind, fleece).append(vertices, at);
                let scale = match kind {
                    Creature::Slime | Creature::MagmaCube => 0.5,
                    _ => 0.58,
                };
                for vertex in &mut vertices[start..] {
                    for (value, origin) in vertex.pos.iter_mut().zip(at) {
                        *value = origin + (*value - origin) * scale;
                    }
                }
                return;
            }

            Self::ChargedCreeper => (Creature::Creeper, 0),
            Self::SaddledPig => {
                cuboid(
                    vertices,
                    at,
                    0.,
                    [0., 1., 0.05],
                    [0.34, 0.05, 0.23],
                    [0.38, 0.19, 0.09],
                );

                (Creature::Pig, 0)
            }
        };
        if !draw_wild(vertices, at, kind, self == Self::ChargedCreeper) {
            animals::draw(vertices, at, kind, fleece);
        }
    }
}

fn ghast(vertices: &mut Vec<Vertex>, at: Point) {
    cuboid(
        vertices,
        at,
        0.,
        [0., 0.9, 0.],
        [0.95; 3],
        [0.84, 0.83, 0.8],
    );
    for x in [-0.55, 0., 0.55] {
        for z in [-0.48, 0.48] {
            cuboid(
                vertices,
                at,
                0.,
                [x, -0.34, z],
                [0.12, 0.38, 0.12],
                [0.7, 0.67, 0.64],
            );
        }
    }
}

fn magma_cube(vertices: &mut Vec<Vertex>, at: Point) {
    for i in 0..4 {
        cuboid(
            vertices,
            at,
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

fn blaze(vertices: &mut Vec<Vertex>, at: Point) {
    cuboid(
        vertices,
        at,
        0.,
        [0., 1.26, 0.],
        [0.24; 3],
        [0.92, 0.68, 0.12],
    );
    for i in 0..6 {
        let angle = i as f32 * 1.047;
        cuboid(
            vertices,
            at,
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

fn zombie(vertices: &mut Vec<Vertex>, at: Point, pigman: bool) {
    cuboid(
        vertices,
        at,
        0.,
        [0., 1.4, 0.],
        [0.23, 0.23, 0.23],
        if pigman {
            [0.78, 0.48, 0.39]
        } else {
            [0.31, 0.46, 0.22]
        },
    );
    cuboid(
        vertices,
        at,
        0.,
        [0., 0.88, 0.],
        [0.29, 0.32, 0.18],
        [0.15, 0.42, 0.43],
    );
    for x in [-0.14, 0.14] {
        cuboid(
            vertices,
            at,
            0.,
            [x, 0.28, 0.],
            [0.12, 0.28, 0.13],
            [0.23, 0.23, 0.37],
        );
    }
}

fn draw_wild(vertices: &mut Vec<Vertex>, at: Point, kind: Creature, charged: bool) -> bool {
    use rustcraft_survival::life::Creature::*;
    let mut part = |pos, half, colour| cuboid(vertices, at, 0., pos, half, colour);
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
            if charged {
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
