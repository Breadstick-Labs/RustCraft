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
    m.taper([0, 26, 0], [0, 3, 0], [11., 2.], dusk);
    m.element(mask, 148);
    for s in [-1, 1] {
        let eye = m.vertices.len();
        m.glow([4 * s, 33, -8], [4, 3, 1], [255, 212, 106]);
        m.block([5 * s, 36, -8], [6, 2, 2], sky);
        m.element(eye, 148);
        let high = m.vertices.len();
        m.bend(
            [[-10 * s, 25, 0], [0, 22, -11 * s], [12 * s, 19, 0]],
            [6., 5., 1.],
            [cloud, sky],
            None,
        );
        m.element(high, 156);
        let low = m.vertices.len();
        m.bend(
            [[-7 * s, 16, 0], [0, 13, -8 * s], [7 * s, 9, 0]],
            [5., 4., 1.],
            [sky, cloud],
            None,
        );
        m.element(low, 158);
    }
}
