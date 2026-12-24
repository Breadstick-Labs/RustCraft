//! Forged, carved and mineral bodies.
use super::*;

pub(super) fn sentinel(m: &mut Model) {
    let copper = m.kind == CopperGolem;
    let tree = m.kind == Creaking;
    let echo = m.kind == Warden;
    let coat = match m.kind {
        CopperGolem => [0xda804a, 0xae8457, 0x5e9a76, 0x4ba497][m.skin],
        Creaking => 0x6e695b,
        Warden => 0x12353d,
        _ => 0xdedbc9,
    };
    let trim = match m.kind {
        CopperGolem => shade(coat, -41),
        Creaking => 0x443930,
        Warden => 0x3f7970,
        _ => 0x929188,
    };
    let width = if tree {
        11
    } else if echo {
        27
    } else {
        20
    };
    let h = if tree {
        17
    } else if copper {
        9
    } else {
        12
    };
    m.part(BODY, [0, h + 4, 0], [width, 10, 11], coat);
    m.part(BODY, [0, 21, 0], [width + 3, 6, 13], coat);
    m.part(BODY, [0, h + 1, 0], [width - 3, 4, 10], trim);
    let j = head([0, 23, -1]);
    for s in [-1, 1] {
        let offset = if tree { 4 } else { 6 };
        let w = if tree { 4 } else { 7 };
        let foot = leg([offset * s, h, 0]);
        m.part(
            foot,
            [offset * s, h / 2 + 1, 0],
            [w, h, 8],
            shade(coat, -13),
        );
        m.part(foot, [offset * s, 2, -1], [w + 1, 4, 10], trim);
        let x = s * (width / 2 + 5);
        let a = arm([x, 22, 0]);
        let shoulder = if tree && s > 0 { 24 } else { 21 };
        let length = if copper { 13 } else { 18 };
        m.part(a, [x, shoulder, 0], [w + 2, 7, 11], shade(coat, 13));
        m.part(a, [x, shoulder - length / 2, -1], [w, length, 9], coat);
        m.part(a, [x, shoulder - length + 3, -1], [w + 1, 3, 10], trim);
        if m.ornate {
            m.part(a, [x, shoulder + 1, -6], [w - 2, 2, 1], shade(trim, 17));
        }
        if echo {
            m.part(j, [s * 11, 27, -2], [7, 4, 6], trim);
            for (x, y) in [(12, 30), (15, 31), (17, 28)] {
                m.part(j, [s * x, y, -2], [3, 4, 3], CYAN);
            }
            for i in 0..3 {
                m.part(
                    BODY,
                    [s * (8 + i), 21 - 3 * i, -7],
                    [9 - 2 * i, 2, 3],
                    0xcfc294,
                );
            }
            m.part(a, [x, 6, -6], [5, 2, 2], CYAN);
        } else if tree {
            m.part(a, [x + s * 4, shoulder + 3, 1], [3, 8, 4], trim);
            m.part(a, [x + s * 5, shoulder + 7, 1], [4, 3, 3], coat);
            m.part(BODY, [s * 3, 22, -6], [3, 8, 2], shade(trim, 18));
        }
    }
    if echo {
        m.part(j, [0, 26, -3], [17, 10, 13], NAVY);
        m.part(j, [0, 24, -10], [13, 4, 1], COAL);
        m.pair(j, [5, 25, -10], [2, 3, 2], trim);
        m.part(BODY, [0, 18, -7], [8, 7, 2], 0x15455a);
        m.pair(BODY, [2, 19, -9], [3, 4, 2], CYAN);
        m.part(BODY, [0, 16, -9], [4, 2, 2], 0x65c5b3);
    } else if tree {
        m.part(j, [2, 27, 0], [10, 10, 10], coat);
        m.part(j, [6, 31, 0], [4, 5, 7], trim);
        m.part(j, [-3, 26, -2], [5, 6, 9], trim);
        for (x, y) in [(-3, 27), (3, 26), (5, 29)] {
            m.part(Joint(107, j.1), [x, y, -6], [3, 1, 2], 0xff8f29);
        }
        m.part(BODY, [1, 18, -6], [2, 4, 2], 0xee8933);
    } else {
        if copper {
            m.part(j, [0, 23, -1], [23, 10, 15], coat);
            m.part(j, [0, 29, 0], [3, 6, 3], trim);
            m.part(j, [0, 32, 0], [7, 3, 6], coat);
            m.part(BODY, [0, 15, -6], [9, 5, 2], trim);
            m.part(BODY, [0, 15, -7], [5, 3, 1], HONEY);
            m.pair(j, [10, 24, -3], [4, 5, 12], trim);
        } else {
            m.part(j, [0, 27, -1], [13, 10, 11], coat);
            for (x, y) in [(-8, 23), (-6, 20), (-5, 17), (-8, 16), (6, 12)] {
                m.part(BODY, [x, y, -7], [4, 3, 2], REED);
            }
            for i in 0..m.skin as i16 {
                let x = 7 - i * 4;
                m.part(BODY, [x, 21 - i, -7], [2, 4, 1], EARTH);
                m.part(BODY, [x - 1, 19 - i, -7], [4, 1, 1], EARTH);
                m.part(j, [x - 2, 30 - i, -7], [1, 3, 1], trim);
            }
        }
        let [y, z] = if copper { [24, -9] } else { [28, -7] };
        m.eyes(j, [5, y, z], if copper { CYAN } else { RED });
        m.part(j, [0, y - 3, z - 1], [4, 6, 4], shade(coat, -19));
    }
}

pub(super) fn mineral(m: &mut Model) {
    if m.kind == SulfurCube {
        for (y, w, c) in [
            (5, 21, 0xb5682d),
            (13, 24, 0xd68c32),
            (21, 24, 0xedb936),
            (28, 20, 0xffd568),
        ] {
            m.part(BODY, [0, y, 0], [w, 8, w], c);
        }
        let j = head([0, 14, -11]);
        m.pair(j, [6, 14, -12], [4, 5, 2], 0x553327);
        m.part(j, [1, 10, -12], [6, 2, 2], EARTH);
        for (x, y, z) in [(-4, 24, -10), (9, 19, -7), (3, 27, 8), (-10, 7, 2)] {
            m.part(BODY, [x, y, z], [5, 5, 6], 0xffe65e);
            if m.ornate {
                m.part(BODY, [x - 1, y + 2, z - 3], [3, 2, 1], SHELL);
            }
        }
        return;
    }
    for s in [-1, 1] {
        let j = leg([s * 5, 16, 0]);
        m.part(j, [s * 5, 9, 0], [4, 15, 5], 0x693939);
        m.part(j, [s * 5, 2, -1], [6, 4, 8], COAL);
    }
    let j = head([0, 19, 0]);
    m.part(j, [0, 23, 0], [23, 17, 21], 0xad3c32);
    m.part(j, [0, 17, 0], [21, 6, 20], 0x7d3231);
    m.eyes(j, [6, 24, -11], SHELL);
    m.part(j, [0, 19, -11], [11, 2, 1], COAL);
    for (y, z, w) in [(19, -6, 10), (23, 0, 7), (26, 5, 11)] {
        m.pair(
            j,
            [13, y, z],
            [w, 2, 2],
            if m.ornate { 0xffc79c } else { 0xab8785 },
        );
    }
    m.part(j, [4, 30, 3], [6, 4, 8], COPPER);
}
