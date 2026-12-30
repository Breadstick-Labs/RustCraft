//! Air, cinder and molten rock.
use super::Model;

pub(super) fn breeze(m: &mut Model) {
    let cloud = [216, 244, 255];
    let sky = [106, 168, 218];
    let dusk = [82, 80, 159];
    let mask = m.vertices.len();
    m.block([0, 33, 0], [15, 14, 15], [46, 42, 90]);
    m.block([0, 40, 1], [17, 5, 17], dusk);
    m.block([0, 43, 4], [14, 4, 15], sky);
    m.taper([0, 44, 4], [5, 48, 13], [7., 2.], cloud);

    // Two opposing currents narrow around a floating spindle.
    m.taper([0, 26, 0], [0, 4, 0], [6., 1.5], dusk);
    m.element(mask, 148);
    for s in [-1, 1] {
        let eye = m.vertices.len();
        m.glow([4 * s, 33, -8], [4, 3, 1], [255, 212, 106]);
        m.block([5 * s, 36, -8], [6, 2, 2], sky);
        m.element(eye, 148);
        let high = m.vertices.len();
        m.bend(
            [
                [-13 * s, 26, 2 * s],
                [-2 * s, 23, -13 * s],
                [13 * s, 21, -3 * s],
            ],
            [3.8, 3., 0.85],
            [cloud, sky],
            None,
        );
        m.element(high, 156);
        let low = m.vertices.len();
        m.bend(
            [[-10 * s, 16, 0], [s, 13, -10 * s], [10 * s, 10, -2 * s]],
            [3.2, 2.6, 0.8],
            [sky, cloud],
            None,
        );
        m.taper([-6 * s, 6, 2 * s], [5 * s, 3, 5 * s], [2., 0.7], cloud);
        m.element(low, 158);
    }
}
