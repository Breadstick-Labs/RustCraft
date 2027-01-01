//! Legs, chitin and rooted creatures.
use super::Model;

pub(super) fn discharge(m: &mut Model) {
    let spark = [155, 235, 255];
    let blue = [65, 165, 255];
    let violet = [102, 102, 255];
    for s in [-1, 1] {
        let start = m.vertices.len();
        let a = [13 * s, 27 + 2 * s, 5 * s];
        let b = [10 * s, 30 + 2 * s, s];
        let c = [14 * s, 39 + 2 * s, -5 * s];
        let d = [13 * s, 32 + s, -9];
        for (from, to, widths, color) in [
            ([6 * s, 19, 3], a, [0.6, 1.6], blue),
            (a, b, [1.3, 0.9], spark),
            (b, c, [1.9, 0.7], blue),
            (c, [8 * s, 37 + 2 * s, -4 * s], [1.4, 0.5], spark),
            (b, d, [1., 0.7], violet),
            (d, [10 * s, 30 + s, -12], [0.8, 0.2], spark),
        ] {
            m.taper(from, to, widths, color);
            m.ignite();
        }
        m.joint(start, 91);
        let start = m.vertices.len();
        m.glow([14 * s, 33 + 2 * s, 6], [1, 2, 1], spark);
        m.glow([10 * s, 23 + s, -8], [1, 1, 1], blue);
        m.joint(start, 92);
    }
}
