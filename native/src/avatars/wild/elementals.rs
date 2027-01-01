//! Air, cinder and molten rock.
use super::{Grid, Model};
use glam::Vec3;

pub(super) fn breeze(m: &mut Model) {
    let cloud = [216, 244, 255];
    let sky = [106, 168, 218];
    let dusk = [82, 80, 159];
    let mask = m.vertices.len();
    m.block([0, 33, 0], [15, 14, 15], [46, 42, 90]);
    // Let the lower rim overhang the mask. When the faces lie in
    // the same plane, the mask can show through as the head turns.
    m.block([0, 40, 0], [17, 5, 17], dusk);
    m.block([0, 43, 4], [14, 4, 15], sky);
    m.taper([0, 44, 4], [5, 48, 13], [7., 2.], cloud);

    m.element(mask, 148);
    let spine = m.vertices.len();
    m.taper([0, 26, 0], [0, 4, 0], [9., 2.], dusk);
    // The vortex has its own vertical pivot. Looking up and down at a
    // target must not pull the foot out through the wind ribbons.
    m.element(spine, 152);
    for s in [-1, 1] {
        let eye = m.vertices.len();
        m.glow([4 * s, 33, -8], [4, 3, 1], [255, 212, 106]);
        m.block([5 * s, 36, -8], [6, 2, 2], sky);
        m.element(eye, 148);
    }
    // Each current makes just under one turn. Offset the three gaps,
    // with the middle loop revolving the other way.
    for (r, y, wide, turn, joint) in [
        (14, 25, 3.75, 1, 156),
        (11, 15, 3.05, -1, 158),
        (7, 7, 2., 1, 156),
    ] {
        let start = m.vertices.len();
        let points: [Grid; 6] = [
            [turn * r / 3, y, turn * r],
            [-turn * r, y - 1, turn * r],
            [-turn * r, y - 2, -turn * r],
            [turn * r, y - 3, -turn * r],
            [turn * r, y - 4, turn * r],
            [turn * r * 2 / 3, y - 4, turn * r],
        ];
        let d = f32::from(turn);
        let normals = [(0., d), (-d, d), (-d, -d), (d, -d), (d, d), (0., d)]
            .map(|(x, z)| Vec3::new(x, 0., z));
        let widths = [
            wide * 0.65,
            wide,
            wide * 0.94,
            wide * 0.76,
            wide * 0.5,
            0.48,
        ];
        for k in 0..5 {
            // Both sides of a corner share a miter. The edges stay
            // square without thick overlapping caps as the loop tapers.
            m.section(
                [points[k], points[k + 1]],
                [widths[k], widths[k + 1]],
                Vec3::Y,
                [normals[k], normals[k + 1]],
                if k < 3 { cloud } else { sky },
            );
        }
        m.element(start, joint);
    }
}
