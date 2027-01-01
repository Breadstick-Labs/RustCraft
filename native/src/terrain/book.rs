//! Fold a pair of bound page stacks about the spine. The rest pose is
//! wholly inside one cell so the column shader can recover its pivot
//! without a block-entity list. The book never enters the picking shape.
use super::ColumnVertex;

// For sprite quads in the static mesh the two AO bits select the moving
// part. The high material bit marks the right half, including its hinge.
const BINDING: u8 = 0;
const SPINE: u8 = 1;
const PRINT: u8 = 2;
const LEAF: u8 = 3;

pub(super) fn append(mesh: &mut Vec<ColumnVertex>, base: [i32; 3], light: u8) {
    let mut panel = |points: [[f32; 3]; 4], color, right, part| {
        for offset in points {
            let point = std::array::from_fn(|i| base[i] as f32 + offset[i] / 16.);
            let mut vertex = ColumnVertex::new(point, color, 480, light, part);
            if right {
                vertex.material |= 1 << 15;
            }
            mesh.push(vertex);
        }
    };
    for right in [false, true] {
        let side: f32 = if right { 1. } else { -1. };
        // A dark hide covering comes just past the pale paper edges.
        for (radius, depth, lo, hi, ink) in [
            (5.75, 4., 13., 13.5, [0.47, 0.15, 0.075]),
            (5., 3.5, 13.5, 14.45, [0.88, 0.70, 0.37]),
        ] {
            let x = 8. + side * radius;
            let a = [x.min(8.), lo, 8. - depth];
            let b = [x.max(8.), hi, 8. + depth];
            for axis in 0..3 {
                for high in [false, true] {
                    if axis == 0 && high != right || axis == 1 && !high && lo > 13. {
                        continue;
                    }
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let corners = if high { [0, 1, 2, 3] } else { [0, 3, 2, 1] };
                    let points = corners.map(|i| {
                        let mut point = a;
                        if high {
                            point[axis] = b[axis];
                        }
                        if i == 1 || i == 2 {
                            point[u] = b[u];
                        }
                        if i >= 2 {
                            point[v] = b[v];
                        }
                        point
                    });
                    let part = if axis == 1 && high && lo > 13. {
                        PRINT
                    } else {
                        BINDING
                    };
                    panel(points, ink, right, part);
                }
            }
        }
    }
    // A leather spine closes the underside even when the reader is
    // far enough away for the two boards to meet.
    let profile = [[7.44, 12.94], [8.56, 12.94], [8.56, 14.44], [7.44, 14.44]];
    let hide = [0.41, 0.13, 0.065];
    for (i, &[x, y]) in profile.iter().enumerate() {
        let [a, b] = profile[(i + 1) % 4];
        panel(
            [[x, y, 4.], [a, b, 4.], [a, b, 12.], [x, y, 12.]],
            hide,
            false,
            SPINE,
        );
    }
    for z in [4., 12.] {
        let mut cap = profile.map(|[x, y]| [x, y, z]);
        if z < 8. {
            cap.reverse();
        }
        panel(cap, [0.88, 0.53, 0.12], false, SPINE);
    }
    // The loose leaf is visible from either side during a page turn.
    let leaf = [
        [8., 14.55, 4.5],
        [8., 14.55, 11.5],
        [13., 14.55, 11.5],
        [13., 14.55, 4.5],
    ];
    panel(leaf, [1.; 3], true, LEAF);
    let mut verso = leaf;
    verso.reverse();
    panel(verso, [1.; 3], true, LEAF);
    // A gilt headband and ribbon hide the join between the covers.
    for (y, z, color) in [
        (14.7, 11.6, [0.83, 0.49, 0.12]),
        (14.8, 13.1, [0.75, 0.09, 0.09]),
    ] {
        let near = if z > 12. { 10. } else { 4.4 };
        let ribbon = [[7.69, y, near], [7.69, y, z], [8.31, y, z], [8.31, y, near]];
        panel(ribbon, color, false, SPINE);
    }
}

#[test]
fn both_covers_share_one_anchor_and_the_leaf_is_two_sided() {
    let mut mesh = Vec::new();
    for base in [[-32, -46, -1], [16, 255, 8], [3, 319, 9]] {
        mesh.clear();
        append(&mut mesh, base, 0xa7);
        let mut moving = 0;
        let mut sides = [0; 2];
        for q in mesh.as_chunks::<4>().0 {
            for point in q {
                assert_eq!(point.position().map(|x| x.floor() as i32), base);
                assert_eq!(point.color_light[3], 0xa7);
                assert_eq!(point.material & 511, 480);
            }
            let part = (q[0].material >> 10) & 3;
            moving += usize::from(part == u16::from(LEAF));
            if part == u16::from(PRINT) {
                sides[usize::from(q[0].material >> 15)] += 1;
            }
        }
        assert_eq!((moving, sides), (2, [1, 1]));
    }
}
