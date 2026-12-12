use crate::terrain::Vertex;
use glam::Vec3;
use rustcraft_net::Peer;

/// One model unit is one skin texel. All faces are wound outwards,
/// with the explorer looking down -Z at zero yaw.
pub fn append_peer(vertices: &mut Vec<Vertex>, p: &Peer, layer: u32, stride: f32) {
    let rotation = glam::Quat::from_rotation_y(-p.yaw);
    let scale = 1.8 / 32.;
    let crouch = if p.sneak { 2. } else { 0. };
    let hand = if p.held.is_some() {
        0.4 + stride * 0.55
    } else {
        stride
    };
    for (center, size, origin, outer, pivot, angle) in [
        ([0., 28., 0.], [8., 8., 8.], [0, 0], [32, 0], 24., p.pitch),
        ([0., 18., 0.], [8., 12., 4.], [16, 16], [16, 32], 18., 0.),
        ([6., 18., 0.], [4., 12., 4.], [40, 16], [40, 32], 23., hand),
        (
            [-6., 18., 0.],
            [4., 12., 4.],
            [32, 48],
            [48, 48],
            23.,
            -stride,
        ),
        ([2., 6., 0.], [4., 12., 4.], [0, 16], [0, 32], 12., -stride),
        ([-2., 6., 0.], [4., 12., 4.], [16, 48], [0, 48], 12., stride),
    ] {
        let joint = Vec3::Y * pivot;
        let offset = if pivot > 12. {
            -Vec3::Y * crouch
        } else {
            Vec3::ZERO
        };
        let bend = glam::Quat::from_rotation_x(angle);
        let [w, h, d] = size;
        for ([u, v], inflate) in [(origin, 0.), (outer, if h == 8. { 0.5 } else { 0.23 })] {
            let u = u as f32;
            let v = v as f32;
            let half = Vec3::from(size) * 0.5 + Vec3::splat(inflate);
            let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
            for (normal, right, down, left, top, width, height, shade) in [
                (-z, -x, -y, u + d, v + d, w, h, 1.),
                (z, x, -y, u + d + w + d, v + d, w, h, 0.89),
                (x, -z, -y, u, v + d, d, h, 0.83),
                (-x, z, -y, u + d + w, v + d, d, h, 0.83),
                (y, -x, -z, u + d, v, w, d, 1.),
                (-y, -x, z, u + d + w, v, w, d, 0.65),
            ] {
                for (a, b) in [(0., 0.), (0., 1.), (1., 1.), (0., 0.), (1., 1.), (1., 0.)] {
                    let local = Vec3::from(center)
                        + half * (normal + right * (2. * a - 1.) + down * (2. * b - 1.));
                    let world = Vec3::from(p.feet)
                        + rotation * (offset + joint + bend * (local - joint)) * scale;
                    vertices.push(Vertex {
                        pos: world.to_array(),
                        color: [
                            left + 0.01 + a * (width - 0.02),
                            top + 0.01 + b * (height - 0.02),
                            shade,
                        ],
                        tile: (400 + layer) | (511 << 9),
                    });
                }
            }
        }
    }
    let mut plate =
        |slot: usize, center: [f32; 3], half: [f32; 3], pivot: f32, angle: f32, tone: f32| {
            let tint = match p.armor[slot] {
                298..=301 => [0.54, 0.31, 0.19],
                302..=305 => [0.44, 0.48, 0.54],
                306..=309 => [0.79, 0.84, 0.85],
                310..=313 => [0.26, 0.85, 0.79],
                314..=317 => [0.98, 0.72, 0.21],
                _ => return,
            };
            let start = vertices.len();
            cuboid(
                vertices,
                [0.; 3],
                0.,
                center,
                half,
                tint.map(|v| (v * tone).min(1.)),
            );
            let joint = Vec3::Y * pivot;
            let bend = glam::Quat::from_rotation_x(angle);
            let offset = if pivot > 12. {
                -Vec3::Y * crouch
            } else {
                Vec3::ZERO
            };
            for v in &mut vertices[start..] {
                let pos = offset + joint + bend * (Vec3::from(v.pos) - joint);
                v.pos = (Vec3::from(p.feet) + rotation * pos * scale).to_array();
            }
        };
    plate(0, [0., 31.6, 0.], [4.8, 1.25, 4.8], 24., p.pitch, 1.);
    plate(0, [0., 30.6, -4.85], [4.84, 0.32, 0.14], 24., p.pitch, 0.63);
    plate(0, [0., 27.5, 4.5], [4.7, 3., 0.35], 24., p.pitch, 0.82);
    plate(1, [0., 18.8, 0.], [4.4, 5.55, 2.5], 18., 0., 1.);
    plate(1, [0., 14.3, 0.], [4.48, 0.85, 2.55], 18., 0., 0.53);
    plate(1, [0., 14.3, -2.65], [1.12, 0.9, 0.15], 18., 0., 1.28);
    plate(1, [0., 23.2, -2.59], [2.6, 1.2, 0.15], 18., 0., 0.73);
    for side in [-1., 1.] {
        let arm = if side > 0. { hand } else { -stride };
        let leg = -side * stride;
        plate(
            0,
            [4.45 * side, 27.5, 0.],
            [0.38, 2.9, 4.6],
            24.,
            p.pitch,
            0.9,
        );
        plate(1, [6. * side, 22., 0.], [2.52, 2.4, 2.55], 23., arm, 1.08);
        plate(1, [6. * side, 20., 0.], [2.58, 0.55, 2.63], 23., arm, 0.67);
        plate(2, [2. * side, 8.1, 0.], [2.27, 4.2, 2.35], 12., leg, 0.88);
        plate(
            2,
            [2. * side, 6., -2.38],
            [1.65, 1.34, 0.23],
            12.,
            leg,
            1.13,
        );
        plate(3, [2. * side, 2., -0.3], [2.39, 2., 2.76], 12., leg, 1.);
        plate(
            3,
            [2. * side, 0.47, -0.3],
            [2.43, 0.47, 2.81],
            12.,
            leg,
            0.52,
        );
    }
    if let Some(stack) = p.held {
        let wrist = Vec3::new(6., 23. - crouch, 0.)
            + glam::Quat::from_rotation_x(hand) * Vec3::new(0., -10., -3.6);
        let pos = Vec3::from(p.feet) + rotation * wrist * scale;
        miniature(vertices, pos.to_array(), p.yaw, stack);
    }
}

pub fn miniature(out: &mut Vec<Vertex>, at: [f32; 3], yaw: f32, s: rustcraft_survival::Stack) {
    use rustcraft_voxel::{Block, shape};
    let block = Block::from_item(s.id, s.meta).filter(|_| s.id > 0);
    if let Some(b) = block.filter(|&b| !crate::terrain::plant(b)) {
        let shape = shape::at(b, [Block::Air; 4], false);
        let height = shape
            .parts()
            .iter()
            .map(|part| part.max[1])
            .max()
            .unwrap_or(16);
        let center = Vec3::new(8., f32::from(height) / 2., 8.);
        for part in shape.parts() {
            let start = out.len();
            let low = Vec3::from(part.min.map(f32::from));
            let high = Vec3::from(part.max.map(f32::from));
            cuboid(
                out,
                at,
                yaw,
                (((low + high) * 0.5 - center) * (0.28 / 16.)).to_array(),
                ((high - low) * (0.14 / 16.)).to_array(),
                crate::terrain::color(b, 1, true),
            );
            for (i, face) in out[start..].as_chunks_mut::<6>().0.iter_mut().enumerate() {
                let side = match i {
                    2 => 2,
                    3 => 1,
                    _ => 0,
                };
                for v in face {
                    v.tile =
                        crate::terrain::face_tile(b, side) | crate::terrain::MINIATURE | (511 << 9);
                }
            }
        }
        return;
    }
    // Flat items turn with the wrist or bob above the floor. Both sides share
    // the same atlas as the hotbar, with the same cutouts and variant colors.
    let [u, v] = crate::item_art::sprite_origin(s).map(|n| n as f32);
    let right = Vec3::new(yaw.cos(), 0., yaw.sin()) * 0.41;
    let tile = block.map_or(480, |b| {
        crate::terrain::face_tile(b, 0) | crate::terrain::MINIATURE
    });
    for side in [1., -1.] {
        for (a, b) in [(0., 0.), (1., 0.), (1., 1.), (0., 0.), (1., 1.), (0., 1.)] {
            let pos = Vec3::from(at) + right * (a - 0.5) * side + Vec3::Y * (0.5 - b) * 0.41;
            out.push(Vertex {
                pos: pos.to_array(),
                color: block.map_or([u + 0.01 + a * 15.98, v + 0.01 + b * 15.98, 1.], |b| {
                    crate::terrain::color(b, 1, true)
                }),
                tile: tile | (511 << 9),
            });
        }
    }
}

#[test]
fn miniatures_keep_block_shapes_and_item_atlas_coordinates() {
    use rustcraft_survival::Stack;
    let mut v = vec![];
    miniature(&mut v, [0.; 3], 0., Stack::one(53));
    assert_eq!(v.len(), 72);
    v.clear();
    miniature(&mut v, [0.; 3], 0., Stack::one(264));
    let [x, y] = crate::item_art::sprite_origin(Stack::one(264));
    assert_eq!(v.len(), 12);
    assert!(v.iter().all(|a| (a.tile & 511) == 480
        && a.color[0] as u32 / 16 == x / 16
        && a.color[1] as u32 / 16 == y / 16));
}

pub(crate) fn cuboid(
    vertices: &mut Vec<Vertex>,
    feet: [f32; 3],
    yaw: f32,
    offset: [f32; 3],
    half: [f32; 3],
    color: [f32; 3],
) {
    let (s, c) = yaw.sin_cos();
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
        Body::Drop(s) => miniature(vertices, [e.at[0], e.at[1] + 0.2, e.at[2]], 0.6, s),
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
            let mut part = |offset, half, color| cuboid(vertices, e.at, 0., offset, half, color);
            let ink = [0.095, 0.068, 0.095];
            if kind == Creature::Chicken {
                let gold = [0.97, 0.61, 0.16];
                part([0., 0.36, 0.], [0.20, 0.16, 0.25], col);
                part([0., 0.59, -0.18], [0.14, 0.17, 0.14], col);
                part([0., 0.56, -0.36], [0.11, 0.04, 0.055], gold);
                part([0., 0.46, -0.34], [0.05, 0.06, 0.03], [0.8, 0.18, 0.1]);
                part([0., 0.79, -0.16], [0.035, 0.05, 0.10], [0.84, 0.22, 0.15]);
                for side in [-1., 1.] {
                    part([side * 0.08, 0.64, -0.322], [0.025, 0.026, 0.008], ink);
                    part(
                        [side * 0.2, 0.36, 0.02],
                        [0.044, 0.13, 0.18],
                        [0.8, 0.77, 0.64],
                    );
                    part([side * 0.094, 0.11, 0.], [0.026, 0.11, 0.034], gold);
                }
            } else {
                let wool = kind == Creature::Sheep && e.fleece & 16 == 0;
                let wolf = kind == Creature::Wolf;
                let cow = matches!(kind, Creature::Cow | Creature::Mooshroom);
                let col = if wolf { [0.65, 0.65, 0.61] } else { col };
                part(
                    [0., 0.70, 0.],
                    if wool {
                        [0.39, 0.335, 0.53]
                    } else {
                        [0.34, 0.29, 0.49]
                    },
                    col,
                );
                let face = if kind == Creature::Sheep {
                    [0.66, 0.53, 0.43]
                } else {
                    col
                };
                part([0., 0.89, -0.47], [0.23; 3], face);
                if wool {
                    part([0., 1.085, -0.46], [0.256, 0.084, 0.25], col);
                }
                let snout = if wolf {
                    ink
                } else if kind == Creature::Pig {
                    [0.76, 0.36, 0.38]
                } else {
                    [0.85, 0.65, 0.54]
                };
                part([0., 0.805, -0.714], [0.14, 0.071, 0.048], snout);
                for side in [-1., 1.] {
                    part([side * 0.14, 0.96, -0.704], [0.037, 0.041, 0.01], ink);
                    part([side * 0.068, 0.804, -0.764], [0.021, 0.022, 0.006], ink);
                    part([side * 0.233, 1.037, -0.48], [0.061, 0.054, 0.068], face);
                    if cow || wolf {
                        part(
                            [side * 0.17, 1.15, -0.44],
                            [0.044, 0.088, 0.046],
                            if cow { [0.9, 0.81, 0.66] } else { ink },
                        );
                    }
                }
                if cow {
                    for (y, z) in [(0.81, 0.21), (0.56, -0.17)] {
                        part([0., y, z], [0.344, 0.15, 0.128], [0.86, 0.81, 0.7]);
                    }
                }
                for x in [-0.21, 0.21] {
                    for z in [-0.32, 0.32] {
                        let start = vertices.len();
                        cuboid(
                            vertices,
                            e.at,
                            0.,
                            [x, 0.25, z],
                            [0.09, 0.24, 0.1],
                            if kind == Creature::Pig {
                                col
                            } else {
                                [0.34, 0.27, 0.21]
                            },
                        );
                        for v in &mut vertices[start..] {
                            v.tile = u32::from(x * z > 0.);
                        }
                    }
                }
            }
            if matches!(e.body, Body::Young(_)) {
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
