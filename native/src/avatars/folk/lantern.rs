//! A winter companion and the tall inhabitants of the far islands.
use super::{Design::*, Face::*, *};

pub(super) fn porter(m: &mut Model<'_>, sheared: bool) {
    let body = m.mark();
    let snow = 0xe3ebeb;
    m.part([0, 2, 0], [18, 4, 18], 0xb9cfdc);
    m.part([0, 10, 0], [22, 14, 22], snow)
        .art(Front, Frost)
        .art(Back, Frost)
        .art(PosX, Frost)
        .art(NegX, Frost);
    m.part([0, 18, 0], [18, 4, 18], 0xe7f0ef);
    m.part([0, 27, 0], [17, 16, 17], snow)
        .art(Front, Frost)
        .art(Back, Frost)
        .art(PosX, Frost)
        .art(NegX, Frost);
    m.part([0, 36, 0], [14, 5, 14], 0xc1d6dc);
    m.part([0, 35, 0], [19, 5, 19], 0xc64130)
        .art(Front, Stripe)
        .art(Back, Stripe)
        .art(PosX, Stripe)
        .art(NegX, Stripe);
    let start = m.mark();
    m.part([5, 28, -10], [5, 13, 2], 0xc94439)
        .art(Front, ScarfEnd);
    m.pose(start, [5, 34, -10], [3, 0, 8]);
    for (y, z) in [(29, -9), (23, -9), (14, -11), (7, -11)] {
        m.part([0, y, z], [3, 3, 2], 0x35303b).art(Front, Coal);
    }
    m.joint(body, SNOW_BODY);
    for side in [-1, 1] {
        let start = m.mark();
        m.part([side * 14, 30, 0], [16, 3, 3], 0x71503c)
            .art(Front, Twig);
        m.part([side * 18, 33, 0], [2, 6, 2], 0x936744);
        m.part([side * 22, 30, 0], [6, 5, 6], 0xab382e)
            .art(Front, Stripe);
        m.part([side * 26, 30, 0], [6, 6, 7], 0xd15335);
        m.part([side * 25, 33, -2], [3, 4, 3], 0xb3332c);
        m.pose(
            start,
            [side * 7, 30, 0],
            [0, side * 9, if side > 0 { 22 } else { 8 }],
        );
        m.joint(start, SNOW_MITTEN);
    }
    let start = m.mark();
    if sheared {
        m.part([0, 45, 0], [15, 15, 15], 0xe8f4f6).art(Top, Drift);
        for side in [-1, 1] {
            m.part([side * 4, 47, -8], [3, 3, 2], 0x38303c)
                .art(Front, Coal);
            m.part([side * 5, 43, -8], [2, 2, 2], 0x38303c);
            m.part([side * 2, 42, -8], [2, 2, 2], 0x38303c);
            m.part([side * 6, 45, -8], [2, 1, 2], 0xe78f77);
        }
        m.pose(start, [0, 38, 0], [0, 4, 5]);
        m.joint(start, SNOW_HEAD);
        return;
    }
    let rind = 0xde7632;
    m.part([0, 46, 0], [18, 17, 17], rind)
        .art(Front, Carving)
        .art(Back, Rind)
        .art(PosX, Rind)
        .art(NegX, Rind)
        .art(Top, Cap);
    m.part([0, 54, -1], [19, 3, 16], snow).art(Front, Drift);
    m.part([5, 52, -8], [5, 4, 2], 0xe8f6ff);
    m.part([-5, 52, 6], [6, 6, 5], 0xe9f0eb);
    m.part([-1, 55, 0], [4, 5, 4], 0x597344);
    m.joint(start, SNOW_HEAD);
    let eyes = m.mark();
    for side in [-1, 1] {
        m.part([side * 4, 47, -9], [2, 2, 2], 0xffdf75);
    }
    m.joint(eyes, SNOW_EYES);
    m.pose(start, [0, 38, 0], [0, 4, 5]);
}

pub(super) fn watcher(m: &mut Model<'_>) {
    let dusk = 0x282339;
    let shadow = 0x171623;
    let rim = 0x725498;
    for (leg, side) in [(0, -1), (1, 1)] {
        let start = m.mark();
        let x = 4 * side;
        m.part([x, 21, 0], [5, 39, 6], shadow).art(Front, Strata);
        m.part([x, 3, -1], [6, 6, 8], dusk).art(Front, Strata);
        m.part([x, 9, 0], [6, 7, 7], 0x40325c).art(Front, Inlay);
        m.joint(start, HIGH_HIP + leg);
    }
    m.part([0, 51, 0], [13, 26, 8], dusk)
        .art(Front, Dusk)
        .art(Back, Strata);
    m.part([0, 62, 0], [17, 8, 10], 0x33294b)
        .art(Front, Mantle)
        .art(Back, Mantle);
    m.part([0, 66, 0], [7, 7, 6], shadow);
    for (arm, side) in [(0, -1), (1, 1)] {
        let start = m.mark();
        let x = side * 11;
        m.part([x, 45, 0], [5, 42, 6], shadow)
            .art(Front, Strata)
            .art(if side > 0 { PosX } else { NegX }, Strata);
        m.part([x, 26, 0], [6, 10, 7], dusk).art(Front, Strata);
        m.part([x - side * 3, 25, -2], [2, 5, 3], rim);
        m.part([x, 62, 0], [8, 9, 9], 0x4f3c70)
            .art(Front, Inlay)
            .art(Back, Inlay);
        m.part([x, 32, 0], [7, 4, 8], 0x75499a).art(Front, Inlay);
        m.pose(start, [x, 64, 0], [4, 0, side * 2]);
        m.joint(start, HIGH_SHOULDER + 1 - arm);
    }
    let head = m.mark();
    m.part([0, 75, -1], [16, 16, 15], 0x241f36)
        .art(Front, Veil)
        .art(Back, Dusk)
        .art(PosX, Strata)
        .art(NegX, Strata);
    m.part([0, 69, -8], [10, 4, 3], shadow).art(Front, Mantle);
    for side in [-1, 1] {
        m.part([side * 4, 75, -9], [4, 2, 2], 0xdaa2ff).glow();
        let crest = m.mark();
        m.part([side * 8, 80, 1], [4, 11, 5], 0x503f72)
            .art(Front, Inlay);
        m.part([side * 8, 85, 1], [3, 3, 4], 0xca73ee).glow();
        m.pose(crest, [side * 8, 77, 1], [8, 0, -side * 26]);
    }
    m.part([0, 77, -9], [3, 8, 2], 0x624275);
    m.part([0, 78, -10], [2, 3, 1], 0xe296ff).glow();
    m.part([0, 58, -5], [4, 5, 3], rim).art(Front, Inlay);
    m.pose(head, [0, 67, 0], [-4, 3, 0]);
}
