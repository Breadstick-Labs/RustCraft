//! River and reef actors. The tail pivots start at the end of the
//! trunk so a turn can never move an eye or a carried rider.
use super::*;

pub(super) fn swim(m: &mut Model) {
    let river = m.kind == Axolotl;
    let coat = if river {
        [0xf69da2, 0x947555, 0xeeb840, 0x8edfd6, 0x7a82c6][m.skin]
    } else {
        0x608da8
    };
    let fin = if river {
        [0xbf415c, 0x70463f, 0xed6a30, 0xf4a399, 0xeb8c53][m.skin]
    } else {
        shade(coat, -25)
    };
    let j = head([0, 15, -8]);
    let t = tail([0, 15, 10]);
    let width = if m.small { 23 } else { 20 };
    if river {
        m.part(BODY, [0, 12, 0], [14, 12, 22], coat);
        m.part(j, [0, 13, -12], [width, 15, 12], coat);
        m.pair(j, [7, 16, -18], [3, 4, 1], COAL);
        m.part(j, [0, 11, -18], [8, 1, 1], shade(coat, -36));
        for side in [-1, 1] {
            for (y, w) in [(10, 7), (16, 10), (22, 6)] {
                m.part(j, [side * 12, y, -11], [w, 3, 3], fin);
                m.part(j, [side * 15, y + 2, -11], [3, 4, 3], shade(fin, 38));
            }
            for z in [-6, 6] {
                let foot = leg([6 * side, 9, z]);
                m.part(foot, [9 * side, 7, z], [8, 5, 5], coat);
                m.part(foot, [12 * side, 3, z - 1], [4, 6, 5], shade(coat, -18));
            }
        }
        m.part(BODY, [0, 20, 2], [2, 5, 18], fin);
        m.part(t, [0, 13, 20], [6, 9, 22], coat);
        m.part(t, [0, 15, 23], [2, 15, 25], fin);
        if m.ornate {
            m.pair(j, [7, 17, -19], [1, 1, 1], SHELL);
            m.pair(j, [6, 13, -18], [4, 2, 1], shade(fin, 21));
        }
    } else {
        m.part(BODY, [0, 16, 1], [17, 17, 27], coat);
        m.part(BODY, [0, 10, 0], [16, 6, 25], 0xbdd7de);
        m.part(BODY, [0, 26, 3], [3, 8, 10], fin);
        m.part(BODY, [0, 30, 6], [3, 5, 5], fin);
        m.part(j, [0, 16, -13], [17, 16, 13], coat);
        m.part(j, [0, 12, -22], [10, 6, 12], coat);
        m.part(j, [0, 10, -22], [11, 2, 13], 0xbdd7de);
        m.eyes(j, [7, 16, -20], SHELL);
        for s in [-1, 1] {
            let w = wing([s * 8, 13, 0]);
            m.part(w, [s * 11, 11, 1], [8, 5, 7], fin);
            m.part(w, [s * 16, 9, 4], [4, 4, 6], fin);
        }
        m.part(t, [0, 16, 18], [11, 11, 13], coat);
        m.part(t, [0, 16, 27], [8, 7, 8], coat);
        m.pair(t, [6, 16, 31], [13, 4, 8], fin);
        m.pair(t, [10, 16, 35], [7, 3, 5], fin);
        if m.ornate {
            m.pair(BODY, [8, 14, 2], [2, 2, 20], 0x99cfd4);
        }
    }
}

pub(super) fn sentry(m: &mut Model) {
    let old = m.kind == ElderGuardian;
    let body = if old { 0xb9afa6 } else { 0x497c78 };
    let point = if old { 0x595675 } else { 0xee7642 };
    let j = head([0, 16, 0]);
    m.part(BODY, [0, 16, 0], [20, 23, 20], body);
    for s in [-1, 1] {
        m.pair(BODY, [8, 16, s * 9], [6, 24, 6], shade(body, -21));
        m.pair(BODY, [12, 16, s * 6], [6, 5, 5], point);
        for y in [6, 26] {
            m.pair(BODY, [6, y, s * 5], [4, 10, 4], point);
            if m.ornate {
                m.pair(
                    BODY,
                    [6, if y < 10 { 2 } else { 30 }, s * 5],
                    [3, 3, 3],
                    shade(point, 38),
                );
            }
        }
    }
    m.part(BODY, [0, 16, -11], [15, 14, 4], shade(body, -45));
    m.part(BODY, [0, 16, -13], [12, 9, 2], SHELL);
    m.part(j, [0, 16, -15], [6, 7, 2], if old { 0x9f83cd } else { RED });
    m.part(j, [0, 16, -16], [3, 6, 1], COAL);
    m.part(j, [-1, 18, -17], [2, 2, 1], SHELL);
    let t = tail([0, 16, 10]);
    for (z, w) in [(13, 11), (19, 8), (25, 5)] {
        m.part(t, [0, 16, z], [w, w, 7], shade(body, i32::from(z) - 14));
    }
    m.part(t, [0, 16, 30], [2, 16, 6], point);
    m.pair(BODY, [10, 11, 1], [3, 5, 8], shade(body, 32));
}

pub(super) fn spiral(m: &mut Model) {
    let undead = m.kind == ZombieNautilus;
    let coral = undead && m.skin == 1;
    let shell = if coral {
        0xe79078
    } else if undead {
        0x8fa087
    } else {
        0xe8ba84
    };
    let mantle = if undead { 0x49756c } else { 0xa35960 };
    let mark = if coral {
        0x9e4852
    } else if undead {
        0x515d58
    } else {
        0x8c5139
    };
    m.part(BODY, [0, 19, 3], [17, 21, 23], shell);
    m.part(BODY, [0, 19, 3], [20, 17, 18], shell);
    for (y, z, h, d) in [
        (26, 4, 3, 13),
        (19, 10, 14, 3),
        (13, 4, 3, 14),
        (18, -2, 10, 3),
        (22, 1, 3, 7),
        (19, 4, 6, 3),
    ] {
        m.pair(BODY, [10, y, z], [2, h, d], mark);
    }
    if m.ornate {
        m.pair(BODY, [11, 19, 4], [1, 3, 2], HONEY);
    }
    if coral {
        for z in [-4, 1, 6, 11] {
            m.part(BODY, [0, 29, z], [4, 6, 3], RED);
            m.pair(BODY, [3, 31, z], [4, 3, 2], ROSE);
        }
    }
    let j = head([0, 10, -6]);
    m.part(j, [0, 10, -9], [18, 12, 10], mantle);
    m.pair(j, [8, 11, -12], [6, 6, 7], shade(mantle, 31));
    m.eyes(j, [8, 11, -16], if undead { HONEY } else { SHELL });
    for (i, x) in [-8, -4, 0, 4, 8].into_iter().enumerate() {
        let fin = Joint(105, [x, 7, -12]);
        let z = if i % 2 == 0 { -18 } else { -16 };
        m.part(
            fin,
            [x, 6, z],
            [3, 4, 12],
            shade(mantle, i as i32 * 10 - 13),
        );
        m.part(fin, [x, 4, z - 5], [3, 5, 3], shade(mantle, 36));
    }
    if m.bonded {
        m.part(BODY, [0, 19, 1], [19, 23, 4], EARTH);
        m.part(BODY, [0, 30, 1], [13, 4, 13], 0xaa4738);
        m.part(BODY, [0, 17, -9], [5, 4, 3], HONEY);
    }
}
