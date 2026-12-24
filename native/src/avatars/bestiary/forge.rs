//! The long arms swivel outside the breastplate. Rivets, ivy and fracture
//! lines share the local joint of the plate or limb they mark.
use super::*;

pub(super) fn watchman(m: &mut Model) {
    let height = m.unit[1] * 32.;
    m.unit = [1. / 32., height / 86., 1. / 32.];
    let body = Joint(202, [0; 3]);
    let head = Joint(203, [0, 62, -4]);
    let plate = 0xd8d4c5;
    let edge = 0x89867d;
    let salt = 0xede9dd;
    let ivy = 0x577743;
    let bud = 0x91ad55;
    let split = 0x514841;
    let cracks = m.skin & 3;
    m.part(body, [0, 54, -1], [36, 24, 22], plate);
    m.part(body, [0, 37, 0], [20, 11, 14], shade(plate, -18));
    m.part(body, [0, 45, -1], [36, 3, 23], shade(plate, -33));
    m.part(body, [0, 34, 0], [21, 4, 15], edge);
    m.part(head, [0, 76, -7], [16, 20, 16], plate);
    m.part(head, [0, 70, -17], [4, 8, 5], shade(plate, -20));
    m.part(head, [0, 80, -15], [16, 3, 2], edge);
    m.part(head, [0, 78, -15], [12, 2, 1], COAL);
    m.pair(head, [4, 77, -15], [2, 3, 3], RED);
    m.pair(head, [6, 77, -15], [2, 3, 2], WINE);
    for side in [-1, 1] {
        let x = 9 * side;
        let foot = Joint(if side < 0 { 204 } else { 205 }, [x, 26, 0]);
        m.part(foot, [x, 16, 0], [12, 31, 10], shade(plate, -10));
        m.part(foot, [x, 5, -1], [14, 7, 13], edge);
        m.part(foot, [x, 2, -2], [13, 4, 14], shade(plate, -29));
        m.part(foot, [x, 21, -5], [10, 6, 3], salt);
        let x = 22 * side;
        let arm = Joint(if side < 0 { 206 } else { 207 }, [x, 62, 0]);
        m.part(arm, [x, 37, 0], [8, 60, 12], plate);
        m.part(arm, [x, 63, 0], [9, 9, 13], salt);
        m.part(arm, [x, 17, 0], [9, 5, 13], edge);
        m.part(arm, [x, 11, 0], [9, 9, 14], shade(plate, -25));
        if m.ornate {
            m.part(arm, [x + 4 * side, 62, 0], [3, 5, 5], edge);
            m.part(arm, [x + 5 * side, 62, 0], [2, 3, 3], HONEY);
            m.part(arm, [x, 38, 6], [5, 24, 2], salt);
            m.part(body, [14 * side, 61, -12], [4, 3, 2], edge);
        }
        if side < 0 {
            m.part(arm, [x, 55, -6], [3, 13, 2], ivy);
            m.part(arm, [x - 2, 47, -6], [4, 5, 3], bud);
        } else if cracks >= 2 {
            m.part(arm, [x, 35, -6], [2, 12, 1], split);
            m.part(arm, [x + 2, 40, -6], [4, 2, 1], split);
        }
    }
    for (x, y, w, h, tint) in [
        (-9, 62, 3, 8, ivy),
        (-12, 57, 7, 3, bud),
        (-11, 52, 2, 9, ivy),
        (-8, 51, 5, 3, bud),
        (-14, 49, 4, 2, ivy),
        (11, 48, 3, 8, ivy),
    ] {
        m.part(body, [x, y, -12], [w, h, 2], tint);
    }
    m.part(body, [-9, 59, -13], [2, 2, 2], HONEY);
    m.part(body, [10, 56, 10], [4, 19, 2], ivy);
    m.part(body, [6, 59, 10], [5, 3, 2], bud);
    if cracks >= 1 {
        m.part(body, [5, 62, -12], [2, 8, 1], split);
        m.part(body, [3, 58, -12], [5, 2, 1], split);
        m.part(body, [1, 55, -12], [2, 5, 1], split);
    }
    if cracks >= 2 {
        m.part(head, [4, 84, -15], [2, 4, 1], split);
        m.part(head, [6, 81, -16], [4, 2, 1], split);
        m.part(body, [-6, 58, 10], [2, 16, 1], split);
        m.part(body, [-9, 53, 10], [6, 2, 1], split);
    }
    if cracks >= 3 {
        m.part(body, [-2, 52, -12], [8, 2, 1], split);
        m.part(body, [-3, 49, -12], [2, 6, 1], split);
        m.part(body, [13, 60, 10], [6, 2, 1], split);
        m.part(head, [-7, 70, -15], [2, 8, 1], split);
        m.part(head, [-4, 72, -15], [5, 2, 1], split);
    }
    if m.skin & 4 != 0 {
        // The fingers carry the stem. Keep the petals upright at the wrist.
        let flower = Joint(208, [-22, 12, -7]);
        m.part(flower, [-22, 16, -8], [2, 17, 2], ivy);
        m.part(flower, [-19, 18, -8], [5, 3, 2], bud);
        m.part(flower, [-22, 25, -8], [9, 5, 6], 0xc52b36);
        m.part(flower, [-22, 26, -10], [6, 5, 6], 0xff4850);
        m.part(flower, [-22, 29, -9], [4, 2, 4], 0x4c202a);
    }
}
