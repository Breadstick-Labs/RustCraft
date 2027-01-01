//! Trial chamber wanderers share the miner's reach and the scout's bow stance.
use super::*;
use Creature::*;

pub(super) fn draw(m: &mut Model<'_>, kind: Creature, shorn: bool) {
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

        m.joint(start, HIP + leg);

        if !husk {
            continue;
        }
        let x = 10 * side;
        let start = m.mark();
        m.part([x, 26, 0], [width, 25, width], skin);
        m.part([x, 35, 0], [width + 1, 8, width + 1], cloth);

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
        // Uneven tabs hang over the belt. A patch of seaweed runs
        // down the drowned shoulder, clear of the reaching hand.
        for (x, y, z) in [(-5, 20, -4), (1, 19, -4), (3, 20, 4)] {
            m.part([x, y, z], [4, 5, 2], cloth);
        }
        if kind == Drowned {
            m.part([-4, 35, -5], [5, 8, 2], 0x60865c);
            m.part([-2, 32, -6], [2, 9, 1], 0x658a5a);
        }
    } else {
        classic::ribs(m, skin);
    }
    m.part([0, 39, 0], [17, 5, 12], cloth);
    if !husk {
        if kind == Bogged && !shorn {
            m.part([-6, 37, 0], [6, 7, 12], 0x445e31);
            m.part([-6, 32, -6], [4, 10, 2], trim);
        }
        m.joint(torso, archer::CHEST);
        if kind == Stray {
            for (leg, s) in [(0, -1), (1, 1)] {
                let scarf = m.mark();
                m.part([5 * s, 32 + s, -5], [4, 13 - s * 4, 2], cloth);
                m.joint(scarf, archer::CHEST);
                // The lower strips follow the thighs into a seated pose.
                // Use the final leg joints to keep the cloth at body scale.
                let hem = m.mark();
                m.part([s * 6, 18 + s, 0], [4, 9 + s * 3, 9], cloth);
                m.joint(hem, 78 + leg);
            }
        }
    }
    let head = m.mark();
    m.part([0, 48, 0], [16, 15, 16], skin);
    // Recess the sockets in the face painting. Masks and wraps sit
    // proud of the jaw and follow the same head joint.
    if !husk {
        m.part([0, 42, -5], [12, 3, 8], skin);
    }
    match kind {
        Drowned => {
            m.part([-3, 55, 2], [11, 4, 13], 0x385444);
            m.part([5, 55, -4], [6, 3, 8], 0x527345);
            for (x, len) in [(-7, 10), (-5, 4), (7, 7)] {
                m.part([x, 55 - len / 2, -8], [2, len, 2], 0x688b52);
            }
        }
        Frostbite => {
            m.part([0, 54, 0], [18, 4, 18], trim);
            m.part([5, 56, 1], [8, 3, 13], 0x9bc8d1);
            m.part([-6, 54, -7], [5, 9, 4], 0xbddcde);
            for side in [-1, 1] {
                m.part([side * 9, 49, 0], [3, 10, 13], cloth);
                m.part([side * 8, 48, -7], [2, 10 - side * 3, 2], 0xd9eff2);
            }
        }
        Parched => {
            m.part([0, 54, 0], [19, 4, 18], trim);
            m.part([0, 56, 0], [16, 2, 15], cloth);
            m.part([-6, 47, 8], [7, 19, 4], cloth);
            m.part([-7, 39, 8], [6, 3, 5], trim);
            m.part([0, 43, -8], [12, 3, 3], 0xa56039);
        }
        WitherSkeleton => {}
        Husk => {
            m.part([0, 53, 0], [18, 4, 18], trim);
            m.part([6, 51, -6], [5, 5, 6], trim);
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
        Bogged if shorn => {}
        Bogged => {
            m.part([-3, 54, 0], [12, 4, 17], cloth);
            m.part([6, 53, -3], [5, 7, 11], trim);
            for (x, y, z, cap) in [(-5, 57, 3, 0xc64b32), (5, 57, -3, 0xd58b49)] {
                m.part([x, y - 3, z], [2, 5, 2], 0xfce3af);
                m.part([x, y, z], [8, 2, 7], cap);
                m.part([x, y + 1, z], [5, 2, 4], cap);
            }
        }
        _ => unreachable!(),
    }
    if !husk {
        archer::head(m, head);
    }
}
