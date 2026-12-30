//! Keep both horns, ears and beard on the same hinge as the skull. A
//! recovered horn stays absent while the other one can still break off.
use super::*;

pub(super) fn goat(m: &mut Model) {
    let unit = if m.small { 1. / 64. } else { 1. / 32. };
    m.unit = [unit; 3];
    let fleece = 0xf1eee7;
    let shadow = 0xd2c9bd;
    let white = 0xfff9ee;
    let nose = 0xb9aea3;
    let horn = 0x646062;
    let hoof = 0x433836;
    let body = Joint(joints::GOAT.id(0), [0, 20, 0]);
    let head = Joint(joints::GOAT.id(1), [0, 28, -12]);
    m.part(body, [0, 21, 1], [21, 17, 31], fleece);
    m.part(body, [0, 18, 2], [17, 15, 29], shadow);
    m.part(body, [0, 29, -4], [17, 4, 19], white);
    m.part(body, [0, 25, -12], [15, 13, 11], fleece);
    m.part(body, [0, 27, 18], [6, 6, 5], white);
    // Piece the long guard hair into an irregular skirt over the legs.
    for (z, y, h) in [(-10, 14, 8), (-4, 13, 8), (3, 14, 7), (10, 13, 10)] {
        m.pair(body, [9, y, z], [4, h, 6], fleece);
    }
    for (i, z) in [-10, 12].into_iter().enumerate() {
        for (j, x) in [-6, 6].into_iter().enumerate() {
            let leg = Joint(joints::GOAT.id(2 + (2 * i + j) as u8), [x, 16, z]);
            m.part(leg, [x, 12, z], [6, 10, 7], fleece);
            m.part(leg, [x, 6, z], [4, 7, 4], shadow);
            m.part(leg, [x, 2, z - 1], [5, 4, 6], hoof);
        }
    }
    let w = if m.small { 17 } else { 15 };
    m.part(head, [0, 32, -17], [w, 13, 13], white);
    m.part(head, [0, 27, -25], [12, 10, 8], fleece);
    m.part(head, [0, 25, -29], [10, 5, 2], nose);
    m.pair(head, [3, 25, -30], [2, 2, 1], hoof);
    m.pair(head, [5, 34, -24], [4, 3, 1], 0xb0a594);
    m.pair(head, [5, 34, -25], [3, 1, 1], COAL);
    m.pair(head, [w / 2, 34, -21], [2, 2, 3], hoof);
    m.pair(head, [w / 2 + 3, 33, -15], [7, 4, 4], shadow);
    m.pair(head, [w / 2 + 3, 33, -17], [5, 2, 1], 0xd69283);
    if !m.small {
        m.imported(head, crate::avatars::rig::imported::GOAT_BEARD);
    }
    for (s, missing) in [(-1, 2), (1, 1)] {
        if m.skin == missing || m.skin == 3 {
            continue;
        }
        if m.small {
            m.part(head, [s * 5, 39, -16], [5, 4, 5], horn);
            m.part(head, [s * 5, 42, -15], [3, 3, 4], hoof);
        } else {
            // Sink the horn root a quarter unit into the skull. Without
            // the inset both outside faces share the exact ±7.5 plane.
            let root = m.vertices.len();
            m.part(head, [s * 5, 39, -16], [5, 6, 6], horn);
            for vertex in &mut m.vertices[root..] {
                vertex.pos[0] -= f32::from(s) * unit * 0.25;
            }
            m.part(head, [s * 6, 43, -14], [4, 5, 5], 0x757173);
            m.part(head, [s * 7, 46, -11], [3, 4, 5], hoof);
            m.part(head, [s * 7, 47, -8], [2, 2, 3], COAL);
        }
    }
}
