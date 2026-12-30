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
        _ => unreachable!(),
    };
    let trim = match m.kind {
        CopperGolem => shade(coat, -41),
        Creaking => 0x443930,
        Warden => 0x3f7970,
        _ => unreachable!(),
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
        7
    } else {
        12
    };
    m.part(BODY, [0, h + 4, 0], [width, 10, 11], coat);
    let shoulders = if copper { 17 } else { 21 };
    m.part(BODY, [0, shoulders, 0], [width + 3, 6, 13], coat);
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
        let x = s * (width / 2 + if echo { 7 } else { 5 });
        let shoulder = if tree { 21 + 3 * s } else { shoulders };
        let a = arm([x, shoulder, 0]);
        let length = if copper {
            12
        } else if tree {
            shoulder - 3
        } else {
            18
        };
        let w = if echo { 11 } else { w };
        m.part(a, [x, shoulder, 0], [w + 2, 7, 11], shade(coat, 13));
        m.part(a, [x, shoulder - length / 2, -1], [w, length, 9], coat);
        m.part(a, [x, shoulder - length + 3, -1], [w + 1, 3, 10], trim);

        if echo {
            // Antennae branch outside the shoulder line. Their roots
            // follow the skull, while the exposed heart stays on the torso.
            m.part(j, [s * 12, 28, -2], [10, 3, 5], trim);
            let fork = m.vertices.len();
            m.part(j, [s * 17, 29, -2], [4, 6, 4], trim);
            m.part(j, [s * 19, 31, -2], [4, 3, 3], CYAN);
            m.part(j, [s * 16, 32, -2], [2, 3, 3], CYAN);
            m.tilt(fork, [s * 16, 28, -2], [0, 0, -s * 32]);
            m.part(j, [s * 19, 27, -2], [5, 2, 3], trim);
            for (x, y, w) in [(9, 21, 9), (10, 18, 7), (8, 15, 6)] {
                let rib = m.vertices.len();
                m.part(BODY, [s * x, y, -7], [w, 2, 3], 0xcfc294);
                m.tilt(rib, [s * x, y, -7], [0, 0, s * (y - 14)]);
            }
            m.part(a, [x, 6, -6], [7, 2, 2], CYAN);
        } else if tree {
            m.part(a, [x + s * 4, shoulder + 3, 1], [3, 8, 4], trim);
            m.part(a, [x + s * 5, shoulder + 7, 1], [4, 3, 3], coat);
            m.part(BODY, [s * 3, 22, -6], [3, 8, 2], shade(trim, 18));
        }
    }
    if echo {
        m.part(j, [0, 26, -3], [17, 10, 13], NAVY);
        m.part(j, [0, 24, -10], [13, 4, 1], COAL);
        m.part(BODY, [0, 18, -6], [12, 10, 2], 0x15455a);
        m.pair(BODY, [2, 19, -7], [3, 4, 1], CYAN);
        m.part(BODY, [0, 16, -7], [4, 2, 1], 0x65c5b3);
    } else if tree {
        m.part(j, [2, 27, 0], [10, 10, 10], coat);
        m.part(j, [6, 31, 0], [3, 5, 6], trim);
        m.part(j, [-3, 26, 0], [5, 6, 8], trim);
        m.part(j, [-2, 30, 1], [2, 7, 4], coat);
        m.part(j, [1, 32, 3], [3, 4, 3], trim);
        for (x, y, w) in [(-1, 29, 4), (2, 26, 5), (3, 23, 3)] {
            m.part(Joint(107, j.1), [x, y, -5], [w, 1, 2], 0xff8f29);
        }
    } else {
        m.part(j, [0, 22, -1], [24, 11, 19], coat);
        m.part(j, [0, 29, 0], [4, 6, 4], trim);
        m.part(j, [0, 32, 0], [9, 5, 9], coat);
        if m.bonded {
            // The flower sits on the rod. Move every petal with the head.
            m.part(j, [0, 35, 0], [2, 4, 2], REED);
            m.part(j, [-2, 35, 0], [3, 1, 2], 0x75b14b);
            m.part(j, [0, 37, -1], [6, 3, 4], 0xbd273b);
            m.pair(j, [3, 38, -1], [3, 3, 4], 0xec3942);
            m.part(j, [0, 39, 1], [5, 3, 3], 0xff5340);
            m.part(j, [0, 38, -2], [3, 2, 3], 0x491e30);
        }
        m.part(BODY, [0, 12, -6], [12, 4, 2], trim);
        m.pair(j, [10, 22, -3], [5, 6, 13], trim);
        m.eyes(j, [5, 22, -11], 0xffd281);
        m.part(j, [0, 19, -13], [5, 7, 6], shade(coat, -19));
    }
}

pub(super) fn mineral(m: &mut Model) {
    if m.kind == SulfurCube {
        if m.bonded {
            if let Some(material) = rustcraft_survival::life::Swallowed::ALL
                .get(m.skin)
                .copied()
            {
                inclusion(m, material);
            }
        }
        let j = head([0, 14, -8]);
        m.part(BODY, [0, 15, 0], [16, 15, 16], 0xd99836);
        m.pair(j, [5, 14, -9], [3, 4, 2], 0x553327);
        m.part(j, [0, 10, -9], [4, 2, 2], EARTH);
        for (x, y, z) in [(-4, 24, -7), (8, 19, -5), (3, 25, 6), (-8, 10, 2)] {
            m.part(BODY, [x, y, z], [4, 4, 4], 0xffe65e);
        }
        let shell = m.vertices.len();
        m.part(BODY, [0, 16, 0], [24, 32, 24], 0xffe17e);
        for v in &mut m.vertices[shell..] {
            v.translucent = true;
        }
        return;
    }
    // Extend the cold belly over the knees. The soles, rider anchor
    // and head hinge stay in place as the Strider steps ashore.
    let chilled = m.skin == 1;
    let (hide, belly, leg_color) = if chilled {
        (0x75558a, 0x513b66, 0x503f5a)
    } else {
        (0xad3c32, 0x7d3231, 0x693939)
    };
    for s in [-1, 1] {
        let j = leg([s * 5, 16, 0]);
        m.part(j, [s * 5, 9, 0], [4, 15, 5], leg_color);
        m.part(j, [s * 5, 2, -1], [6, 4, 8], COAL);
    }
    let j = head([0, 19, 0]);
    m.part(j, [0, 23, 0], [23, 17, 21], hide);
    let tuck = i16::from(chilled);
    m.part(j, [0, 17 - tuck, 0], [21, 6 + 2 * tuck, 20], belly);
    m.eyes(j, [6, 24, -11], SHELL);
    if chilled {
        m.part(j, [0, 19, -11], [7, 2, 1], COAL);
        m.pair(j, [5, 18, -11], [3, 2, 1], COAL);
        m.pair(j, [7, 17, -11], [1, 2, 1], COAL);
    } else {
        m.part(j, [0, 19, -11], [11, 2, 1], COAL);
    }
    for side in [-1, 1] {
        for (y, z, w, angle) in [
            (23, -7, 13, 52),
            (24, -2, 11, 33),
            (26, 3, 13, 27),
            (26, 8, 9, 45),
        ] {
            let first = m.vertices.len();
            m.part(j, [side * (10 + w / 2), y, z], [w, 1, 1], 0xefd3b6);
            m.tilt(first, [side * 10, y, z], [0, -side * 15, -side * angle]);
        }
    }
}

// Leave four openings around one solid core. Corner facets frame the actual
// material, so the load remains legible from behind and in profile.
fn inclusion(m: &mut Model, material: rustcraft_survival::life::Swallowed) {
    use rustcraft_survival::life::Swallowed::*;
    let (base, fleck, seam) = match material {
        Stone => (0x767881, 0xbac3c9, 0x55515e),
        Wood => (0x995333, 0xe9b561, 0x643c2c),
        Earth => (0x714530, 0xad7952, 0x46332b),
        Metal => (0x94a6aa, 0xf0ffff, 0x516970),
        Coral => (0xd45361, 0xffa689, 0x983259),
        Wool => (0xe8d7c9, 0xfffaf3, 0xbdaaaa),
        PackedIce => (0x85c3f5, 0xe0faff, 0x4b90c4),
        Mushroom => (0xd83730, 0xffefda, 0x7a3022),
        Honeycomb => (0xd87619, 0xffdb58, 0x99430e),
        SoulSand => (0x59433e, 0xa68668, 0x281f29),
        Tnt => (0xc52928, 0xffedcc, 0x391f2b),
        Magma => (0x532b26, 0xff8217, 0xf5430d),
        BlueIce => (0x235ddb, 0x5ef3ff, 0x153973),
    };
    m.part(BODY, [0, 1, 0], [21, 2, 21], 0xb5682d);
    m.part(BODY, [0, 5, 0], [19, 8, 19], base);
    for z in [-9, 9] {
        m.pair(BODY, [9, 5, z], [4, 8, 4], 0xe29533);
    }
    for face in 0..4 {
        let mut mark = |x, y, w, h, color| {
            let (at, size) = match face {
                0 => ([x, y, -10], [w, h, 1]),
                1 => ([-x, y, 10], [w, h, 1]),
                2 => ([10, y, x], [1, h, w]),
                _ => ([-10, y, -x], [1, h, w]),
            };
            m.part(BODY, at, size, color);
        };
        match material {
            Tnt => {
                mark(-4, 5, 6, 3, fleck);
                mark(4, 5, 6, 3, fleck);
                mark(0, 5, 2, 3, seam);
                mark(-4, 8, 2, 1, seam);
                mark(4, 8, 2, 1, seam);
            }
            Wood | Metal | Wool => {
                mark(0, 5, 14, 1, seam);
                mark(-3, 7, 5, 1, fleck);
                mark(5, 3, 2, 1, fleck);
            }
            PackedIce | BlueIce | Magma => {
                for i in 0..3 {
                    mark(-3 + 2 * i, 3 + 2 * i, 3, 2, fleck);
                }
                mark(4, 4, 2, 3, seam);
            }
            SoulSand => {
                for sign in [-1, 1] {
                    mark(3 * sign, 7, 3, 2, seam);
                }
                mark(0, 4, 2, 2, seam);
            }
            _ => {
                mark(-4, 6, 3, 3, fleck);
                mark(2, 4, 3, 2, fleck);
                mark(5, 7, 2, 2, seam);
            }
        }
    }
}
