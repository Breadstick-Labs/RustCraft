//! Pond jelly and deep-water squid.
use super::{Coat, Face, Model};

pub(super) fn slime(m: &mut Model) {
    // Use the lime hue and edge highlights of the drop for the crest.
    let jelly = [103, 191, 62];
    let light = [172, 230, 85];
    let glint = [231, 251, 187];
    m.block([0, 1, 0], [26, 2, 24], [31, 101, 57]);
    m.block([0, 4, 0], [29, 6, 27], [60, 146, 61]);
    m.wrap(Coat::Pool);
    m.block([0, 14, 0], [28, 16, 24], jelly);
    m.sides(Coat::JellySide);
    m.block([0, 14, 0], [24, 15, 26], jelly);
    m.paint(Face::Front, Coat::JellyFace);
    m.paint(Face::Back, Coat::JellyBack);
    m.block([0, 23, 0], [23, 5, 22], [136, 213, 66]);
    m.wrap(Coat::JellyRim);
    m.block([2, 26, 1], [16, 4, 16], light);
    m.paint(Face::Top, Coat::JellyCrown);
    m.block([9, 3, -12], [10, 5, 7], [73, 169, 81]);
    m.paint(Face::Front, Coat::Pool);
    m.block([-10, 3, -7], [11, 5, 11], [63, 154, 62]);
    m.sides(Coat::Pool);
    m.block([13, 3, 6], [5, 5, 9], [73, 169, 81]);
    m.sides(Coat::Pool);
    for s in [-1, 1] {
        m.block([6 * s, 15, -13], [6, 7, 2], [45, 132, 75]);
        m.paint(Face::Front, Coat::JellyOrb);
    }
    m.block([5, 28, 2], [8, 4, 8], [158, 224, 71]);
    m.paint(Face::Top, Coat::JellyCrown);
    m.block([7, 29, -2], [3, 1, 1], glint);
    m.block([-6, 26, 4], [4, 3, 4], [150, 212, 72]);
}

pub(super) fn squid(m: &mut Model) {
    let ink = [28, 29, 57];
    let blue = [47, 66, 110];
    let wing = [39, 119, 147];
    let reef = [95, 208, 191];

    // A tapered mantle with paired fins.
    m.block([0, 19, 0], [14, 14, 14], blue);
    m.paint(Face::Front, Coat::Mantle);
    m.paint(Face::Back, Coat::Mantle);
    m.sides(Coat::Gill);
    m.block([0, 26, 0], [10, 6, 11], wing);
    m.paint(Face::Top, Coat::Crown);
    m.block([0, 29, 0], [6, 2, 7], [79, 165, 171]);
    m.block([0, 12, 0], [12, 4, 12], [45, 45, 85]);
    m.block([0, 10, -5], [4, 5, 5], ink);
    for s in [-1, 1] {
        m.block([7 * s, 24, 3], [4, 6, 10], wing);
        m.taper([7 * s, 24, 0], [10 * s, 22, 9], [5., 3.], wing);
        m.wrap(Coat::Gill);
        m.eye([6 * s, 17, -7], [7, 7, 4], Coat::TideEye);

        // Eight independent arms. The forward pair curls around the beak,
        // the longer tips trail behind and the outside pair opens wide.
        let arms = [
            ([3, 12, -4], [5, 5, -8], [2, 2, -11]),
            ([5, 12, -1], [10, 8, -2], [12, 2, -4]),
            ([5, 12, 3], [8, 6, 5], [7, 1, 9]),
            ([2, 12, 5], [2, 5, 7], [3, 2, 12]),
        ];
        for (i, (base, elbow, tip)) in arms.into_iter().enumerate() {
            let arm = m.vertices.len();
            let mirror = |[x, y, z]: super::Grid| [x * s, y, z];
            let elbow = mirror(elbow);
            let tip = mirror(tip);
            m.bend(
                [mirror(base), elbow, tip],
                [3.6, 2.8, 1.3],
                [if i % 2 == 0 { blue } else { ink }, wing],
                None,
            );
            m.wrap(Coat::Sucker);
            if i != 2 {
                m.block(tip, [2, 2, 2], reef);
            }
            // The rear socket straddles the center line. Give both
            // segments and the painted tip the same side explicitly.
            m.joint(arm, 233 + 4 * u32::from(s > 0) + i as u32);
        }
    }
}
