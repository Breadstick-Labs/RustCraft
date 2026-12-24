//! Trial chamber wanderers share the miner's reach and the scout's bow stance.
use super::*;
use Creature::*;

pub(super) fn draw(m: &mut Model<'_>, kind: Creature, ornate: bool, shorn: bool) {
    let (skin, cloth, trim, eyes) = match kind {
        Frostbite => (0x87b7c8, 0x305976, 0xcfdde0, 0x95eafc),
        Drowned => (0x4e807c, 0x304b50, 0x83b7a4, 0x9feede),
        WitherSkeleton => (0x393542, 0x24202f, 0x776883, 0xf57c53),
        Parched => (0xc7a165, 0x9b754d, 0xe6cd8c, 0xfbd486),
        Husk => (0x967044, 0xd7b674, 0xffdf9a, 0xffb443),
        Stray => (0xa5c9da, 0x385574, 0x7ca2b7, 0xafffff),
        Bogged => (0x8d9b69, 0x375949, 0x83ad45, 0xdfff5c),
        _ => unreachable!("unexpected trial wanderer {kind:?}"),
    };
    let husk = matches!(kind, Husk | Frostbite | Drowned);
    let width = if husk { 7 } else { 4 };
    for (leg, side) in [(0, -1), (1, 1)] {
        let x = 4 * side;
        let start = m.mark();
        m.part(
            [x, 10, 0],
            [width, 20, width],
            if kind == Husk {
                0x614634
            } else if husk {
                cloth
            } else {
                skin
            },
        );
        if ornate {
            m.part([x, 3, -1], [width + 1, 5, width + 3], cloth);
            m.part([x, 8 + side, 0], [width + 1, 2, width + 1], trim);
        }
        m.joint(start, HIP + leg);

        if !husk {
            continue;
        }
        let x = 10 * side;
        let start = m.mark();
        m.part([x, 26, 0], [width, 25, width], skin);
        m.part([x, 35, 0], [width + 1, 8, width + 1], cloth);
        if ornate {
            m.part([x, 23, 0], [width + 1, 4, width + 1], trim);
        }
        m.joint(start, REACH + 1 - leg);
    }
    let torso = m.mark();
    m.seam = 0.01;
    if husk {
        m.part([0, 29, 0], [14, 19, 9], cloth);
        m.part(
            [0, 23, 0],
            [15, 3, 10],
            if kind == Husk { 0x82412b } else { 0x293544 },
        );
        if kind == Frostbite {
            m.part([0, 38, 0], [19, 6, 14], trim);
            for side in [-1, 1] {
                m.part([side * 5, 34, -6], [4, 8 + side * 2, 3], 0xe2efee);
            }
            m.part([0, 36, -7], [4, 4, 2], eyes);
        }
        if kind == Drowned {
            m.part([2, 32, -5], [9, 9, 2], 0x72917c);
            for x in [-2, 2, 6] {
                m.part([x, 32, -6], [2, 9 - x / 2, 1], 0xc1c49d);
            }
        }
        if ornate {
            m.part([-3, 30, -5], [5, 10, 1], trim)
                .art(Face::Front, Design::Binding);
            m.part([3, 23, -5], [4, 4, 2], 0xd78737)
                .art(Face::Front, Design::Buckle);
        }
    } else {
        m.part([0, 30, 0], [4, 20, 6], skin);
        for y in [21, 26, 31, 36] {
            m.part([0, y, 0], [14, 3, 8], skin);
        }
    }
    m.part([0, 39, 0], [17, 5, 12], cloth);
    if !husk {
        if kind == Stray {
            for s in [-1, 1] {
                m.part([5 * s, 32 + s, -5], [4, 13 - s * 4, 3], cloth);
            }
        }
        m.joint(torso, archer::CHEST);
    }
    let head = m.mark();
    m.part([0, 48, 0], [16, 15, 16], skin);
    for side in [-1, 1] {
        m.part([4 * side, 48, -8], [5, 4, 2], 0x25232c);
        m.part([4 * side, 48, -9], [2, 2, 1], eyes).glow();
    }
    m.part([0, 43, -8], [7, 2, 1], 0x352d35);
    match kind {
        Drowned => {
            m.part([0, 54, 0], [17, 5, 17], 0x385444);
            for (x, len) in [(-7, 11), (-5, 7), (7, 15)] {
                m.part([x, 55 - len / 2, -9], [2, len, 2], 0x688b52);
            }
            if ornate {
                m.part([-4, 56, 2], [8, 2, 5], 0x9ead70);
            }
        }
        Frostbite => {
            m.part([0, 54, 0], [19, 6, 18], trim);
            for side in [-1, 1] {
                m.part([side * 9, 49, 0], [3, 10, 13], cloth);
                m.part([side * 8, 48, -7], [2, 10 - side * 3, 2], 0xd9eff2);
            }
            if ornate {
                m.part([3, 55, -9], [5, 2, 1], eyes);
            }
        }
        Parched => {
            m.part([0, 54, 0], [19, 4, 18], trim);
            m.part([0, 56, 0], [16, 2, 15], cloth);
            m.part([-6, 47, 8], [7, 19, 4], cloth);
            m.part([-7, 39, 8], [6, 3, 5], trim);
            m.part([0, 43, -8], [12, 3, 3], 0xa56039);
            if ornate {
                m.part([-6, 53, -9], [4, 5, 2], 0xd08641)
                    .art(Face::Front, Design::Buckle);
            }
        }
        WitherSkeleton => {
            m.part([0, 44, -8], [13, 5, 2], cloth);
            for x in [-4, 0, 4] {
                m.part([x, 43, -9], [2, 4, 1], trim);
            }
            if ornate {
                m.part([-5, 52, -8], [6, 1, 1], trim);
            }
        }
        Husk => {
            m.part([0, 52, 0], [18, 3, 18], trim);
            m.part([0, 55, 1], [17, 3, 16], cloth);
            m.part([-7, 44, 7], [5, 18, 4], trim);
        }
        Stray => {
            m.part([0, 55, 0], [20, 4, 19], cloth);
            m.part([0, 47, 8], [18, 14, 4], cloth);
            for s in [-1, 1] {
                m.part([9 * s, 47, 0], [3, 15, 18], cloth);
                m.part([9 * s, 46, -9], [3, 15, 2], trim);
            }
        }
        Bogged if shorn => {},
        Bogged => {
            m.part([0, 54, 0], [18, 5, 18], cloth);
            m.part([-7, 52, 0], [5, 7, 17], trim);
            for (x, y, z, cap) in [(-4, 58, 2, 0xc64b32), (5, 57, -3, 0xe1964d)] {
                m.part([x, 56, z], [2, 4, 2], 0xfce3af);
                m.part([x, y, z], [7, 3, 7], cap);
                if ornate {
                    m.part([x + 1, y + 1, z - 1], [3, 1, 3], 0xffda9e);
                }
            }
        }
        _ => unreachable!(),
    }
    if !husk {
        archer::head(m, head);
    }
}
