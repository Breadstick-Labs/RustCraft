//! A square mantle with an opal crown, paired eyes and eight radial arms.
//! Only geometry lives in the model cache. Illumination and stroke phase
//! follow the entity instance, allowing bright and injured siblings to mix.
use super::*;

pub(in crate::avatars) fn glow_squid(
    vertices: &mut Vec<Vertex>,
    at: Point,
    young: bool,
    ornate: bool,
) {
    let start = vertices.len();
    let mut m = Model {
        vertices,
        at,
        unit: if young { 0.5 / 26. } else { 0.8 / 26. },
    };
    let deep = if young { [20, 85, 101] } else { [12, 54, 70] };
    let teal = if young { [32, 143, 144] } else { [19, 97, 108] };
    let tide = if young {
        [54, 189, 179]
    } else {
        [25, 134, 142]
    };
    let mint = if young {
        [126, 244, 205]
    } else {
        [85, 214, 182]
    };
    let pearl = [194, 255, 221];
    let ink = [6, 37, 54];
    let pupil = [8, 42, 58];

    if ornate {
        // Three shallow tiers and a raised diamond that catches the
        // undersea glow on the cap and the outer cheek.
        m.block([0, 12, 0], [22, 20, 22], teal);
        m.block([0, 22, 0], [20, 4, 20], tide);
        m.block([0, 24, 0], [14, 2, 14], teal);
        m.block([0, 25, 0], [4, 2, 10], tide);
        m.block([0, 25, 0], [10, 1, 4], tide);
        m.block([0, 2, 0], [20, 4, 20], deep);
        m.block([0, 10, -11], [3, 7, 1], tide);
        m.block([0, 10, -11], [7, 3, 2], mint);
        m.block([0, 10, -12], [2, 2, 2], pearl);
    } else {
        m.block([0, 13, 0], [22, 24, 22], teal);
        m.block([0, 25, 0], [16, 2, 16], tide);
        m.block([0, 2, 0], [20, 4, 20], deep);
    }
    for side in [-1, 1] {
        let eye = if young { 7 } else { 6 };
        let x = 7 * side;
        m.block([x, 13, -11], [eye, eye, 2], ink);
        m.block([x, 13, -12], [eye - 1, eye - 1, 1], mint);
        m.block([x - side, 13, -13], [2, eye - 2, 2], pupil);
        m.block([x - side, 14, -14], [1, 1, 1], pearl);
        m.block([x, 6, -11], [3, 2, 1], tide);
        m.block([11 * side, 17, 4], [1, 4, 4], deep);
        m.block([11 * side, 17, 3], [2, 3, 2], mint);
        m.block([11 * side, 9, -4], [1, 2, 2], mint);
        m.block([x, 9, 11], [3, 4, 1], tide);
        m.block([x, 17, 11], [2, 2, 1], mint);
        if ornate {
            m.block([8 * side, 19, -11], [5, 1, 2], tide);
            m.block([11 * side, 6, 2], [1, 4, 2], deep);
            m.block([11 * side, 20, -6], [1, 2, 3], mint);
            m.block([4 * side, 6, 11], [2, 2, 1], pearl);
        }
    }
    m.block([0, 0, 0], [8, 2, 8], ink);
    m.block([0, -1, 0], [4, 1, 4], [157, 96, 82]);

    // Keep all leg segments on the same joint so the bands and tips stay
    // attached when the shader sweeps a tentacle around its own hinge.
    let arms = m.vertices.len();
    for side in [-1, 1] {
        for (i, (x, z)) in [(3, -8), (8, -3), (8, 3), (3, 8)].into_iter().enumerate() {
            let root = [x * side, 1, z];
            let length = if young { 11 } else { 21 } + (i % 2) as i16;
            let spread = if ornate { 2 } else { 1 };
            let elbow = [(x + x / 3) * side, -length / 2, z + z / 3];
            let tip = [(x + spread) * side, -length, z + z.signum() * spread];
            let width = if young { 4.5 } else { 3.6 };
            m.bend(
                [root, elbow, tip],
                [width, width - 0.35, width - 0.75],
                [if i % 2 == 0 { deep } else { teal }, tide],
                None,
            );
            let cap = if young { 4 } else { 3 };
            m.block(tip, [cap, 4, cap], mint);
            if ornate {
                m.block([tip[0], tip[1] - 2, tip[2]], [cap - 1, 2, cap - 1], pearl);
            }
        }
    }
    let joint = if young { 46 } else { 44 };
    for v in &mut m.vertices[start..arms] {
        v.tile = joint;
    }
    for (arm, strip) in m.vertices[arms..]
        .chunks_exact_mut(if ornate { 144 } else { 108 })
        .enumerate()
    {
        for v in strip {
            v.tile = (joint + 1) | ((arm as u32) << 8);
        }
    }
}

#[test]
fn young_have_their_own_proportions_and_only_glow_squid_uses_joints_44_to_47() {
    use crate::avatars::CreatureModel;
    for ornate in [false, true] {
        for young in [false, true] {
            for egg in rustcraft_survival::eggs::EGGS {
                let kind = egg.kind;
                let key = if young {
                    CreatureModel::Young(kind, 0)
                } else {
                    CreatureModel::Adult(kind, 0)
                };
                let mut mesh = vec![];
                key.append_with_style(&mut mesh, [0.; 3], ornate);
                if kind != Creature::GlowSquid {
                    assert!(
                        mesh.iter().all(|v| !(44..=47).contains(&(v.tile & 255))),
                        "{}",
                        egg.name
                    );
                    continue;
                }
                let joint = if young { 46 } else { 44 };
                let upper = mesh.iter().map(|v| v.pos[1]).fold(0., f32::max);
                let lower = mesh.iter().map(|v| v.pos[1]).fold(0., f32::min);
                assert_eq!(upper, if young { 0.5 } else { 0.8 });
                assert!(if young {
                    lower > -0.31 && lower < -0.23
                } else {
                    lower < -0.70 && lower > -0.80
                });
                assert!(
                    mesh.iter()
                        .all(|v| v.tile == joint || v.tile & 255 == joint + 1)
                );
                assert!(mesh.iter().any(|v| v.tile == joint));
                for arm in 0..8 {
                    let code = (joint + 1) | (arm << 8);
                    assert_eq!(
                        mesh.iter().filter(|v| v.tile == code).count(),
                        36 * if ornate { 4 } else { 3 }
                    );
                }
            }
        }
    }
}
