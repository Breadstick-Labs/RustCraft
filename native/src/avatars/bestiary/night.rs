//! Biped bases, cloth layers and weapons. Weapon grips share the same
//! shoulder as the respective hand even while the body faces across a path.
use super::*;

fn limbs(m: &mut Model, skin: Dye, coat: Dye, boots: Dye, thin: bool) -> Joint {
    let h = if m.small { 9 } else { 12 };
    let w = if thin { 4 } else { 7 };
    let reach = if m.small { 9 } else { 12 };
    for s in [-1, 1] {
        let f = leg([s * 4, h, 0]);
        m.part(
            f,
            [s * 4, h / 2 + 1, 0],
            [w, h - 1, w + 1],
            if thin { skin } else { boots },
        );
        m.part(
            f,
            [s * 4, 2, -1],
            [w, 4, w + 3],
            if thin { skin } else { shade(boots, -21) },
        );
        let a = arm([s * 11, 21, 0]);
        m.part(a, [s * 11, 21 - reach / 2, 0], [w, reach, 6], skin);
        m.part(a, [s * 11, 20, 0], [w + 1, 6, 7], coat);
        if !thin {
            m.part(a, [s * 11, 22 - reach, -1], [7, 5, 7], skin);
            if m.ornate {
                m.part(a, [s * 11, 25 - reach, 0], [w + 1, 2, 7], shade(coat, -40));
            }
        }
    }
    m.part(BODY, [0, (h + 23) / 2, 0], [15, 23 - h, 8], coat);
    if thin {
        for y in [14, 17, 20] {
            m.part(BODY, [0, y, -4], [11, 2, 2], skin);
        }
    } else {
        m.part(BODY, [0, h + 1, 0], [16, 2, 9], shade(boots, -34));
        m.part(BODY, [0, h + 1, -5], [4, 2, 2], HONEY);
    }
    let j = head([0, 23, 0]);
    let width = if m.small { 20 } else { 16 };
    m.part(j, [0, 27, 0], [width, 10, width - 1], skin);
    j
}

fn hatchet(m: &mut Model, gold: bool) {
    let a = arm([11, 21, 0]);
    let c = if gold { HONEY } else { IRON };
    m.part(a, [11, 12, -4], [3, 13, 3], EARTH);
    m.part(a, [11, 17, -7], [4, 5, 9], shade(c, -23));
    m.part(a, [11, 16, -12], [3, 7, 4], c);
    m.part(a, [11, 16, -14], [2, 6, 1], shade(c, 32));
}

fn stock(m: &mut Model) {
    let a = arm([11, 21, 0]);
    m.part(a, [11, 11, -6], [5, 3, 17], EARTH);
    m.part(a, [11, 11, -14], [22, 2, 3], 0xaf8057);
    m.part(a, [11, 11, -9], [23, 1, 1], SHELL);
    for x in [0, 22] {
        m.part(a, [x, 11, -12], [2, 2, 6], IRON);
    }
    m.part(a, [11, 13, -14], [2, 1, 10], IRON);
}

pub(super) fn cloak(m: &mut Model) {
    let (skin, coat, trim) = match m.kind {
        WanderingTrader => (0xaa7657, 0x225896, HONEY),
        Witch => (0x9b7e65, 0x582d73, REED),
        Evoker => (0x8c9186, 0x282632, HONEY),
        Pillager => (0x77817b, 0x8a3c43, 0x6b9994),
        Illusioner => (0x778493, 0x334769, CYAN),
        _ => (0x878b87, 0x515a62, 0xaf9169),
    };
    let j = limbs(m, skin, coat, EARTH, false);
    let z = if m.small { -10 } else { -8 };
    m.part(j, [0, 27, z], [14, 2, 1], shade(skin, -63));
    m.eyes(
        j,
        [4, 26, z],
        if m.kind == Witch { 0xb576da } else { 0x6acc8c },
    );
    m.part(j, [0, 24, z - 2], [4, 6, 5], shade(skin, -22));
    m.part(BODY, [0, 19, -5], [4, 8, 2], trim);
    m.pair(BODY, [6, 22, -4], [4, 3, 3], shade(coat, 30));
    if !matches!(m.kind, Pillager | Vindicator) {
        m.part(BODY, [0, 10, 0], [17, 11, 11], coat);
        m.part(BODY, [0, 5, 0], [18, 2, 12], trim);
        m.part(BODY, [0, 11, -6], [2, 10, 1], trim);
        m.part(BODY, [0, 16, -7], [15, 4, 6], shade(coat, -22));
        m.part(BODY, [1, 16, -10], [6, 3, 2], skin);
    }
    match m.kind {
        WanderingTrader | Illusioner => {
            let w = if m.small { 23 } else { 19 };
            m.part(j, [0, 31, 0], [w, 4, w], coat);
            m.pair(j, [w / 2 - 1, 26, 1], [3, 10, w - 2], coat);
            m.part(j, [0, 27, w / 2 - 1], [w - 1, 9, 3], coat);
            m.part(j, [0, 30, -w / 2], [w, 2, 2], trim);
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
            m.part(j, [0, 31, 0], [24, 2, 21], COAL);
            m.part(j, [0, 33, 0], [15, 4, 14], trim);
            m.part(j, [1, 36, 1], [11, 4, 11], COAL);
            m.part(j, [4, 39, 2], [7, 3, 7], COAL);
            m.part(j, [8, 40, 2], [5, 2, 5], COAL);
            m.part(j, [2, 24, z - 5], [2, 1, 1], REED);
        }
        Evoker => {
            m.pair(BODY, [4, 21, -6], [3, 5, 2], trim);
            m.part(BODY, [0, 19, -7], [4, 3, 1], REED);
        }
        Pillager => stock(m),
        Vindicator => hatchet(m, false),
        _ => unreachable!(),
    }
    if m.ornate {
        m.pair(j, [6, 24, z], [3, 1, 1], shade(skin, -22));
        m.pair(BODY, [5, 18, -5], [2, 2, 1], trim);
    }
}

pub(super) fn wander(m: &mut Model) {
    let thin = matches!(m.kind, Parched | WitherSkeleton);
    let boar = matches!(m.kind, Piglin | PiglinBrute);
    let (skin, coat, legs) = match m.kind {
        Giant => (0x6b9447, 0x369795, 0x483e7d),
        Piglin => (0xd68869, 0x6c4133, 0x4d3532),
        PiglinBrute => (0xca8766, 0x403736, 0x30282b),
        Drowned => (0x4e807c, 0x41625e, 0x365950),
        Frostbite => (0x83aabe, 0x305976, 0x314057),
        Parched => (0xc7a165, 0x9b754d, 0x765033),
        _ => (0x363642, 0x23232d, 0x24222f),
    };
    let j = limbs(m, skin, coat, legs, thin);
    let z = if m.small { -10 } else { -8 };
    m.eyes(
        j,
        [5, 27, z],
        match m.kind {
            Drowned | Frostbite => CYAN,
            PiglinBrute => HONEY,
            _ => SHELL,
        },
    );
    m.part(j, [0, 24, z], [7, 2, 1], shade(skin, -63));
    if boar {
        m.part(j, [0, 25, z - 2], [9, 4, 5], ROSE);
        m.pair(j, [2, 25, z - 5], [2, 1, 1], WINE);
        m.pair(j, [10, 27, 0], [6, 5, 5], skin);
        m.pair(j, [11, 26, -2], [3, 4, 2], shade(skin, -39));
        if !m.small {
            m.pair(j, [5, 24, z - 3], [2, 4, 2], SHELL);
            if m.kind == PiglinBrute {
                m.part(j, [-5, 28, z - 2], [2, 6, 1], WINE);
                m.part(arm([-11, 21, 0]), [-11, 14, 0], [8, 6, 8], HONEY);
                hatchet(m, true);
            } else {
                stock(m);
            }
        }
    }
    match m.kind {
        Drowned => {
            m.part(j, [0, 30, 0], [-z * 2 + 1, 5, -z * 2 + 1], 0x385444);
            m.part(j, [-5, 27, z - 1], [4, 6, 2], REED);
            m.part(BODY, [2, 18, -5], [6, 6, 2], 0x8eb196);
            for x in [-4, 1, 6] {
                m.part(BODY, [x, 19, -6], [2, 5, 1], 0xc1c49d);
            }
        }
        Frostbite => {
            m.part(j, [0, 31, 0], [-z * 2 + 2, 4, -z * 2 + 2], SHELL);
            m.part(BODY, [0, 22, 0], [21, 4, 14], 0xcfdae0);
            m.pair(BODY, [6, 19, -6], [4, 6, 3], SHELL);
            m.part(BODY, [1, 19, -7], [4, 3, 2], CYAN);
        }
        Parched => {
            m.part(j, [0, 31, 0], [19, 3, 18], 0xe6cd8c);
            m.part(j, [-6, 26, 7], [7, 10, 3], coat);
            m.part(BODY, [0, 22, 0], [17, 4, 11], 0xaa603b);
            let a = arm([-11, 21, 0]);
            m.part(a, [-11, 11, -5], [2, 14, 2], EARTH);
            for y in [3, 19] {
                m.part(a, [-11, y, -3], [2, 3, 5], 0xa76a42);
            }
            m.part(a, [-11, 11, 0], [1, 17, 1], SHELL);
        }
        WitherSkeleton => {
            let a = arm([11, 21, 0]);
            m.part(a, [11, 11, -5], [3, 6, 3], EARTH);
            m.part(a, [11, 14, -5], [9, 2, 3], IRON);
            m.part(a, [11, 21, -5], [5, 12, 2], 0x818695);
            m.part(a, [11, 28, -5], [3, 2, 2], IRON);
        }
        _ => {}
    }
    if m.ornate {
        m.pair(BODY, [5, 21, -5], [3, 2, 2], shade(coat, 43));
    }
}
