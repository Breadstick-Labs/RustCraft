//! River and reef actors. The tail pivots start at the end of the
//! trunk so a turn can never move an eye or a carried rider.
use super::*;

pub(super) fn swim(m: &mut Model) {
    if m.kind == Dolphin {
        dolphin(m);
        return;
    }
    let coat = [0xf69da2, 0x947555, 0xeeb840, 0x8edfd6, 0x7a82c6][m.skin];
    let fin = [0xbf415c, 0x70463f, 0xed6a30, 0xf4a399, 0xeb8c53][m.skin];
    let j = head([0, 15, -8]);
    let t = tail([0, 15, 10]);
    let width = if m.small { 23 } else { 20 };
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
}

fn dolphin(m: &mut Model) {
    let (back, flank, milk) = if m.small {
        (0x638ba1, 0x94bdca, 0xd8e7e3)
    } else {
        (0x476984, 0x739eaf, 0xcbe1df)
    };
    let dark = shade(back, -20);
    let wide = if m.small { 16 } else { 14 };
    // Pale scallop from the jaw to the taper, with a darker saddle.
    m.part(BODY, [0, 14, 1], [wide, 10, 23], flank);
    m.part(BODY, [0, 23, 1], [wide, 8, 23], back);
    m.part(BODY, [0, 8, 0], [wide - 1, 6, 21], milk);
    m.part(BODY, [0, 15, 11], [wide - 2, 11, 6], flank);
    m.part(BODY, [0, 23, 11], [wide - 2, 5, 6], back);
    m.part(BODY, [0, 29, 4], [2, 6, 8], dark);
    m.part(BODY, [0, 33, 6], [2, 4, 4], dark);
    m.part(BODY, [0, 35, 8], [2, 2, 2], dark);
    m.pair(BODY, [wide / 2, 16, 1], [1, 3, 8], shade(flank, 11));

    let j = head([0, 16, -8]);
    let brow = if m.small { 22 } else { 20 };
    let nose = if m.small { 6 } else { 8 };
    let tip = -18 - nose / 2;
    m.part(j, [0, 16, -13], [wide + 1, brow, 13], flank);
    m.part(j, [0, 26, -12], [wide - 1, brow - 14, 12], back);
    m.part(j, [0, 8, -14], [wide - 1, 7, 12], milk);
    m.part(j, [0, 14, tip], [6, 4, nose], flank);
    m.part(j, [0, 11, tip], [6, 2, nose], dark);
    m.part(j, [0, 9, tip], [6, 2, nose], milk);
    m.pair(j, [wide / 2 - 2, 18, -20], [3, 4, 1], COAL);
    m.pair(j, [wide / 2 + 1, 18, -18], [1, 4, 3], COAL);
    m.pair(j, [wide / 2 - 2, 19, -21], [1, 1, 1], SHELL);
    m.part(j, [0, if m.small { 30 } else { 29 }, -11], [3, 1, 1], dark);
    for s in [-1, 1] {
        let w = wing([s * 5, 13, -4]);
        m.part(w, [s * 8, 12, -2], [7, 3, 7], dark);
        m.part(w, [s * 12, 12, 0], [3, 3, 6], dark);
        m.part(w, [s * 14, 12, 2], [2, 2, 4], dark);
    }
    let t = tail([0, 16, 11]);
    m.part(t, [0, 14, 17], [10, 10, 10], flank);
    m.part(t, [0, 21, 17], [10, 4, 10], back);
    m.part(t, [0, 15, 23], [7, 5, 7], flank);
    m.part(t, [0, 19, 23], [7, 3, 7], back);
    // Second hinge one peduncle length beyond the shared root.
    let fluke = Joint(110, t.1);
    m.pair(fluke, [4, 16, 28], [8, 3, 8], back);
    m.pair(fluke, [9, 16, 30], [4, 2, 6], dark);
    if m.ornate {
        m.pair(BODY, [wide / 2, 20, -5], [1, 2, 4], 0x9edbdb);
        m.pair(BODY, [wide / 2, 17, 7], [1, 2, 3], 0x9edbdb);
        m.pair(j, [wide / 2 + 1, 13, -15], [1, 1, 4], milk);
        m.pair(fluke, [8, 17, 29], [2, 2, 4], flank);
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
        m.part(BODY, [0, 16, -10], [13, 2, 2], 0xaa4738);
        m.part(BODY, [0, 16, -11], [4, 3, 2], HONEY);
        m.pair(BODY, [10, 14, -8], [2, 3, 2], HONEY);
    }
}

pub(super) fn tack(m: &mut Model, layer: super::super::creatures::Harness) {
    use super::super::creatures::Harness;
    match layer {
        Harness::Armor { material, dye } => {
            let (plate, backing, edge) = super::super::horse::colors(material, dye);
            // Segmented rim around the spiral. Leave room along the top
            // for both the coral crest and an independently fitted saddle.
            m.part(BODY, [0, 20, 14], [18, 12, 4], backing);
            m.part(BODY, [0, 20, 16], [16, 10, 2], plate);
            for (y, z, h, d) in [
                (27, 3, 5, 17),
                (19, 12, 12, 4),
                (12, 3, 4, 17),
                (19, -6, 12, 5),
            ] {
                m.pair(BODY, [11, y, z], [3, h, d], plate);
            }
            m.pair(BODY, [12, 19, 3], [2, 5, 5], edge);
            m.pair(BODY, [13, 19, 3], [1, 3, 3], plate);
            m.part(BODY, [0, 21, -9], [18, 6, 3], plate);
            m.part(BODY, [0, 18, -11], [17, 1, 2], edge);
            if m.ornate {
                for y in [12, 27] {
                    for z in [-4, 3, 10] {
                        m.pair(BODY, [13, y, z], [2, 2, 2], edge);
                    }
                }
            }
        }
        Harness::Saddle { ridden } => {
            let leather = 0x7b402c;
            m.part(BODY, [0, 32, 1], [16, 6, 12], EARTH);
            m.part(BODY, [0, 36, 1], [18, 4, 14], leather);
            m.part(BODY, [0, 38, 7], [17, 4, 3], 0xad6052);
            m.part(BODY, [0, 38, -5], [13, 3, 2], 0xc68e57);
            for z in [-2, 7] {
                m.pair(BODY, [10, 32, z], [7, 4, 2], EARTH);
                m.pair(BODY, [14, 24, z], [2, 16, 2], leather);
                m.pair(BODY, [14, 19, z], [3, 3, 3], HONEY);
            }
            let foot = if ridden { 25 } else { 21 };
            m.pair(BODY, [14, foot, -2], [5, 1, 5], IRON);
            if m.ornate {
                m.part(BODY, [0, 38, 1], [14, 1, 9], 0x572935);
                m.pair(BODY, [7, 36, 8], [2, 2, 1], HONEY);
            }
        }
        Harness::Carpet(_) | Harness::Chest | Harness::Flight { .. } => {}
    }
}
