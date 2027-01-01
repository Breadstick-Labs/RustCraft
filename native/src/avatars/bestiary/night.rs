//! Biped bases, cloth layers and weapons. Weapon grips share the same
//! shoulder as the respective hand even while the body faces across a path.
use super::*;

// Keep all facets of the bar on the hand joint, including the bright
// ridge that catches light when viewed from above.
fn ingot(m: &mut Model, a: Joint, [x, y, z]: Grid) {
    m.part(a, [x, y, z], [10, 3, 6], 0xf5ad24);
    m.part(a, [x, y + 2, z], [8, 1, 4], 0xffed77);
    m.part(a, [x, y, z - 3], [8, 2, 1], 0xffcf38);
}

fn limbs(m: &mut Model, skin: Dye, coat: Dye, boots: Dye) -> Joint {
    let h = if m.small { 9 } else { 12 };
    let w = 7;
    let reach = h;
    for s in [-1, 1] {
        let f = leg([s * 4, h, 0]);
        m.part(f, [s * 4, h / 2 + 1, 0], [w, h - 1, w + 1], boots);
        m.part(f, [s * 4, 2, -1], [w, 4, w + 3], shade(boots, -21));
        if !m.small && matches!(m.kind, Evoker | Illusioner) {
            // Both sleeves are built in the archer's shoulder space below.
            continue;
        }
        if m.kind == WanderingTrader && m.skin == 0 {
            // A single folded pair, connected to the body at the shoulders.
            m.part(BODY, [s * 10, 19, -2], [6, 8, 8], coat);
            m.part(BODY, [s * 9, 16, -6], [6, 5, 7], shade(coat, -22));
            continue;
        }
        // Two articulated bones meet at the elbow. Both ends of the
        // bracer stay on the forearm while the hand follows its grip.
        if !m.small
            && (matches!(m.kind, Pillager | Vindicator | Witch | WanderingTrader)
                || m.kind == Piglin && m.skin == 0)
        {
            let upper = if matches!(m.kind, Witch | WanderingTrader | Vindicator) {
                136
            } else {
                128
            } + u8::from(s < 0) * 2;
            let (u, f) = (Joint(upper, [0; 3]), Joint(upper + 1, [0; 3]));
            let x = s * 11;
            m.part(u, [x, 18, 0], [8, 7, 7], coat);
            let sleeve = if matches!(m.kind, Witch | WanderingTrader | Vindicator) {
                shade(coat, -22)
            } else {
                skin
            };
            m.part(f, [x, 13, 0], [7, 6, 6], sleeve);
            m.part(f, [x, 10, 0], [7, 4, 7], skin);
            m.part(f, [x, 12, 0], [8, 2, 7], shade(coat, -35));

            continue;
        }
        let a = arm([s * 11, 21, 0]);
        // Adult Piglin wrists use the wider soldier rig below. Run the
        // leather sleeve back to the torso without displacing the grip.
        let (shoulder, breadth) = match m.kind {
            Piglin if !m.small => (s * 10, 11),
            PiglinBrute => (s * 11, 11),
            _ => (s * 11, w + 1),
        };
        let offhand = (s < 0) == (m.skin & 8 != 0);
        if m.kind == Piglin && offhand && m.skin & 2 != 0 {
            // Bend the elbow and rest the ingot across the raised palm.
            let (x, y, z) = (
                s * 11,
                if m.small { 17 } else { 16 },
                if m.small { -7 } else { -9 },
            );
            m.part(a, [shoulder, 20, 0], [breadth, 7, 7], coat);
            m.part(a, [x, y, z / 2], [7, 5, -z + 1], skin);
            m.part(a, [x, y, z], [7, 5, 7], skin);

            ingot(m, a, [x, y + 3, z - 1]);
            continue;
        }
        if m.kind == Piglin && m.small && !offhand && m.skin & 4 != 0 {
            ingot(m, a, [s * 11, 13, -6]);
        }
        m.part(a, [s * 11, 21 - reach / 2, 0], [w, reach, 6], skin);
        m.part(a, [shoulder, 20, 0], [breadth, 6, 8], coat);
        m.part(a, [s * 11, 22 - reach, -1], [7, 5, 7], skin);
    }
    m.part(BODY, [0, (h + 23) / 2, 0], [15, 23 - h, 8], coat);
    if m.kind == Giant {
        for (x, y, z) in [(-4, h, -4), (2, h - 1, -4), (4, h, 4)] {
            m.part(BODY, [x, y, z], [4, 3, 2], coat);
        }
    } else {
        m.part(BODY, [0, h + 1, 0], [16, 2, 9], shade(boots, -34));
        m.part(BODY, [0, h + 1, -5], [4, 2, 2], HONEY);
    }
    let j = head([0, 23, 0]);
    let width = if m.small { 20 } else { 16 };
    let depth = if m.kind == Giant { 19 } else { width - 1 };
    m.part(j, [0, 27, 0], [width, 10, depth], skin);
    j
}

fn hatchet(m: &mut Model, gold: bool) {
    let a = blade([11, 21, 0]);
    let c = if gold { HONEY } else { IRON };
    m.part(a, [11, 12, -4], [3, 13, 3], EARTH);
    m.part(a, [11, 17, -7], [4, 5, 9], shade(c, -23));
    m.part(a, [11, 16, -12], [3, 7, 4], c);
    m.part(a, [11, 16, -14], [2, 6, 1], shade(c, 32));
}

// Grip (11,10,0). Two bent prods share rigid tips with the ends
// of the string. The middle of the string follows the loading hand.
fn stock(m: &mut Model) {
    let a = Joint(132, [0; 3]);
    m.part(a, [11, 10, 0], [4, 6, 4], shade(EARTH, -30));
    m.part(a, [11, 12, -4], [5, 3, 24], EARTH);
    m.part(a, [11, 12, 7], [6, 5, 4], shade(EARTH, -15));
    m.part(a, [11, 12, -14], [6, 4, 5], IRON);
    m.part(a, [11, 10, -4], [4, 4, 5], shade(EARTH, 16));
    for side in [-1, 1] {
        m.part(a, [11 + side * 6, 12, -15], [9, 2, 3], 0xaf8057);
        m.part(a, [11 + side * 11, 12, -14], [4, 2, 3], EARTH);
        m.part(a, [11 + side * 13, 13, -12], [2, 3, 4], IRON);
        m.part(a, [11 + side * 2, 14, -6], [1, 1, 13], HONEY);
    }
    for x in [5, 17] {
        m.part(Joint(133, [0; 3]), [x, 14, -11], [12, 1, 1], SHELL);
    }
    let bolt = Joint(134, [0; 3]);
    m.part(bolt, [11, 15, -10], [1, 1, 18], 0xb99776);
    m.part(bolt, [11, 15, -19], [3, 2, 3], IRON);
    m.part(bolt, [11, 15, -3], [3, 1, 4], SHELL);
}

pub(super) fn drink(m: &mut Model, milk: bool) {
    if !milk {
        return flask(m);
    }
    let j = Joint(135, [0; 3]);
    m.part(j, [11, 11, -3], [8, 5, 8], 0x707d8b);
    m.part(j, [11, 13, -3], [10, 1, 10], 0xc8d3d7);
    m.part(j, [11, 14, -3], [8, 1, 8], 0xfff9e8);
    for x in [6, 16] {
        m.part(j, [x, 12, -3], [1, 3, 2], IRON);
    }
}

fn flask(m: &mut Model) {
    let j = Joint(135, [0; 3]);
    m.part(j, [11, 11, -3], [6, 3, 6], 0x9626a7);
    m.part(j, [11, 13, -3], [5, 1, 5], 0xbd60ce);
    m.part(j, [11, 14, -3], [2, 2, 2], 0xadd9ee);
    m.part(j, [11, 15, -3], [4, 1, 4], 0xf2d6ff);
    m.part(j, [11, 16, -3], [2, 1, 2], EARTH);
    m.part(j, [12, 12, -6], [1, 2, 1], SHELL);
}

// A forked sea-green pennant with a copper chevron, fixed to the back
// harness so it stays upright while the head turns and both arms reload.
fn captain(m: &mut Model) {
    let copper = 0xe49c56;
    let cloth = 0x236360;
    m.part(BODY, [0, 18, 6], [6, 6, 4], shade(EARTH, -22));
    m.part(BODY, [0, 30, 9], [2, 26, 2], EARTH);
    m.part(BODY, [0, 42, 10], [22, 2, 2], copper);
    m.part(BODY, [0, 36, 11], [18, 10, 1], cloth);
    m.pair(BODY, [6, 30, 11], [6, 2, 1], cloth);
    for z in [10, 12] {
        m.pair(BODY, [5, 38, z], [4, 2, 1], copper);
        m.pair(BODY, [3, 36, z], [4, 2, 1], copper);
        m.part(BODY, [0, 34, z], [4, 2, 1], copper);
    }
}

pub(super) fn cloak(m: &mut Model) {
    let start = m.vertices.len();
    let (skin, coat, trim) = match m.kind {
        WanderingTrader => (0xaa7657, 0x225896, HONEY),
        Witch => (0x9b7e65, 0x582d73, REED),
        Evoker => (0x8c9186, 0x282632, HONEY),
        Pillager => (0x77817b, 0x8a3c43, 0x6b9994),
        Illusioner => (0x778493, 0x334769, CYAN),
        _ => (0x878b87, 0x515a62, 0xaf9169),
    };
    let j = limbs(m, skin, coat, EARTH);
    let z = if m.small { -10 } else { -8 };
    m.part(j, [0, 27, z], [14, 2, 1], shade(skin, -63));
    m.eyes(
        j,
        [4, 26, z],
        if m.kind == Witch { 0xb576da } else { 0x6acc8c },
    );
    m.part(j, [0, 24, z - 2], [4, 6, 5], shade(skin, -22));
    m.part(BODY, [0, 21, -5], [5, 3, 2], trim);
    m.pair(BODY, [6, 22, -4], [5, 3, 3], shade(coat, -17));
    if !matches!(m.kind, Pillager | Vindicator) {
        m.part(BODY, [0, 13, 0], [18, 8, 11], coat);
        m.part(BODY, [0, 8, 0], [20, 7, 13], coat);
        m.part(BODY, [0, 5, 0], [21, 1, 14], trim);
        if m.kind == WanderingTrader && m.skin == 0 {
            m.part(BODY, [0, 16, -7], [15, 4, 6], shade(coat, -22));
            m.part(BODY, [1, 16, -10], [6, 3, 2], skin);
        }
    }
    match m.kind {
        WanderingTrader | Illusioner => {
            let w = if m.small { 23 } else { 19 };
            m.part(j, [0, 31, 0], [w, 4, w], coat);
            m.pair(j, [w / 2 - 1, 26, -1], [4, 11, w + 1], coat);
            m.part(j, [0, 27, w / 2 - 1], [w - 1, 9, 3], coat);
            m.part(j, [0, 30, -w / 2], [w, 1, 3], trim);
            if m.kind == Illusioner {
                m.pair(j, [5, 28, z - 1], [5, 2, 1], NAVY);
                m.part(j, [0, 31, z - 2], [4, 3, 2], SHELL);
            } else {
                m.part(BODY, [0, 13, 7], [18, 17, 8], EARTH);
                m.part(BODY, [0, 20, 7], [20, 5, 9], RED);
                m.pair(BODY, [6, 13, 11], [2, 16, 2], HONEY);
            }
        }
        Witch => {
            flask(m);
            m.part(j, [0, 31, 0], [24, 2, 21], COAL);
            m.part(j, [0, 33, 0], [16, 3, 15], COAL);
            m.part(j, [0, 33, -8], [4, 2, 2], REED);
            m.part(j, [-1, 35, 1], [12, 3, 12], COAL);
            let hook = m.vertices.len();
            m.part(j, [-3, 37, 2], [8, 3, 8], COAL);
            m.part(j, [-6, 39, 3], [6, 2, 5], COAL);
            m.part(j, [-10, 39, 3], [4, 1, 4], COAL);
            m.tilt(hook, [-1, 36, 2], [-8, 0, 13]);
            m.part(j, [2, 24, z - 5], [2, 1, 1], 0x614331);
        }
        Evoker => {
            m.pair(BODY, [4, 22, -5], [2, 3, 2], trim);
            m.part(BODY, [0, 21, -6], [3, 2, 2], REED);
        }
        Pillager => stock(m),
        Vindicator => hatchet(m, false),
        _ => unreachable!(),
    }
    if matches!(m.kind, Pillager | Vindicator) && !m.small && m.skin == 1 {
        captain(m);
    }

    if !m.small && matches!(m.kind, Evoker | Illusioner) {
        // Copy the local face and robe onto the two-handed rig. Never
        // interpret packed pivot bytes as painted material coordinates.
        for v in &mut m.vertices[start..] {
            v.tile = match v.tile & 255 {
                97 => 65,
                98 => 78,
                99 => 79,
                _ => 67,
            };
        }
        super::super::folk::sleeves(m.vertices, m.at, m.kind, m.skin == 0);
    }
}

pub(super) fn wander(m: &mut Model) {
    let start = m.vertices.len();
    let boar = matches!(m.kind, Piglin | PiglinBrute);
    let (skin, coat, legs) = match m.kind {
        Giant => (0x6b9447, 0x369795, 0x483e7d),
        Piglin => (0xd68869, 0x6c4133, 0x4d3532),
        PiglinBrute => (0xca8766, 0x403736, 0x30282b),
        _ => unreachable!("unexpected wanderer"),
    };
    let j = limbs(m, skin, coat, legs);
    if m.kind == Giant {
        return;
    }
    let z = if m.small { -10 } else { -8 };
    m.eyes(
        j,
        [5, 27, z],
        match m.kind {
            PiglinBrute => HONEY,
            _ => SHELL,
        },
    );
    m.part(j, [0, 24, z], [7, 2, 1], shade(skin, -63));
    if boar {
        m.part(j, [0, 25, z - 2], [11, 4, 6], ROSE);
        m.pair(j, [3, 25, z - 5], [2, 1, 1], WINE);
        for s in [-1, 1] {
            let ear = m.vertices.len();
            m.part(j, [s * 12, 28, 0], [10, 4, 4], skin);
            m.part(j, [s * 13, 28, -2], [6, 3, 1], shade(skin, -39));
            m.tilt(ear, [s * 8, 30, 0], [0, s * 16, -s * 31]);
        }
        if !m.small {
            m.pair(j, [6, 24, z - 3], [2, 3, 3], SHELL);
            if m.kind == PiglinBrute {
                m.part(j, [-5, 28, z - 2], [2, 6, 1], WINE);
                let guard = arm([-11, 21, 0]);
                m.part(guard, [-11, 14, 0], [10, 7, 9], HONEY);
                m.part(guard, [-11, 17, 0], [11, 1, 10], 0x9a5b25);
                m.part(guard, [-11, 11, 0], [11, 1, 10], 0x9a5b25);
                hatchet(m, true);
            } else if m.skin == 0 {
                stock(m);
            }
        }
    }

    // Adult raiders share the soldier's armor and melee grip. Strip
    // generic pivots when putting their garments on the same joints.
    if m.kind == Piglin && !m.small {
        for v in &mut m.vertices[start..] {
            v.tile = match v.tile & 255 {
                96 => 122,
                97 => 120,
                98 => 123,
                99 => 124,
                100 | 101 => {
                    let side = (v.pos[0] - m.at[0]).signum();
                    v.pos[0] += side * (0.34375 - 11. * m.unit[0]);
                    if side < 0. { 125 } else { 126 }
                }
                other => other,
            };
        }
    }
}
