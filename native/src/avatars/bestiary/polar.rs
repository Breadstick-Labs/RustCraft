//! Stocky hindquarters support the whole forebody when the bear stands.
//! The cub has a shorter muzzle, larger ears and no warning or striking pose.
use super::*;

pub(super) fn bear(m: &mut Model) {
    let unit = if m.small { 1. / 64. } else { 1. / 32. };
    m.unit = [unit; 3];
    let fur = 0xeeeadd;
    let white = 0xfff9ec;
    let winter = 0xd9e1dc;
    let grey = 0xabbfc5;
    let slate = 0x596471;
    let ink = 0x202130;
    let body = Joint(209, [0, 24, 18]);
    let head = Joint(210, [0, 30, -24]);
    let jaw = Joint(215, head.1);
    m.part(body, [0, 27, 3], [35, 28, 46], fur);
    m.part(body, [0, 28, -15], [33, 29, 19], winter);
    m.part(body, [0, 33, -20], [30, 19, 12], fur);
    m.part(body, [0, 29, 27], [9, 8, 6], winter);
    for side in [-1, 1] {
        let x = side * 12;
        for (id, z) in [(211, 18), (213, -18)] {
            let leg = Joint(id + u8::from(side > 0), [x, 24, z]);
            m.part(
                leg,
                [x, 15, z],
                [13, 26, 14],
                if id == 211 { winter } else { fur },
            );
            m.part(leg, [x, 4, z - 2], [14, 8, 17], winter);
            m.part(leg, [x, 2, z - 3], [13, 3, 16], grey);
            for toe in [-4, 0, 4] {
                m.part(leg, [x + toe, 2, z - 11], [2, 2, 2], slate);
            }
            if m.ornate {
                m.part(
                    leg,
                    [x + 6 * side, 14, z + 1],
                    [2, 9, 9],
                    shade(winter, -12),
                );
            }
        }
    }
    let span = if m.small { 28 } else { 24 };
    let tip = if m.small { -46 } else { -50 };
    m.part(head, [0, 31, -31], [span, 20, 20], white);
    m.pair(head, [span / 2 - 2, 41, -29], [6, 7, 6], fur);
    m.pair(
        head,
        [span / 2 - 2, 41, -32],
        [4, 4, 2],
        if m.small { ROSE } else { grey },
    );
    m.pair(head, [8, 33, -41], [3, 3, 2], ink);
    m.part(head, [0, 29, (tip - 40) / 2], [13, 7, -tip - 39], winter);
    m.part(head, [0, 31, tip], [9, 5, 3], ink);
    m.part(
        jaw,
        [0, 24, (tip - 39) / 2],
        [11, 4, -tip - 38],
        shade(fur, -28),
    );
    m.part(jaw, [0, 26, (tip - 39) / 2], [10, 1, -tip - 39], WINE);
    if m.small || m.ornate {
        m.pair(head, [7, 34, -42], [1, 1, 1], SHELL);
    }
    if m.ornate {
        m.part(head, [0, 32, tip - 1], [6, 1, 2], slate);
        m.pair(head, [11, 28, -41], [4, 2, 1], winter);
        m.pair(body, [17, 29, 0], [2, 6, 17], winter);
        m.pair(body, [11, 41, 10], [8, 2, 18], white);
        m.part(body, [0, 41, -2], [12, 2, 14], white);
    }
}
