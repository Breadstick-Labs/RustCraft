//! Bees share a small set of painted-by-part bodies. Each wing has a
//! hinge at its own shoulder. Air between the veins is real open space.
use super::*;

pub(in crate::avatars) fn bee(
    vertices: &mut Vec<Vertex>,
    at: Point,
    young: bool,
    state: u8,
    ornate: bool,
) {
    let start = vertices.len();
    let mut m = Model {
        vertices,
        at,
        unit: if young { 1. / 64. } else { 1. / 32. },
    };
    let nectar = state & 1 != 0;
    let angry = state & 2 != 0;
    let stung = state & 4 != 0;
    let gold = if young {
        [255, 214, 108]
    } else {
        [224, 151, 36]
    };
    let cream = if young {
        [255, 242, 174]
    } else {
        [255, 202, 72]
    };
    let cocoa = if young { [133, 81, 49] } else { [89, 52, 35] };
    let soot = [44, 30, 36];
    let iris = if angry { [213, 36, 43] } else { [24, 47, 63] };
    let shine = if angry {
        [255, 166, 76]
    } else {
        [163, 235, 249]
    };
    // The domed brow and muzzle form one continuous face, with a distinct
    // saddle and two narrowing rings behind it.
    m.block([0, 9, -6], [16, 12, 8], gold);
    m.block([0, 8, -9], [10, 10, 4], cream);
    m.block([0, 15, -6], [10, 2, 6], cream);
    m.block([0, 9, 0], [16, 12, 4], cocoa);
    m.block([0, 9, 3], [17, 13, 3], gold);
    m.block([0, 9, 6], [16, 12, 3], cocoa);
    m.block([0, 9, 9], [14, 10, 3], gold);
    m.block([0, 9, 11], [10, 8, 2], cocoa);
    if !stung {
        m.block([0, 8, 13], [2, 2, 4], soot);
    }
    for side in [-1, 1] {
        let eye = if young { 5 } else { 6 };
        m.block([eye * side, 8, -10], [4, 7, 4], iris);
        m.block([(eye - 1) * side, 10, -12], [2, 2, 1], shine);
        if ornate {
            m.block([7 * side, 4, -9], [2, 1, 3], [255, 173, 65]);
            m.block([3 * side, 5, -11], [1, 2, 1], cocoa);
            m.block([8 * side, 10, 6], [1, 4, 2], soot);
        }
        // Both antennae slope outward in two steps, with a downturned
        // darker ridge in the alarm pose.
        m.block([3 * side, 14, -11], [2, 4, 3], cocoa);
        m.block([5 * side, 15, -13], [2, 2, 3], soot);
        if angry {
            m.block([4 * side, 12, -11], [4, 2, 3], soot);
        }
        for z in [-5, 0, 5] {
            m.block([4 * side, 2, z], [2, 4, 2], soot);
        }
        if nectar {
            m.block([6 * side, 3, 6], [4, 4, 4], [248, 161, 43]);
            m.block([6 * side, 5, 7], [3, 2, 3], [255, 234, 139]);
            // Pollen trails back from the saddle to the rear pair of legs.
            m.block([4 * side, 15, 7], [4, 2, 4], [255, 232, 146]);
            m.block([5 * side, 14, 10], [4, 2, 2], [255, 240, 181]);
            m.block([6 * side, 10, 11], [2, 2, 2], [255, 227, 136]);
            if ornate {
                m.block([7 * side, 12, 9], [2, 2, 2], [255, 244, 175]);
            }
        }
    }
    let body = if young { 50 } else { 48 };
    for v in &mut m.vertices[start..] {
        v.tile = body;
    }
    let hinge = m.vertices.len();
    for side in [-1, 1] {
        let vein = [179, 211, 224];
        let rim = [225, 249, 252];
        // A narrow hinge fans out into two open cells. The leading edge
        // stays straight, the trailing edge broadens behind the cross vein.
        m.block([5 * side, 15, 0], [2, 1, 2], vein);
        m.block([7 * side, 15, 0], [2, 1, 4], vein);
        m.block([12 * side, 15, -2], [8, 1, 2], rim);
        m.block([9 * side, 15, 2], [2, 1, 2], vein);
        m.block([11 * side, 15, 1], [2, 1, 4], [198, 226, 241]);
        m.block([13 * side, 15, 4], [6, 1, 2], vein);
        m.block([17 * side, 15, 1], [2, 1, 6], rim);
        if ornate {
            m.block([14 * side, 15, 1], [4, 1, 1], [203, 228, 239]);
        }
    }
    for v in &mut m.vertices[hinge..] {
        v.tile = body + 1;
    }
}

#[test]
fn apiary_body_size_distinct_states_and_joint_namespace_are_stable() {
    use crate::avatars::CreatureModel;
    use rustcraft_survival::life::Body;
    use std::collections::BTreeSet;

    for young in [false, true] {
        let mut life = crate::avatars::Cast::default();
        life.entity(
            [0.; 3],
            if young {
                Body::Young(Creature::Bee)
            } else {
                Body::Creature(Creature::Bee)
            },
            10,
        );
        let e = &mut life.entities[0];
        let joint = if young { 50 } else { 48 };
        let unit = if young { 1. / 64. } else { 1. / 32. };
        let mut looks = BTreeSet::new();
        for ornate in [false, true] {
            for state in 0..8 {
                let mut bee = rustcraft_survival::life::form::Bee {
                    nectar: state & 1 != 0,
                    angry: state & 2 != 0,
                    spent: state & 4 != 0,
                    foraging: false,
                };
                e.form = rustcraft_survival::life::Form::Bee(bee);
                let model = CreatureModel::of(e).unwrap();
                bee.foraging = true;
                e.form = rustcraft_survival::life::Form::Bee(bee);
                assert!(CreatureModel::of(e) == Some(model));
                let mut mesh = Vec::new();
                model.append_with_style(&mut mesh, [0.; 3], ornate);
                assert!(mesh.iter().all(|v| v.tile == joint || v.tile == joint + 1));
                let body = || mesh.iter().filter(|v| v.tile == joint);
                assert_eq!(body().map(|v| v.pos[1]).fold(f32::MAX, f32::min), 0.);
                assert_eq!(
                    body().map(|v| v.pos[1]).fold(f32::MIN, f32::max),
                    16. * unit
                );
                assert_eq!(body().any(|v| v.pos[2] > 12. * unit), state & 4 == 0);
                for s in [-1., 1.] {
                    assert!(
                        mesh.iter()
                            .any(|v| v.tile == joint + 1 && v.pos[0] == s * 18. * unit)
                    );
                }
                let key = mesh
                    .iter()
                    .map(|v| (v.pos.map(f32::to_bits), v.color.map(f32::to_bits), v.tile))
                    .collect::<Vec<_>>();
                assert!(looks.insert(key), "duplicate state {state}/{ornate}");
            }
            for egg in rustcraft_survival::eggs::EGGS {
                if egg.kind == Creature::Bee {
                    continue;
                }
                let other = if young {
                    CreatureModel::Young(egg.kind, 0)
                } else {
                    CreatureModel::Adult(egg.kind, 0)
                };
                let mut mesh = Vec::new();
                other.append_with_style(&mut mesh, [0.; 3], ornate);
                assert!(
                    mesh.iter().all(|v| !(48..=51).contains(&(v.tile & 255))),
                    "{}",
                    egg.name
                );
            }
        }
    }
}
