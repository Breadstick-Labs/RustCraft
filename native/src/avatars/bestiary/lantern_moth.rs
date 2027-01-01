//! The soft collar covers the wing roots. Each outer panel rotates
//! about the flying rig's wrist, nine grid units out from its root.
use super::*;

pub(super) fn draw(m: &mut Model) {
    let face = head([0, 18, -5]);
    let lantern = tail([0, 16, 6]);
    m.part(BODY, [0, 17, 0], [13, 10, 12], 0xe3ad71);
    m.part(BODY, [0, 16, 7], [8, 7, 8], 0x704453);
    m.part(face, [0, 19, -8], [10, 9, 8], 0xf5ddb0);
    m.part(lantern, [0, 15, 13], [9, 8, 7], 0xffb438);
    m.part(lantern, [0, 14, 17], [6, 5, 3], 0xffeb83);

    for s in [-1, 1] {
        m.part(face, [s * 4, 19, -12], [3, 5, 2], COAL);
        m.part(face, [s * 4, 20, -13], [1, 2, 1], SHELL);
        let feeler = m.vertices.len();
        m.part(face, [s * 3, 24, -10], [2, 4, 2], 0x704453);
        m.part(face, [s * 5, 27, -11], [3, 4, 2], 0x704453);
        m.part(face, [s * 7, 29, -12], [2, 3, 2], 0xffb438);
        m.tilt(feeler, [s * 3, 22, -10], [-14, 0, -s * 16]);

        let root = wing([s * 6, 20, 0]);
        let wrist = Joint(108 + u8::from(s > 0), root.1);
        m.part(root, [s * 10, 20, -4], [10, 2, 18], 0x4e7890);
        m.part(wrist, [s * 21, 20, -5], [12, 2, 20], 0x376478);
        m.part(wrist, [s * 29, 20, -6], [4, 2, 14], 0x323450);
        m.part(root, [s * 10, 19, 9], [10, 2, 8], 0xb9605f);
        m.part(wrist, [s * 19, 19, 10], [8, 1, 11], 0xe98c61);
        m.part(wrist, [s * 18, 19, 16], [3, 1, 7], 0x8e3e54);
    }
}
