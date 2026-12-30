//! A hollow chest in sixteenths. Both terrain and moving cargo use these
//! panels. The collision shape stays closed even while the lid is moving.
use super::{Block, ColumnVertex, color, face_index, pack_tile};
use rustcraft_voxel::shape;

pub(crate) struct Panel {
    pub points: [[f32; 3]; 4],
    pub axis: usize,
    pub tile: u32,
    pub color: [f32; 3],
    pub lid: bool,
    pub shade: u8,
}

pub(crate) fn panels(block: Block, mut emit: impl FnMut(Panel)) {
    let shape = shape::at(block, [Block::Air; 4], false);
    let bounds = shape.parts()[0];
    let (lo, hi) = (bounds.min, bounds.max);
    let joined = |axis: usize, positive: bool| {
        if positive {
            hi[axis] == 16
        } else {
            lo[axis] == 0
        }
    };
    let mut inside = bounds;
    for axis in [0, 2] {
        // At a shared edge the cavity runs through to the other half.
        if lo[axis] != 0 {
            inside.min[axis] += 2;
        }
        if hi[axis] != 16 {
            inside.max[axis] -= 2;
        }
    }
    inside.min[1] = 2;
    inside.max[1] = 8;
    let mut panel =
        |min: [u8; 3], max: [u8; 3], axis: usize, positive: bool, face: Option<u32>, shade, lid| {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let order = if positive { [0, 1, 2, 3] } else { [0, 3, 2, 1] };
            let points = order.map(|i| {
                let mut p = min;
                p[axis] = if positive { max[axis] } else { min[axis] };
                if i == 1 || i == 2 {
                    p[u] = max[u];
                }
                if i >= 2 {
                    p[v] = max[v];
                }
                let mut point = p.map(f32::from);
                if lid && face.is_none() {
                    // Keep the clasp inside its cell. The outermost boundary
                    // is shared by adjacent lid instances in the shader.
                    for (c, d) in point.iter_mut().zip(block.chest_front()) {
                        if d != 0 {
                            *c = (*c).clamp(0.25, 15.75);
                        }
                    }
                }
                point
            });
            let (tile, rgb) = match face {
                Some(face) => (
                    pack_tile(crate::textures::chests::tile(block, face)),
                    color(block, axis, positive),
                ),
                None if lid => (
                    511,
                    match (block.launch_id(), min[1]) {
                        (_, 6) => [0.28, 0.26, 0.29],
                        (240, 10..) => [1., 0.9, 0.48],
                        (240, _) => [0.84, 0.56, 0.16],
                        (_, 10..) => [0.94, 0.97, 1.],
                        _ => [0.68, 0.72, 0.76],
                    },
                ),
                None => (
                    511,
                    match (block.launch_id(), axis) {
                        (240, 1) => [0.035, 0.048, 0.08],
                        (240, _) => [0.075, 0.14, 0.16],
                        (241, 1) => [0.14, 0.12, 0.12],
                        (241, _) if block.variant() % 4 >= 2 => [0.11, 0.26, 0.22],
                        (241, _) => [0.35, 0.20, 0.14],
                        (_, 1) => [0.12, 0.08, 0.065],
                        _ => [0.28, 0.17, 0.11],
                    },
                ),
            };
            emit(Panel {
                points,
                axis,
                tile,
                color: rgb,
                lid,
                shade,
            });
        };

    panel(lo, hi, 1, false, Some(2), 0, false);
    let (mut a, mut b) = (inside.min, inside.max);
    b[1] = a[1];
    panel(a, b, 1, true, None, 3, false);
    for axis in [0, 2] {
        for positive in [false, true] {
            if joined(axis, positive) {
                continue;
            }
            let edge = if positive {
                inside.max[axis]
            } else {
                inside.min[axis]
            };
            (a, b) = (inside.min, inside.max);
            a[axis] = edge;
            b[axis] = edge;
            panel(a, b, axis, !positive, None, 2, false);

            // Only the strips running along X include their corners.
            (a, b) = (lo, hi);
            b[1] = 8;
            if axis == 0 {
                a[2] = inside.min[2];
                b[2] = inside.max[2];
            }
            if positive {
                a[axis] = edge;
            } else {
                b[axis] = edge;
            }
            panel(a, b, 1, true, Some(1), 1, false);
        }
    }
    // Keep all moving panels last for the cached vehicle mesh.
    for lid in [false, true] {
        let (mut a, mut b) = (lo, hi);
        if lid {
            a[1] = 8;
        } else {
            b[1] = 8;
        }
        for axis in [0, 2] {
            for positive in [false, true] {
                if joined(axis, positive) {
                    continue;
                }
                let face = face_index(block, axis, positive);
                panel(
                    a,
                    b,
                    axis,
                    positive,
                    Some(if !lid && face == 0 { 3 } else { face }),
                    0,
                    lid,
                );
            }
        }
        if lid {
            panel(a, b, 1, true, Some(1), 0, true);
            panel(a, b, 1, false, Some(1), 3, true);

            // A shared catch spans the join on a double chest. The tip
            // projects over the body's keeper but rotates with the lid.
            let normal = block.chest_front();
            let front = if normal[0] != 0 { 0 } else { 2 };
            let across = 2 - front;
            let forward = normal[front] > 0;
            a[front] = if forward { 15 } else { 0 };
            b[front] = a[front] + 1;
            (a[across], b[across]) = match (lo[across], hi[across]) {
                (0, _) => (0, 1),
                (_, 16) => (15, 16),
                _ => (7, 9),
            };
            a[1] = 6;
            b[1] = 11;
            panel(a, b, 1, false, None, 2, true);
            panel(a, b, 1, true, None, 0, true);
            for side in [false, true] {
                if !joined(across, side) {
                    panel(a, b, across, side, None, 2, true);
                }
            }
            for (lower, upper) in [(6, 7), (7, 10), (10, 11)] {
                a[1] = lower;
                b[1] = upper;
                panel(a, b, front, forward, None, 0, true);
            }
        }
    }
}

pub(super) fn append(mesh: &mut Vec<ColumnVertex>, base: [i32; 3], block: Block, light: u8) {
    panels(block, |panel| {
        for point in panel.points {
            let pos = std::array::from_fn(|i| base[i] as f32 + point[i] / 16.);
            let mut vertex = ColumnVertex::new(pos, panel.color, panel.tile, light, panel.shade);
            if panel.lid {
                vertex.material |= 1 << 15;
            } // voxel.wgsl column
            mesh.push(vertex);
        }
    });
}

#[test]
fn chest_shells_have_no_partition_through_a_double_inventory() {
    for block in Block::ALL.iter().copied().filter(|b| b.is_chest()) {
        let mut lid = 0;
        let mut catch = 0;
        let partner = block.chest_partner([0; 3]);
        panels(block, |panel| {
            if panel.lid && panel.tile == 511 {
                catch += 1;
                let axis = if block.chest_front()[0] != 0 { 0 } else { 2 };
                assert!(
                    panel
                        .points
                        .iter()
                        .all(|p| (6.0..=11.).contains(&p[1]) && (p[axis] - 8.).abs() < 8.)
                );
            } else if panel.lid {
                lid += 1;
                assert!(panel.points.iter().all(|p| (8.0..=14.).contains(&p[1])));
            }
            if let Some((delta, _)) = partner {
                let axis = if delta[0] == 0 { 2 } else { 0 };
                let seam = if delta[axis] > 0 { 16. } else { 0. };
                assert!(!panel.points.iter().all(|p| p[axis] == seam));
            }
        });
        assert_eq!(lid, if partner.is_some() { 5 } else { 6 });
        assert_eq!(catch, if partner.is_some() { 6 } else { 7 });
    }
}
