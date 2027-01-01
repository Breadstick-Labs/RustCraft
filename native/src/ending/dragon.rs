//! A dark glider with swept, jointed wings. Local +Z follows Dragon::head,
//! so both the face and the body remain on the encounter's hit volumes.
use super::{Dragon, Vec3, Vertex, triangle};
use crate::avatars::{cuboid, projectiles::luminous};
use glam::{Mat3, vec3};

use crate::avatars::rig::{
    STRIDE,
    uv::{self, Face},
};

// Preserve the tapered wing spars and two-sided membrane triangles.
// Positions change each beat. Part order and UVs are stable.
#[derive(Clone, Copy)]
enum Shape {
    Box,
    Spar,
    Sail,
}

impl Shape {
    fn corner(self, i: usize) -> (Face, [u16; 2]) {
        use Face::*;
        const QUAD: [[u16; 2]; 6] = [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]];
        match self {
            Self::Box => {
                let face = Face::ALL[i / 6];
                (face, face.corner(i % 6))
            }
            Self::Spar if i < 24 => ([PosX, Front, NegX, Back][i / 6], QUAD[i % 6]),
            // taper emits alternating triangles across both ends.
            Self::Spar => {
                const CAP: [[u16; 2]; 12] = [
                    [0, 0],
                    [1, 1],
                    [1, 0],
                    [0, 0],
                    [1, 0],
                    [1, 1],
                    [0, 0],
                    [0, 1],
                    [1, 1],
                    [0, 0],
                    [1, 1],
                    [0, 1],
                ];
                (if i % 6 < 3 { Bottom } else { Top }, CAP[i - 24])
            }
            Self::Sail => (Front, [[0, 0], [1, 1], [0, 1], [0, 0], [0, 1], [1, 1]][i]),
        }
    }
}

struct Mesh<'a> {
    points: &'a mut Vec<Vertex>,
    slots: &'static [[u8; STRIDE]],
    part: usize,
    group: u8,
}

impl Mesh<'_> {
    fn finish(&mut self, shape: Shape) {
        let slot = &self.slots[self.part];
        self.part += 1;
        debug_assert_eq!(self.part, u16::from_le_bytes([slot[0], slot[1]]) as usize);
        debug_assert_eq!(slot[2], shape as u8);
        debug_assert_eq!(slot[9], self.group);
    }
}

// The encounter moves every point, but topology and skin addresses are
// immutable. Resolve the tapered faces and both sail windings once per look.
// Repaints keep the same coordinates throughout their lifetime.
fn coordinates(slots: &[[u8; STRIDE]]) -> &'static [[f32; 2]] {
    use std::sync::OnceLock;
    static UVS: OnceLock<Vec<[f32; 2]>> = OnceLock::new();
    UVS.get_or_init(|| {
        let mut points = Vec::new();
        for slot in slots {
            let shape = [Shape::Box, Shape::Spar, Shape::Sail][usize::from(slot[2])];
            let (origin, size) = uv::unpack(slot);
            let count = if matches!(shape, Shape::Sail) { 6 } else { 36 };
            for i in 0..count {
                let (face, corner) = shape.corner(i);
                points.push(
                    uv::net(origin, size, face)
                        .texel(corner)
                        .map(|v| f32::from(v) / 16.),
                );
            }
        }
        points
    })
}

fn block(v: &mut Mesh, at: [f32; 3], half: [f32; 3]) {
    cuboid(v.points, [0.; 3], 0., at, half, [1.; 3]);
    v.finish(Shape::Box);
}

fn taper(v: &mut Mesh, from: Vec3, to: Vec3, start: f32, end: f32) {
    super::taper(v.points, from, to, start, end, [1.; 3]);
    v.finish(Shape::Spar);
}

pub(super) fn append(v: &mut Vec<Vertex>, dragon: &Dragon) {
    let slots = crate::textures::mob::catalog().boxes("Dragon");
    let start = v.len();
    let v = &mut Mesh {
        points: v,
        slots,
        part: 0,
        group: 0,
    };
    let phase = dragon.wing_phase();
    let beat = phase.sin();
    let (chest, depth) = (-0.09, 1.24);
    block(v, [0., 0.03, chest], [1.08, 0.86, depth]);
    block(v, [0., 0.02, -1.48], [0.88, 0.69, 0.96]);

    // Set the chest back to expose the slender stepped neck without
    // moving the face off its encounter position.
    block(v, [0., 0.18, 0.57], [1.18, 0.77, 0.50]);
    block(v, [0., 0.32, 1.65], [0.62, 0.56, 0.62]);
    block(v, [0., 0.56, 2.79], [0.45, 0.46, 0.71]);
    block(v, [0., -0.84, 0.04], [0.81, 0.09, 1.04]);

    for (z, y, height) in [
        (3., 0.99, 0.34),
        (1.96, 0.86, 0.46),
        (0.92, 0.92, 0.53),
        (0.22, 0.82, 0.58),
        (-0.69, 0.82, 0.46),
        (-1.55, 0.64, 0.38),
    ] {
        spine(v, vec3(0., y, z), height);
    }

    block(v, [0., -0.29, 1.63], [0.51, 0.11, 0.50]);

    v.group = 1;
    head(v);
    v.group = 2;
    tail(v, phase);
    for side in [-1., 1.] {
        v.group = if side < 0. { 4 } else { 5 };
        wing(v, side, phase);
        v.group = if side < 0. { 6 } else { 7 };
        let foreleg = 0.88;
        for z in [foreleg, -1.43] {
            // Fold the forelegs under the breast and trail the hind
            // feet. The ankle follows the beat without opening a gap.
            let front = z > 0.;
            let hip = vec3(side * 0.90, -0.28, z);
            let knee = if front {
                vec3(side * 1.07, -0.87, z - 0.55)
            } else {
                vec3(side * 1.13, -1.06, z - 0.18)
            };
            let ankle = knee + vec3(0., 0.07 * beat - 0.16, if front { 0.48 } else { -0.84 });
            let toes = ankle + vec3(0., -0.05, if front { 0.28 } else { -0.36 });
            taper(v, hip, knee, 0.34, 0.27);
            taper(v, knee - (ankle - knee) * 0.19, ankle, 0.22, 0.16);
            taper(v, ankle.lerp(knee, 0.16), toes, 0.18, 0.14);
            block(v, toes.to_array(), [0.14, 0.07, 0.08]);
        }
    }

    debug_assert_eq!(v.part, v.slots.len());
    let heading = Mat3::from_rotation_y(-dragon.heading());
    // Move U past the largest atlas width for the independent hurt layer.
    let hurt = if dragon.hurt_flash() { 4096. } else { 0. };
    let texels = coordinates(slots);
    debug_assert_eq!(v.points.len() - start, texels.len());
    for (vertex, &[u, v]) in v.points[start..].iter_mut().zip(texels) {
        // Share the encounter vertex stream by carrying UV and negative
        // directional shade in RGB. The tile still carries light and motion.
        vertex.color = [u + hurt, v, -vertex.color[0]];
        vertex.pos = (Vec3::from(dragon.position) + heading * Vec3::from(vertex.pos)).to_array();
    }
}

#[test]
fn dragon_hit_tints_the_body_without_changing_the_flight_pose() {
    {
        let mut dragon = Dragon::new(73);
        let mut normal = Vec::new();
        append(&mut normal, &dragon);
        assert!(dragon.hit(3, true));
        let mut hit = Vec::new();
        append(&mut hit, &dragon);
        assert_eq!(normal.len(), hit.len());

        for (a, b) in normal.iter().zip(&hit) {
            assert_eq!(a.pos, b.pos);
            assert_eq!(a.tile, b.tile);
            assert_eq!(b.color, [a.color[0] + 4096., a.color[1], a.color[2]]);
            assert!((0.0..4096.).contains(&a.color[0]));
            assert!((0.0..4096.).contains(&a.color[1]));
            assert!((-1.1..0.).contains(&a.color[2]));
        }
    }
}

fn head(v: &mut Mesh) {
    block(v, [0., 0.44, 3.98], [0.81, 0.56, 0.71]);
    block(v, [0., 0.89, 4.02], [0.66, 0.19, 0.51]);
    block(v, [0., 0.37, 4.91], [0.56, 0.19, 0.49]);
    block(v, [0., 0.08, 4.87], [0.51, 0.12, 0.42]);
    block(v, [0., -0.04, 4.88], [0.53, 0.075, 0.45]);
    block(v, [0., 0.63, 4.56], [0.22, 0.11, 0.34]);
    for s in [-1., 1.] {
        // Wrap the eyes onto the temples for a readable side profile.
        block(v, [s * 0.64, 0.65, 4.53], [0.195, 0.17, 0.19]);
        // Lay the pupil between two strips of iris. At landscape-camera
        // distances, two thin faces drawn on top of one another compete
        // for depth and one pupil can disappear as the camera moves.
        let start = v.points.len();
        for (x, half) in [(0.555, 0.055), (0.770, 0.08)] {
            block(v, [s * x, 0.64, 4.62], [half, 0.085, 0.19]);
        }

        luminous(&mut v.points[start..]);
        block(v, [s * 0.65, 0.64, 4.62], [0.04, 0.085, 0.19]);
        block(v, [s * 0.68, 0.83, 4.44], [0.20, 0.09, 0.32]);
        block(v, [s * 0.35, 0.49, 5.33], [0.095, 0.093, 0.11]);
        block(v, [s * 0.46, 0.105, 5.29], [0.078, 0.12, 0.10]);

        block(v, [s * 0.59, 1.15, 3.69], [0.16, 0.22, 0.23]);
        block(v, [s * 0.59, 1.41, 3.42], [0.13, 0.12, 0.24]);
    }
}

fn spine(v: &mut Mesh, root: Vec3, height: f32) {
    let half = height * 0.33;
    block(
        v,
        (root + Vec3::Y * half).to_array(),
        [half, half, half * 1.2],
    );
}

fn tail(v: &mut Mesh, phase: f32) {
    let mut from = vec3(0., 0.03, -2.10);
    for i in 1..=7 {
        let u = i as f32;
        let wave = phase * 0.32 - u * 0.51;
        let arch = 0.57 * (u * 0.64).sin() + 0.125 * u;
        let to = vec3(
            wave.sin() * u * 0.27,
            0.05 + arch + wave.cos() * u * 0.054,
            -2.10 - u * 0.76,
        );
        let radius = 0.65 - u * 0.074;
        // Overlap each joint slightly so a turn never opens a seam.
        let lip = (to - from) * 0.13;
        let width = radius + 0.07;

        taper(v, from - lip, to + lip, width, radius);
        if i == 1 {
            spine(v, from.lerp(to, 0.45) + Vec3::Y * radius, radius * 0.64);
        }
        from = to;
    }
    let tip = from - Vec3::Z * 0.75;

    taper(v, from, tip, 0.15, 0.055);
}

// Back-face culling is active for actors. Folded membranes need both sides,
// with a deeper shade on the underside when viewed from the island.
fn membrane(v: &mut Mesh, a: Vec3, b: Vec3, c: Vec3) {
    let (b, c) = if (b - a).cross(c - a).y > 0. {
        (b, c)
    } else {
        (c, b)
    };
    triangle(v.points, [a, b, c], [1.; 3]);
    triangle(v.points, [a, c, b], [0.79; 3]);
    v.finish(Shape::Sail);
}

fn wing(v: &mut Mesh, side: f32, phase: f32) {
    // The hand leads the tips. Pulling them in at each extreme keeps the
    // outer wing from stretching and preserves the fixed Studio framing.
    let beat = phase.sin();
    let tip_beat = (phase - 0.29).sin();
    let reach = tip_beat * tip_beat;
    let p = |x, y, z| vec3(side * x, y, z);
    let root = p(0.75, 0.38, -2.08);
    let shoulder = p(0.81, 0.61, 0.96);
    let wrist = p(3.67 - reach * 0.18, 1.78 + beat * 1.39, 2.66);

    // Tension follows the three fingers. Each bay between them draws
    // inward and cups upward, lagging the wrist on the upstroke.
    let tip = p(7.88 - reach * 0.47, 0.48 + tip_beat * 2.61, -0.94);
    let middle = p(5.72 - reach * 0.21, 0.17 + tip_beat * 2.08, -3.53);
    let inner = p(3.04, 0.20 + tip_beat * 1.24, -3.72);
    let scallop = |a: Vec3, b| a.midpoint(b).lerp(wrist, 0.25) + Vec3::Y * (0.14 - 0.18 * beat);
    let inboard = scallop(inner, middle);
    let outboard = scallop(middle, tip);
    membrane(v, root, shoulder, wrist);
    membrane(v, root, wrist, inner);
    membrane(v, wrist, inner, inboard);
    membrane(v, wrist, inboard, middle);
    membrane(v, wrist, middle, outboard);
    membrane(v, wrist, outboard, tip);
    taper(v, shoulder, wrist, 0.26, 0.19);
    taper(v, wrist, tip, 0.21, 0.075);
    taper(v, wrist, inner, 0.13, 0.048);
    taper(v, wrist, middle, 0.13, 0.05);
}
