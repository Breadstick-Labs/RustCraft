//! River and reef actors. The tail pivots start at the end of the
//! trunk so a turn can never move an eye or a carried rider.
use super::*;

// Paired body and gill pigments for the model and bucket in coat order.
pub(crate) const AXOLOTLS: [(u32, u32); 5] = [
    (0xf69da2, 0xbf415c),
    (0x947555, 0x70463f),
    (0xeeb840, 0xed6a30),
    (0x8edfd6, 0xf4a399),
    (0x7a82c6, 0xeb8c53),
];

pub(super) fn swim(m: &mut Model) {
    if m.kind == Dolphin {
        dolphin(m);
        return;
    }
    let (coat, fin) = AXOLOTLS[m.skin];

    let j = head([0, 15, -8]);
    let t = tail([0, 15, 10]);
    let width = if m.small { 23 } else { 20 };
    m.part(BODY, [0, 12, 0], [14, 12, 22], coat);
    m.part(j, [0, 13, -12], [width, 15, 12], coat);
    m.pair(j, [7, 16, -18], [3, 4, 1], COAL);
    m.part(j, [0, 11, -18], [8, 1, 1], shade(coat, -36));
    for side in [-1, 1] {
        for (y, angle) in [(11, -20), (16, 18), (20, 65)] {
            let start = m.vertices.len();
            m.part(j, [side * 12, y, -11], [8, 2, 2], fin);
            m.part(j, [side * 16, y + 1, -11], [2, 4, 1], shade(fin, 38));
            m.part(j, [side * 13, y + 2, -11], [2, 3, 1], shade(fin, 20));
            m.tilt(start, [side * 8, y, -11], [0, -side * 16, side * angle]);
        }
        for z in [-6, 6] {
            let foot = leg([6 * side, 9, z]);
            m.part(foot, [9 * side, 6, z], [7, 4, 3], coat);
            m.part(foot, [12 * side, 4, z], [3, 5, 3], shade(coat, -18));
            for toe in [-1, 1] {
                m.part(foot, [13 * side, 2, z + toe], [4, 2, 1], fin);
            }
        }
    }
    m.part(t, [0, 13, 20], [5, 8, 21], coat);
    let crest = m.vertices.len();
    m.part(BODY, [0, 20, 2], [1, 6, 18], fin);
    m.part(t, [0, 15, 23], [1, 16, 25], fin);
    for v in &mut m.vertices[crest..] {
        v.translucent = true;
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
    let dorsal = m.vertices.len();
    m.part(BODY, [0, 30, 4], [2, 9, 8], dark);
    m.part(BODY, [0, 36, 6], [1, 4, 5], dark);
    m.tilt(dorsal, [0, 26, 4], [24, 0, 0]);

    let j = head([0, 16, -8]);
    let brow = if m.small { 22 } else { 20 };
    let nose = if m.small { 6 } else { 8 };
    let tip = -18 - nose / 2;
    m.part(j, [0, 16, -13], [wide + 1, brow, 13], flank);
    let forehead = m.vertices.len();
    m.part(j, [0, 25, -12], [wide - 1, brow - 12, 13], back);
    m.tilt(forehead, [0, 26, -8], [-9, 0, 0]);
    m.part(j, [0, 8, -14], [wide - 1, 7, 12], milk);
    m.part(j, [0, 14, tip], [5, 4, nose], flank);
    m.part(j, [0, 12, tip], [5, 1, nose], dark);
    m.part(j, [0, 11, tip], [5, 2, nose], milk);
    m.pair(j, [wide / 2 - 2, 18, -20], [3, 4, 1], COAL);
    m.pair(j, [wide / 2 + 1, 18, -18], [1, 4, 3], COAL);
    m.pair(j, [wide / 2 - 2, 19, -21], [1, 1, 1], SHELL);
    m.part(j, [0, if m.small { 30 } else { 29 }, -11], [3, 1, 2], dark);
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
}

pub(super) fn sentry(m: &mut Model) {
    let old = m.kind == ElderGuardian;
    let body = if old { 0xb9afa6 } else { 0x497c78 };
    let point = if old { 0x595675 } else { 0xee7642 };
    let j = head([0, 16, 0]);
    m.part(BODY, [0, 16, 0], [20, 23, 20], body);
    for s in [-1, 1] {
        m.pair(BODY, [8, 16, s * 9], [6, 24, 6], shade(body, -21));
        let length = if old { 14 } else { 11 };
        for x in [-1, 1] {
            let outer = m.vertices.len();
            m.part(BODY, [14 * x, 16, 6 * s], [length, 3, 3], point);
            m.tilt(outer, [9 * x, 16, 6 * s], [0, -x * s * 30, 10 * x * s]);
            for up in [-1, 1] {
                let stake = m.vertices.len();
                m.part(BODY, [6 * x, 16 + up * 13, s * 5], [3, length, 3], point);
                m.tilt(
                    stake,
                    [5 * x, 16 + up * 9, s * 5],
                    [up * s * 24, 0, -up * x * 30],
                );
            }
        }
    }
    m.part(BODY, [0, 16, -11], [14, 11, 3], shade(body, -45));
    m.part(BODY, [0, 16, -12], [12, 7, 2], SHELL);
    m.part(j, [2, 16, -13], [6, 6, 2], if old { 0x9f83cd } else { RED });
    m.part(j, [2, 16, -14], [3, 5, 1], COAL);
    m.part(j, [1, 18, -15], [2, 2, 1], SHELL);
    let t = tail([0, 16, 10]);
    for (z, w) in [(14, 10), (22, 7), (30, 4)] {
        m.part(t, [0, 16, z], [w, w, 9], shade(body, i32::from(z) - 16));
    }
    for s in [-1, 1] {
        let lobe = m.vertices.len();
        m.part(t, [0, 16 + 3 * s, 37], [2, 7, 11], point);
        m.tilt(lobe, [0, 16, 32], [-24 * s, 0, 0]);
    }
    m.pair(BODY, [10, 11, 1], [3, 5, 8], shade(body, 32));
}

pub(super) fn spiral(m: &mut Model) {
    let undead = m.kind == ZombieNautilus;
    let coral = undead && m.skin == 1;
    let shell = if coral {
        0xe79078
    } else if undead {
        0xc1cb9a
    } else {
        0xe8ba84
    };
    let mantle = if undead { 0x49756c } else { 0xa35960 };
    let mark = if coral {
        0x9e4852
    } else if undead {
        0x748261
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
        let z = [-17, -16, -19, -17, -16][i];
        let start = m.vertices.len();
        m.part(
            fin,
            [x, 6, z],
            [3, 3, 2 * (-z - 11)],
            shade(mantle, i as i32 * 10 - 13),
        );
        m.part(fin, [x, 5, 2 * z + 10], [2, 2, 6], shade(mantle, 36));
        m.tilt(start, fin.1, [if i % 2 == 0 { -5 } else { 9 }, -x * 3, 0]);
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
        }
        Harness::Carpet(_) | Harness::Chest | Harness::Flight { .. } => {}
    }
}
