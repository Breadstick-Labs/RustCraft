//! Floor fans open from a common ridge. Wall fans grow out of their
//! backing face. All the leaves sit inside the cell's water skin.
use super::{ColumnVertex, color, face_tile};
use rustcraft_voxel::Block;

// A 1/256 inset can round onto a cell boundary in world space. The wall
// texture then wraps from its root to its tip. Keep the nearest interior
// coordinate whenever the cell contains a representable one.
fn inset(base: i32, offset: i32) -> f32 {
    let start = base as f32;
    let end = start + 1.;
    let point = start + offset as f32 / 256.;
    if point == start && point.next_up() < end {
        point.next_up()
    } else if point == end && point.next_down() > start {
        point.next_down()
    } else {
        point
    }
}

pub(super) fn fan(mesh: &mut Vec<ColumnVertex>, base: [i32; 3], b: Block, light: u8) {
    let tile = face_tile(b, 0);
    let tint = color(b, 1, true);
    let mut blade = |out: [i32; 2], root: i32, tip: i32, low: i32, high: i32, span: i32| {
        let [dx, dz] = out;
        let point = |width, depth, y| {
            let local = [
                128 + dx * depth + dz * width,
                y,
                128 + dz * depth - dx * width,
            ];
            std::array::from_fn(|axis| inset(base[axis], local[axis]))
        };
        let corners = [
            point(-span, root, low),
            point(span, root, low),
            point(span, tip, high),
            point(-span, tip, high),
        ];
        for i in [0, 1, 2, 3, 3, 2, 1, 0] {
            mesh.push(ColumnVertex::new(corners[i], tint, tile, light, 0));
        }
    };
    match b.support().unwrap() {
        [0, -1, 0] => {
            for d in [-1, 1] {
                // The floor fan occupies the central twelve sixteenths.
                blade([0, d], 0, 96, 4, 64, 96);
                blade([d, 0], 0, 96, 6, 51, 96);
            }
        }
        [x, 0, z] => {
            let out = [-x, -z];
            // The blades share a root just inside the supporting face.
            // Their tips spread within the eleven-sixteenth selection depth.
            blade(out, -127, 48, 80, 191, 127);
            blade(out, -127, 48, 80, 103, 127);
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        terrain::{column_quads, mesh_column},
        textures::reef::selector,
    };
    use rustcraft_voxel::{ChunkPos, Generator, World};

    fn material(v: ColumnVertex) -> u32 {
        let key = v.material;
        u32::from((key & 511) | ((key >> 3) & 1536))
    }

    #[test]
    fn reef_fan_tips_are_inside_the_selectable_shape() {
        let mut mesh = Vec::new();
        let mut count = 0;
        let base = [-35, 63, 96];
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == 217) {
            let bounds = rustcraft_voxel::shape::at(b, [Block::Air; 4], false)
                .bounds()
                .unwrap();
            mesh.clear();
            fan(&mut mesh, base, b, 15);
            for vertex in &mesh {
                for (i, value) in vertex.position().into_iter().enumerate() {
                    let local = 16. * (value - base[i] as f32);
                    let extent = f32::from(bounds.min[i])..=f32::from(bounds.max[i]);
                    assert!(extent.contains(&local), "{b:?} axis {i} at {local}");
                }
            }
            count += 1;
        }
        assert_eq!(count, 100);
    }

    #[test]
    fn reef_wall_fans_open_from_a_single_attached_edge() {
        let mut mesh = Vec::new();
        let mut count = 0;
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == 217) {
            if b.support() == Some([0, -1, 0]) {
                continue;
            }
            mesh.clear();
            fan(&mut mesh, [1, 64, -2], b, 15);
            for end in [0, 1] {
                assert_eq!(mesh[end].position(), mesh[end + 8].position(), "{b:?}");
            }
            assert!(mesh[2].position()[1] > mesh[10].position()[1]);
            count += 1;
        }
        assert_eq!(count, 80);
    }

    #[test]
    fn reef_panels_face_outward_and_avoid_coplanar_water_on_both_windings() {
        let mut total = 0;
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == 217) {
            let mut mesh = Vec::new();
            let origin = [-511, 120, 518];
            fan(&mut mesh, origin, b, 15);
            let [ax, _, az] = b.support().unwrap();
            let wall = ax != 0 || az != 0;
            assert_eq!(mesh.len(), if wall { 16 } else { 32 });
            let (panels, remainder) = mesh.as_chunks::<8>();
            assert!(remainder.is_empty());
            for panel in panels {
                for index in 0..4 {
                    assert_eq!(panel[index].position(), panel[7 - index].position());
                }
                for vertex in panel {
                    assert_eq!(material(*vertex), selector(b.coral().unwrap()));
                    assert!(!vertex.translucent());
                    for (coord, start) in vertex.position().into_iter().zip(origin) {
                        assert!(coord > start as f32 && coord < (start + 1) as f32);
                    }
                }
                if wall {
                    let depth = |v: ColumnVertex| {
                        let [x, _, z] = v.position();
                        (x - origin[0] as f32 - 0.5) * ax as f32
                            + (z - origin[2] as f32 - 0.5) * az as f32
                    };
                    assert!(depth(panel[0]) > 0.49 && depth(panel[2]) < 0.);
                }
                assert!(panel[0].position()[1] < panel[2].position()[1]);
            }
            total += 1;
        }
        assert_eq!(total, 100);
    }

    #[test]
    fn reef_panels_keep_an_inset_across_both_world_precision_boundaries() {
        let mut mesh = Vec::new();
        for x in [65_535, 65_536, 131_072, 999_999] {
            for origin in [[x, 120, -x - 1], [-x - 1, 120, x]] {
                for &b in Block::ALL.iter().filter(|b| b.launch_id() == 217) {
                    mesh.clear();
                    fan(&mut mesh, origin, b, 15);
                    for vertex in &mesh {
                        for (value, start) in vertex.position().into_iter().zip(origin) {
                            assert!(
                                value > start as f32 && value < (start + 1) as f32,
                                "{origin:?} {b:?} {value} on cell face {start}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn reef_all_states_survive_signed_world_meshing_with_exact_water_and_packed_selectors() {
        let mut w = World::with_generator(42, Generator::End);
        let pos = ChunkPos::at(-495, 515);
        let mut total = 0;
        for &b in Block::ALL.iter().filter(|b| b.coral().is_some()) {
            w.set(-495, 120, 515, b);
            let column = w.column(pos);
            let (mesh, _) = mesh_column(pos, column, [None; 8]);
            let expected = selector(b.coral().unwrap());
            let count = mesh
                .iter()
                .copied()
                .filter(|v| material(*v) == expected)
                .count();
            assert!(count >= 16, "{b:?} {count}");
            let wet = mesh
                .iter()
                .copied()
                .any(|v| v.translucent() && v.position()[1] >= 120.);
            assert_eq!(wet, b.is_waterlogged(), "{b:?}");
            let (quads, _) = column_quads(pos, column, [None; 8]);
            assert_eq!(quads.len() * 4, mesh.len());
            total += 1;
        }
        assert_eq!(total, 130);
    }
}
