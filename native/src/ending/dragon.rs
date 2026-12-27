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
fn coordinates(ornate: bool, slots: &[[u8; STRIDE]]) -> &'static [[f32; 2]] {
    use std::sync::OnceLock;
    static UVS: [OnceLock<Vec<[f32; 2]>>; 2] = [OnceLock::new(), OnceLock::new()];
    UVS[usize::from(ornate)].get_or_init(|| {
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

pub(super) fn append(v: &mut Vec<Vertex>, dragon: &Dragon, ornate: bool) {
    let slots = crate::textures::mob::catalog(ornate).boxes("Dragon");
    let start = v.len();
    let v = &mut Mesh {
        points: v,
        slots,
        part: 0,
        group: 0,
    };
    let phase = dragon.wing_phase();
    let beat = phase.sin();
    let (chest, depth) = if ornate { (0.45, 1.48) } else { (0.23, 1.26) };
    block(v, [0., 0.03, chest], [1.08, 0.86, depth]);
    block(v, [0., 0.02, -1.48], [0.88, 0.69, 0.96]);
    if ornate {
        block(v, [0., 0.18, 1.29], [1.18, 0.77, 0.50]);
        block(v, [0., 0.27, 2.18], [0.71, 0.61, 0.65]);
        block(v, [0., 0.41, 3.03], [0.54, 0.50, 0.64]);
        for (z, y, width) in [
            (1.47, -0.79, 0.78),
            (0.59, -0.84, 0.84),
            (-0.29, -0.81, 0.78),
            (-1.17, -0.63, 0.64),
        ] {
            block(v, [0., y, z], [width, 0.12, 0.42]);
        }
    } else {
        // Set the chest back to expose the slender stepped neck without
        // moving the face off its encounter position.
        block(v, [0., 0.18, 0.89], [1.18, 0.77, 0.50]);
        block(v, [0., 0.27, 1.89], [0.62, 0.56, 0.62]);
        block(v, [0., 0.41, 2.96], [0.45, 0.46, 0.71]);
        block(v, [0., -0.84, 0.37], [0.81, 0.09, 1.04]);
    }
    for (z, y, height) in [
        (3., 0.83, 0.34),
        (2.1, 0.80, 0.46),
        (1.17, 0.88, 0.53),
        (0.22, 0.82, 0.58),
        (-0.69, 0.82, 0.46),
        (-1.55, 0.64, 0.38),
    ] {
        spine(v, vec3(0., y, z), height, ornate);
    }
    if ornate {
        // Broad throat scales overlap the steps from breast to neck. A pale
        // edge keeps the silhouette legible against the dark island sky.
        for (z, y, width) in [
            (1.95, -0.65, 0.68),
            (2.10, -0.46, 0.62),
            (2.52, -0.32, 0.55),
            (2.79, -0.16, 0.47),
        ] {
            block(v, [0., y, z], [width, 0.105, 0.25]);
        }
    } else {
        block(v, [0., -0.30, 1.95], [0.51, 0.11, 0.50]);
    }
    v.group = 1;
    head(v, ornate);
    v.group = 2;
    tail(v, phase, ornate);
    for side in [-1., 1.] {
        v.group = 3;
        if ornate {
            // Flank scales repeat the colors of the wings.
            let flank = [
                (0.69, 0.40, 2.39, 0.12),
                (1.07, 0.05, -0.46, 0.14),
                (1.07, 0.08, 0.10, 0.08),
                (0.69, 0.23, 2.14, 0.08),
                (1.07, -0.15, -0.13, 0.12),
            ];
            for (x, y, z, w) in flank {
                block(v, [side * x, y, z], [0.04, w * 0.68, w]);
            }
        }
        v.group = if side < 0. { 4 } else { 5 };
        wing(v, side, phase, ornate);
        v.group = if side < 0. { 6 } else { 7 };
        let foreleg = if ornate { 1.28 } else { 0.88 };
        for z in [foreleg, -1.43] {
            if !ornate {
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
                continue;
            }
            let hip = vec3(side * 0.84, -0.37, z);
            let knee = vec3(side * 1.26, -1.16, z + if z > 0. { -0.24 } else { 0.37 });
            let ankle = vec3(side * 1.13, -1.62 + 0.08 * beat, z - 0.46);
            taper(v, hip, knee, 0.36, 0.24);
            taper(v, knee, ankle, 0.20, 0.13);
            block(v, ankle.to_array(), [0.24, 0.15, 0.24]);
            for x in [-0.13, 0.13] {
                let knuckle = ankle + vec3(x, 0., 0.16);
                taper(v, knuckle, knuckle + vec3(0., -0.16, 0.29), 0.083, 0.023);
            }
        }
    }

    debug_assert_eq!(v.part, v.slots.len());
    let heading = Mat3::from_rotation_y(-dragon.heading());
    // Move U past the largest atlas width for the independent hurt layer.
    let hurt = if dragon.hurt_flash() { 4096. } else { 0. };
    let texels = coordinates(ornate, slots);
    debug_assert_eq!(v.points.len() - start, texels.len());
    for (vertex, &[u, v]) in v.points[start..].iter_mut().zip(texels) {
        // Share the encounter vertex stream by carrying UV and negative
        // directional shade in RGB. The tile still carries light and motion.
        vertex.color = [u + hurt, v, -vertex.color[0]];
        vertex.pos = (Vec3::from(dragon.position) + heading * Vec3::from(vertex.pos)).to_array();
    }
}

#[test]
fn dragon_hit_tints_both_looks_without_changing_the_flight_pose() {
    for ornate in [false, true] {
        let mut dragon = Dragon::new(73);
        let mut normal = Vec::new();
        append(&mut normal, &dragon, ornate);
        assert!(dragon.hit(3, true));
        let mut hit = Vec::new();
        append(&mut hit, &dragon, ornate);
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

fn head(v: &mut Mesh, ornate: bool) {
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
        if ornate {
            block(v, [s * 0.75, 0.67, 4.825], [0.04, 0.04, 0.045]);
        }
        luminous(&mut v.points[start..]);
        block(v, [s * 0.65, 0.64, 4.62], [0.04, 0.085, 0.19]);
        block(v, [s * 0.68, 0.83, 4.44], [0.20, 0.09, 0.32]);
        block(v, [s * 0.35, 0.49, 5.33], [0.095, 0.093, 0.11]);
        block(v, [s * 0.46, 0.105, 5.29], [0.078, 0.12, 0.10]);
        if ornate {
            let horn = vec3(s * 0.65, 1.33, 3.46);
            taper(v, vec3(s * 0.51, 0.79, 3.87), horn, 0.20, 0.14);
            block(v, [s * 0.58, 0.34, 4.69], [0.099, 0.047, 0.03]);
            taper(v, horn, vec3(s * 1.03, 1.72, 2.77), 0.15, 0.028);
            taper(
                v,
                vec3(s * 0.72, 0.40, 4.12),
                vec3(s * 1.12, 0.54, 3.13),
                0.18,
                0.03,
            );
        } else {
            block(v, [s * 0.59, 1.15, 3.69], [0.16, 0.22, 0.23]);
            block(v, [s * 0.59, 1.41, 3.42], [0.13, 0.12, 0.24]);
        }
    }
}

fn spine(v: &mut Mesh, root: Vec3, height: f32, ornate: bool) {
    if !ornate {
        let half = height * 0.33;
        block(
            v,
            (root + Vec3::Y * half).to_array(),
            [half, half, half * 1.2],
        );
        return;
    }
    let tip = root + vec3(0., height, -height * 0.75);
    taper(v, root, tip, height * 0.39, height * 0.13);
}

fn tail(v: &mut Mesh, phase: f32, ornate: bool) {
    let mut from = vec3(0., 0.03, -2.10);
    for i in 1..=7 {
        let u = i as f32;
        let wave = phase * 0.32 - u * 0.51;
        let arch = if ornate {
            0.
        } else {
            0.42 * (u * 0.64).sin() + 0.08 * u
        };
        let to = vec3(
            wave.sin() * u * 0.19,
            0.05 + arch + wave.cos() * u * 0.054,
            -2.10 - u * 0.76,
        );
        let radius = 0.65 - u * 0.074;
        // Overlap each joint slightly so a turn never opens a seam.
        let lip = (to - from) * 0.13;
        let width = if ornate { radius + 0.074 } else { radius };

        taper(v, from - lip, to + lip, width, radius);
        if ornate || i == 1 {
            spine(
                v,
                from.lerp(to, 0.45) + Vec3::Y * radius,
                radius * 0.64,
                ornate,
            );
        }
        from = to;
    }
    let tip = from - Vec3::Z * 0.75;
    if !ornate {
        taper(v, from, tip, 0.11, 0.11);
        return;
    }
    for side in [-1., 1.] {
        let fin = from + vec3(side * 0.52, 0., -0.22);
        membrane(v, from + Vec3::Z * 0.38, fin, tip);
    }
    taper(v, from, tip, 0.15, 0.03);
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

// Each pair of fingers tensions one scallop. A high fold catches light in
// its center and a dark chevron follows the free edge on the downstroke.
fn scallop(v: &mut Mesh, joint: Vec3, a: Vec3, b: Vec3) {
    let notch = joint.lerp(a.midpoint(b), 0.83) + Vec3::Y * 0.06;
    let ridge = joint.lerp(notch, 0.70) + Vec3::Y * 0.18;
    for corner in [a, b] {
        let hem = joint.lerp(corner, 0.83);
        let inner = joint.lerp(ridge, 0.53);
        let outer = joint.lerp(ridge, 0.78);
        membrane(v, joint, hem, inner);
        membrane(v, inner, hem, outer);
        membrane(v, outer, hem, ridge);
        membrane(v, hem, notch, ridge);
        membrane(v, corner, notch, hem);
    }
}

fn wing(v: &mut Mesh, side: f32, phase: f32, ornate: bool) {
    // The hand leads the tips. Pulling them in at each extreme keeps the
    // outer wing from stretching and preserves the fixed Studio framing.
    let beat = phase.sin();
    let tip_beat = (phase - 0.29).sin();
    let reach = tip_beat * tip_beat;
    let p = |x, y, z| vec3(side * x, y, z);
    let root = p(0.75, 0.38, -2.08);
    let shoulder = p(0.81, 0.61, if ornate { 1.36 } else { 0.96 });
    let elbow = p(2.32, 0.82 + beat * 0.54, 0.82);
    let wrist = p(3.82 - reach * 0.13, 1.32 + beat * 1.21, 2.03);
    if !ornate {
        // Two straight leading sections and one step in the trailing edge.
        // The outer panels still lag the wrist on each change of direction.
        let x = 7.78 - reach * 0.44;
        let y = 0.51 + tip_beat * 2.57;
        let tip = p(x, y, -0.14);
        let aft = p(x, y - 0.13, -2.46);
        let step = p(5.74, 0.56 + tip_beat * 1.91, -2.46);
        let outer = p(5.74, 0.52 + tip_beat * 1.91, -3.10);
        let inner = p(3.47, 0.47 + tip_beat * 1.13, -3.10);
        membrane(v, root, shoulder, wrist);
        membrane(v, root, wrist, inner);
        membrane(v, wrist, inner, outer);
        membrane(v, wrist, outer, step);
        membrane(v, wrist, step, aft);
        membrane(v, wrist, aft, tip);
        taper(v, shoulder, wrist, 0.24, 0.24);
        taper(v, wrist, tip, 0.18, 0.18);
        taper(v, wrist, inner, 0.085, 0.085);
        taper(v, wrist, step, 0.080, 0.080);
        return;
    }
    let knuckle = p(5.94 - reach * 0.26, 1.07 + beat * 1.86, 1.10);
    let tip = p(7.91 - reach * 0.46, 0.51 + tip_beat * 2.57, -1.14);
    let outer = p(6.55 - reach * 0.31, 0.67 + tip_beat * 2.15, -2.95);
    let mid = p(4.66, 0.70 + tip_beat * 1.51, -3.76);
    let inner = p(2.67, 0.56 + tip_beat * 0.87, -3.31);
    membrane(v, root, shoulder, elbow);
    membrane(v, inner, elbow, wrist);
    membrane(v, wrist, knuckle, tip);
    scallop(v, wrist, tip, outer);
    scallop(v, wrist, outer, mid);
    scallop(v, wrist, mid, inner);
    scallop(v, elbow, inner, root);
    for (from, to, wide, narrow) in [
        (shoulder, elbow, 0.3, 0.23),
        (elbow, wrist, 0.23, 0.17),
        (wrist, knuckle, 0.18, 0.14),
        (knuckle, tip, 0.14, 0.03),
        (wrist, tip, 0.10, 0.031),
        (wrist, outer, 0.11, 0.032),
        (wrist, mid, 0.12, 0.033),
        (wrist, inner, 0.12, 0.032),
        (elbow, inner, 0.12, 0.031),
    ] {
        taper(v, from, to, wide, narrow);
    }
    block(v, wrist.to_array(), [0.25, 0.22, 0.23]);
    let start = v.points.len();
    block(v, (wrist + Vec3::Y * 0.22).to_array(), [0.11, 0.045, 0.11]);
    luminous(&mut v.points[start..]);
    taper(v, wrist, wrist + p(0.28, 0.37, 0.48), 0.145, 0.036);
}
