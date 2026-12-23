//! Trial chamber wanderers share the miner's reach and the scout's bow stance.
use super::*;
use Creature::*;

pub(super) fn draw(m: &mut Model<'_>, kind: Creature, ornate: bool) {
    let (skin, cloth, trim, eyes) = match kind {
        Husk => (0x967044, 0xd7b674, 0xffdf9a, 0xffb443),
        Stray => (0xa5c9da, 0x385574, 0x7ca2b7, 0xafffff),
        Bogged => (0x8d9b69, 0x375949, 0x83ad45, 0xdfff5c),
        _ => unreachable!("unexpected trial wanderer {kind:?}"),
    };
    let husk = kind == Husk;
    let width = if husk { 7 } else { 4 };
    for (leg, side) in [(0, -1), (1, 1)] {
        let x = 4 * side;
        let start = m.mark();
        m.part(
            [x, 10, 0],
            [width, 20, width],
            if husk { 0x614634 } else { skin },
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
        m.part([x, 28, 0], [width, 21, width], skin);
        m.part([x, 35, 0], [width + 1, 8, width + 1], cloth);
        if ornate {
            m.part([x, 23, 0], [width + 1, 4, width + 1], trim);
        }
        m.pose(start, [x, 36, 0], [74, 0, 0]);
        m.joint(start, REACH + 1 - leg);
    }
    let torso = m.mark();
    m.seam = 0.01;
    if husk {
        m.part([0, 29, 0], [14, 19, 9], cloth);
        m.part([0, 23, 0], [15, 3, 10], 0x82412b);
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
