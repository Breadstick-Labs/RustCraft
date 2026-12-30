//! An aperture has no side walls. Keep the ordinary portal cells for
//! travel and picking, including across a loaded column boundary.
use super::{Block, ColumnVertex, color, face_tile};

pub(super) fn append(
    out: &mut Vec<ColumnVertex>,
    base: [i32; 3],
    block: Block,
    light: u8,
    read: impl Fn(i32, i32) -> Block,
) {
    let end = block == Block::EndPortal;
    let (axis, depth) = if end {
        // Set the pool one texel below the socket rim.
        (
            1,
            f32::from(rustcraft_voxel::shape::END_FRAME_HEIGHT - 1) / 16.,
        )
    } else {
        // A portal is two cells wide. A jamb tells us the axis while
        // the adjoining column with the second cell is still loading.
        let alignment = |x, z| {
            [read(x, z), read(-x, -z)]
                .map(|b| match b {
                    Block::NetherPortal => 2,
                    Block::Obsidian => 1,
                    _ => 0,
                })
                .into_iter()
                .max()
                .unwrap()
        };
        (
            if alignment(0, 1) > alignment(1, 0) {
                0
            } else {
                2
            },
            0.5,
        )
    };
    let rect = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
    for positive in [true, false] {
        let tile = face_tile(block, super::face_index(block, axis, positive));
        let tint = color(block, axis, positive);
        for i in 0..4 {
            let [u, v] = rect[if positive { i } else { 3 - i }];
            let mut point = base.map(|x| x as f32);
            point[axis] += depth;
            point[(axis + 1) % 3] += u;
            point[(axis + 2) % 3] += v;
            out.push(ColumnVertex::new(point, tint, tile, light, 0));
        }
    }
}

#[test]
fn open_portals_meet_across_columns_and_keep_the_floor_visible() {
    use super::{ChunkPos, mesh_column};
    use glam::Vec3;
    use rustcraft_voxel::{Block::*, Generator, World};
    for (block, axis, offset) in [
        (NetherPortal, 0, 0.5),
        (NetherPortal, 2, 0.5),
        (EndPortal, 1, 0.75),
    ] {
        let mut w = World::with_generator(25, Generator::End);
        let p = ChunkPos::at(15, 15);
        let (dx, dz) = if axis == 0 { (0, 1) } else { (1, 0) };
        w.set(15, 119, 15, Stone);
        w.set(15, 120, 15, block);
        w.set(15 - dx, 120, 15 - dz, Obsidian);
        w.set(15 + dx, 120, 15 + dz, block);
        for linked in [false, true] {
            let neighbors = super::neighbors(p).map(|q| if linked { w.loaded(q) } else { None });
            let (mesh, _) = mesh_column(p, w.loaded(p).unwrap(), neighbors);
            let at = Vec3::new(15., 120., 15.);
            let mut normals = vec![];
            let mut floor = false;
            for q in mesh.as_chunks::<4>().0 {
                let [a, b, c, _] = q.map(|v| Vec3::from(v.position()) - at);
                let normal = (b - a).cross(c - a);
                if q[0].material & 511 == 4 && normal == Vec3::Y && a.y == 0. {
                    floor = true;
                }
                if (q[0].material & 511) / 3 != block.launch_id() {
                    continue;
                }
                for v in q {
                    assert_eq!(v.translucent(), block == NetherPortal);
                    assert_eq!((Vec3::from(v.position()) - at)[axis], offset);
                }
                normals.push(normal[axis]);
            }
            assert!(floor);
            assert_eq!(normals, [1., -1.], "{block:?} axis {axis}");
        }
    }
}
