//! A dark glider with swept, jointed wings. Local +Z follows Dragon::head,
//! so both the face and the body remain on the encounter's hit volumes.
use super::{Dragon, Vec3, Vertex, taper, triangle};
use crate::avatars::{cuboid, projectiles::luminous};
use glam::{Mat3, vec3};

type Color = [f32; 3];
const INK: Color = [0.075, 0.064, 0.135];

struct Scales {
    ornate: bool,
    hide: Color,
    plate: Color,
    edge: Color,
    horn: Color,
    iris: Color,
}

const SLATE: Scales = Scales {
    ornate: false,
    hide: [0.19, 0.20, 0.26],
    plate: [0.28, 0.29, 0.36],
    edge: [0.41, 0.42, 0.49],
    horn: [0.66, 0.65, 0.62],
    iris: [0.36, 0.77, 0.66],
};

const AMETHYST: Scales = Scales {
    ornate: true,
    hide: [0.185, 0.167, 0.31],
    plate: [0.33, 0.28, 0.475],
    edge: [0.52, 0.48, 0.69],
    horn: [0.99, 0.84, 0.62],
    iris: [0.31, 0.97, 0.88],
};

fn block(v: &mut Vec<Vertex>, at: [f32; 3], half: [f32; 3], color: Color) {
    cuboid(v, [0.; 3], 0., at, half, color);
}

pub(super) fn append(v: &mut Vec<Vertex>, dragon: &Dragon, ornate: bool) {
    let art = if ornate { &AMETHYST } else { &SLATE };
    let start = v.len();
    let phase = dragon.wing_phase();
    let beat = phase.sin();
    let (chest, depth) = if ornate { (0.45, 1.48) } else { (0.23, 1.26) };
    block(v, [0., 0.03, chest], [1.08, 0.86, depth], art.hide);
    block(v, [0., 0.02, -1.48], [0.88, 0.69, 0.96], art.hide);
    if ornate {
        block(v, [0., 0.18, 1.29], [1.18, 0.77, 0.50], art.plate);
        block(v, [0., 0.27, 2.18], [0.71, 0.61, 0.65], art.hide);
        block(v, [0., 0.41, 3.03], [0.54, 0.50, 0.64], art.plate);
        for (z, y, width) in [
            (1.47, -0.79, 0.78),
            (0.59, -0.84, 0.84),
            (-0.29, -0.81, 0.78),
            (-1.17, -0.63, 0.64),
        ] {
            block(v, [0., y, z], [width, 0.12, 0.42], art.plate);
        }
    } else {
        // Set the chest back to expose the slender stepped neck without
        // moving the face off its encounter position.
        block(v, [0., 0.18, 0.89], [1.18, 0.77, 0.50], art.plate);
        block(v, [0., 0.27, 1.89], [0.62, 0.56, 0.62], art.hide);
        block(v, [0., 0.41, 2.96], [0.45, 0.46, 0.71], art.plate);
        block(v, [0., -0.84, 0.37], [0.81, 0.09, 1.04], art.plate);
    }
    for (z, y, height) in [
        (3., 0.83, 0.34),
        (2.1, 0.80, 0.46),
        (1.17, 0.88, 0.53),
        (0.22, 0.82, 0.58),
        (-0.69, 0.82, 0.46),
        (-1.55, 0.64, 0.38),
    ] {
        spine(v, vec3(0., y, z), height, art);
    }
    if ornate {
        // Broad throat scales overlap the steps from breast to neck. A pale
        // edge keeps the silhouette legible against the dark island sky.
        for (z, y, width, shade) in [
            (1.95, -0.65, 0.68, art.plate),
            (2.10, -0.46, 0.62, art.edge),
            (2.52, -0.32, 0.55, art.plate),
            (2.79, -0.16, 0.47, art.edge),
        ] {
            block(v, [0., y, z], [width, 0.105, 0.25], shade);
        }
    } else {
        block(v, [0., -0.30, 1.95], [0.51, 0.11, 0.50], art.plate);
    }
    head(v, art);
    tail(v, phase, art);
    for side in [-1., 1.] {
        if ornate {
            // Flank scales repeat the colors of the wings.
            let flank = [
                (0.69, 0.40, 2.39, 0.12, art.plate),
                (1.07, 0.05, -0.46, 0.14, art.plate),
                (1.07, 0.08, 0.10, 0.08, art.plate),
                (0.69, 0.23, 2.14, 0.08, art.edge),
                (1.07, -0.15, -0.13, 0.12, art.edge),
            ];
            for (x, y, z, w, tone) in flank {
                block(v, [side * x, y, z], [0.04, w * 0.68, w], tone);
            }
        }
        wing(v, side, phase, art);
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
                taper(v, hip, knee, 0.34, 0.27, art.plate);
                taper(v, knee - (ankle - knee) * 0.19, ankle, 0.22, 0.16, art.hide);
                taper(v, ankle.lerp(knee, 0.16), toes, 0.18, 0.14, art.plate);
                block(v, toes.to_array(), [0.14, 0.07, 0.08], art.horn);
                continue;
            }
            let hip = vec3(side * 0.84, -0.37, z);
            let knee = vec3(side * 1.26, -1.16, z + if z > 0. { -0.24 } else { 0.37 });
            let ankle = vec3(side * 1.13, -1.62 + 0.08 * beat, z - 0.46);
            taper(v, hip, knee, 0.36, 0.24, art.plate);
            taper(v, knee, ankle, 0.20, 0.13, art.hide);
            block(v, ankle.to_array(), [0.24, 0.15, 0.24], art.plate);
            for x in [-0.13, 0.13] {
                let knuckle = ankle + vec3(x, 0., 0.16);
                taper(
                    v,
                    knuckle,
                    knuckle + vec3(0., -0.16, 0.29),
                    0.083,
                    0.023,
                    art.horn,
                );
            }
        }
    }

    let heading = Mat3::from_rotation_y(-dragon.heading());
    // This encounter has its own mesh, outside the creature shader.
    let hurt = dragon.hurt_flash();
    for vertex in &mut v[start..] {
        if hurt {
            vertex.color = Vec3::from(vertex.color)
                .lerp(Vec3::X, 77. / 255.)
                .to_array();
        }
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
        assert!(hit[0].color[0] > normal[0].color[0]);
        for (a, b) in normal.iter().zip(&hit) {
            assert_eq!(a.pos, b.pos);
            assert_eq!(a.tile, b.tile);
        }
    }
}

fn head(v: &mut Vec<Vertex>, art: &Scales) {
    block(v, [0., 0.44, 3.98], [0.81, 0.56, 0.71], art.hide);
    block(v, [0., 0.89, 4.02], [0.66, 0.19, 0.51], art.plate);
    block(v, [0., 0.37, 4.91], [0.56, 0.19, 0.49], art.plate);
    block(v, [0., 0.08, 4.87], [0.51, 0.12, 0.42], INK);
    block(v, [0., -0.04, 4.88], [0.53, 0.075, 0.45], art.hide);
    block(v, [0., 0.63, 4.56], [0.22, 0.11, 0.34], art.hide);
    for s in [-1., 1.] {
        // Wrap the eyes onto the temples for a readable side profile.
        block(v, [s * 0.64, 0.65, 4.53], [0.195, 0.17, 0.19], INK);
        // Lay the pupil between two strips of iris. At landscape-camera
        // distances, two thin faces drawn on top of one another compete
        // for depth and one pupil can disappear as the camera moves.
        let start = v.len();
        for (x, half) in [(0.555, 0.055), (0.770, 0.08)] {
            block(v, [s * x, 0.64, 4.62], [half, 0.085, 0.19], art.iris);
        }
        if art.ornate {
            block(
                v,
                [s * 0.75, 0.67, 4.825],
                [0.04, 0.04, 0.045],
                [0.94, 1., 0.86],
            );
        }
        luminous(&mut v[start..]);
        block(v, [s * 0.65, 0.64, 4.62], [0.04, 0.085, 0.19], INK);
        block(v, [s * 0.68, 0.83, 4.44], [0.20, 0.09, 0.32], art.plate);
        block(v, [s * 0.35, 0.49, 5.33], [0.095, 0.093, 0.11], INK);
        block(v, [s * 0.46, 0.105, 5.29], [0.078, 0.12, 0.10], art.horn);
        if art.ornate {
            let horn = vec3(s * 0.65, 1.33, 3.46);
            taper(v, vec3(s * 0.51, 0.79, 3.87), horn, 0.20, 0.14, art.edge);
            block(v, [s * 0.58, 0.34, 4.69], [0.099, 0.047, 0.03], art.edge);
            taper(v, horn, vec3(s * 1.03, 1.72, 2.77), 0.15, 0.028, art.horn);
            taper(
                v,
                vec3(s * 0.72, 0.40, 4.12),
                vec3(s * 1.12, 0.54, 3.13),
                0.18,
                0.03,
                art.plate,
            );
        } else {
            block(v, [s * 0.59, 1.15, 3.69], [0.16, 0.22, 0.23], art.edge);
            block(v, [s * 0.59, 1.41, 3.42], [0.13, 0.12, 0.24], art.horn);
        }
    }
}

fn spine(v: &mut Vec<Vertex>, root: Vec3, height: f32, art: &Scales) {
    if !art.ornate {
        let half = height * 0.33;
        block(
            v,
            (root + Vec3::Y * half).to_array(),
            [half, half, half * 1.2],
            art.edge,
        );
        return;
    }
    let tip = root + vec3(0., height, -height * 0.75);
    taper(v, root, tip, height * 0.39, height * 0.13, art.edge);
}

fn tail(v: &mut Vec<Vertex>, phase: f32, art: &Scales) {
    let mut from = vec3(0., 0.03, -2.10);
    for i in 1..=7 {
        let u = i as f32;
        let wave = phase * 0.32 - u * 0.51;
        let arch = if art.ornate {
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
        let width = if art.ornate { radius + 0.074 } else { radius };
        let color = if art.ornate && i % 2 == 0 {
            art.plate
        } else {
            art.hide
        };
        taper(v, from - lip, to + lip, width, radius, color);
        if art.ornate || i == 1 {
            spine(
                v,
                from.lerp(to, 0.45) + Vec3::Y * radius,
                radius * 0.64,
                art,
            );
        }
        from = to;
    }
    let tip = from - Vec3::Z * 0.75;
    if !art.ornate {
        taper(v, from, tip, 0.11, 0.11, art.plate);
        return;
    }
    for side in [-1., 1.] {
        let fin = from + vec3(side * 0.52, 0., -0.22);
        membrane(v, from + Vec3::Z * 0.38, fin, tip, [0.23, 0.64, 0.68]);
    }
    taper(v, from, tip, 0.15, 0.03, art.iris);
}

// Back-face culling is active for actors. Folded membranes need both sides,
// with a deeper shade on the underside when viewed from the island.
fn membrane(v: &mut Vec<Vertex>, a: Vec3, b: Vec3, c: Vec3, color: Color) {
    let (b, c) = if (b - a).cross(c - a).y > 0. {
        (b, c)
    } else {
        (c, b)
    };
    triangle(v, [a, b, c], color);
    triangle(v, [a, c, b], color.map(|n| n * 0.79));
}

// Each pair of fingers tensions one scallop. A high fold catches light in
// its center and a dark chevron follows the free edge on the downstroke.
fn scallop(v: &mut Vec<Vertex>, joint: Vec3, a: Vec3, b: Vec3, tone: f32) {
    let notch = joint.lerp(a.midpoint(b), 0.83) + Vec3::Y * 0.06;
    let ridge = joint.lerp(notch, 0.70) + Vec3::Y * 0.18;
    for (corner, light) in [(a, 1.), (b, 0.86)] {
        let hem = joint.lerp(corner, 0.83);
        let shade = |rgb: Color| rgb.map(|n| n * tone * light);
        let inner = joint.lerp(ridge, 0.53);
        let outer = joint.lerp(ridge, 0.78);
        membrane(v, joint, hem, inner, shade([0.45, 0.28, 0.66]));
        membrane(v, inner, hem, outer, shade([0.38, 0.58, 0.81]));
        membrane(v, outer, hem, ridge, shade([0.50, 0.37, 0.76]));
        membrane(v, hem, notch, ridge, shade([0.29, 0.19, 0.48]));
        membrane(v, corner, notch, hem, shade([0.58, 0.44, 0.78]));
    }
}

fn wing(v: &mut Vec<Vertex>, side: f32, phase: f32, art: &Scales) {
    // The hand leads the tips. Pulling them in at each extreme keeps the
    // outer wing from stretching and preserves the fixed Studio framing.
    let beat = phase.sin();
    let tip_beat = (phase - 0.29).sin();
    let reach = tip_beat * tip_beat;
    let p = |x, y, z| vec3(side * x, y, z);
    let root = p(0.75, 0.38, -2.08);
    let shoulder = p(0.81, 0.61, if art.ornate { 1.36 } else { 0.96 });
    let elbow = p(2.32, 0.82 + beat * 0.54, 0.82);
    let wrist = p(3.82 - reach * 0.13, 1.32 + beat * 1.21, 2.03);
    if !art.ornate {
        // Two straight leading sections and one step in the trailing edge.
        // The outer panels still lag the wrist on each change of direction.
        let x = 7.78 - reach * 0.44;
        let y = 0.51 + tip_beat * 2.57;
        let tip = p(x, y, -0.14);
        let aft = p(x, y - 0.13, -2.46);
        let step = p(5.74, 0.56 + tip_beat * 1.91, -2.46);
        let outer = p(5.74, 0.52 + tip_beat * 1.91, -3.10);
        let inner = p(3.47, 0.47 + tip_beat * 1.13, -3.10);
        let canvas = [0.34, 0.29, 0.43];
        membrane(v, root, shoulder, wrist, canvas);
        membrane(v, root, wrist, inner, canvas);
        membrane(v, wrist, inner, outer, [0.37, 0.31, 0.46]);
        membrane(v, wrist, outer, step, [0.37, 0.31, 0.46]);
        membrane(v, wrist, step, aft, canvas);
        membrane(v, wrist, aft, tip, canvas);
        taper(v, shoulder, wrist, 0.24, 0.24, art.plate);
        taper(v, wrist, tip, 0.18, 0.18, art.plate);
        taper(v, wrist, inner, 0.085, 0.085, art.hide);
        taper(v, wrist, step, 0.080, 0.080, art.hide);
        return;
    }
    let knuckle = p(5.94 - reach * 0.26, 1.07 + beat * 1.86, 1.10);
    let tip = p(7.91 - reach * 0.46, 0.51 + tip_beat * 2.57, -1.14);
    let outer = p(6.55 - reach * 0.31, 0.67 + tip_beat * 2.15, -2.95);
    let mid = p(4.66, 0.70 + tip_beat * 1.51, -3.76);
    let inner = p(2.67, 0.56 + tip_beat * 0.87, -3.31);
    membrane(v, root, shoulder, elbow, art.plate);
    membrane(v, inner, elbow, wrist, [0.35, 0.23, 0.52]);
    membrane(v, wrist, knuckle, tip, art.plate);
    scallop(v, wrist, tip, outer, 1.10);
    scallop(v, wrist, outer, mid, 1.);
    scallop(v, wrist, mid, inner, 0.96);
    scallop(v, elbow, inner, root, 0.86);
    for (from, to, wide, narrow, color) in [
        (shoulder, elbow, 0.3, 0.23, art.hide),
        (elbow, wrist, 0.23, 0.17, art.plate),
        (wrist, knuckle, 0.18, 0.14, art.hide),
        (knuckle, tip, 0.14, 0.03, art.plate),
        (wrist, tip, 0.10, 0.031, art.plate),
        (wrist, outer, 0.11, 0.032, art.hide),
        (wrist, mid, 0.12, 0.033, art.hide),
        (wrist, inner, 0.12, 0.032, art.hide),
        (elbow, inner, 0.12, 0.031, art.plate),
    ] {
        taper(v, from, to, wide, narrow, color);
    }
    block(v, wrist.to_array(), [0.25, 0.22, 0.23], art.plate);
    let start = v.len();
    block(
        v,
        (wrist + Vec3::Y * 0.22).to_array(),
        [0.11, 0.045, 0.11],
        art.iris,
    );
    luminous(&mut v[start..]);
    taper(
        v,
        wrist,
        wrist + p(0.28, 0.37, 0.48),
        0.145,
        0.036,
        art.horn,
    );
}
