//! Aquatic cutouts and clustered tubes. Water surfaces and their hidden
//! interfaces are emitted by the regular waterlogged pass.
use super::{ColumnVertex, color, face_tile, pack_tile};
use crate::textures::ocean;
use rustcraft_voxel::Block;

pub(super) fn append(mesh: &mut Vec<ColumnVertex>, base: [i32; 3], block: Block, light: u8) {
    let tint = color(block, 1, true);
    let mut push = |corners: [[f32; 3]; 4], tile: u32| {
        for offset in corners {
            let point = std::array::from_fn(|i| base[i] as f32 + offset[i] / 16.);
            mesh.push(ColumnVertex::new(point, tint, tile, light, 0));
        }
    };
    if let Some(count) = block.pickle_count() {
        // Lower X/Z and body height. Leave a texel for the live cap.
        let colony: &[[u8; 3]] = match count {
            1 => &[[6, 6, 5]],
            2 => &[[3, 3, 5], [9, 9, 4]],
            3 => &[[2, 2, 5], [10, 2, 3], [6, 10, 4]],
            _ => &[[2, 2, 6], [10, 2, 4], [2, 10, 3], [10, 10, 5]],
        };
        for &[x, z, h] in colony {
            for tip in [false, true] {
                if tip && !block.is_waterlogged() {
                    continue;
                }
                let min = if tip { [x + 1, h, z + 1] } else { [x, 0, z] };
                let max = if tip {
                    [x + 3, h + 1, z + 3]
                } else {
                    [x + 4, h, z + 4]
                };
                for axis in 0..3 {
                    for high in [false, true] {
                        if tip && axis == 1 && !high {
                            continue;
                        }
                        let face = if axis == 1 {
                            if high { 1 } else { 2 }
                        } else {
                            0
                        };
                        let tile = if tip {
                            ocean::FIRST + ocean::SIPHON
                        } else {
                            ocean::pickle(h, count == 2, face)
                        };
                        let mut corners = [[0.; 3]; 4];
                        for (i, p) in corners.iter_mut().enumerate() {
                            let mut point = min;
                            if high {
                                point[axis] = max[axis];
                            }
                            let u = (axis + 1) % 3;
                            let v = (axis + 2) % 3;
                            if matches!(i, 1 | 2) {
                                point[u] = max[u];
                            }
                            if i >= 2 {
                                point[v] = max[v];
                            }
                            *p = point.map(f32::from);
                        }
                        if !high {
                            corners.reverse();
                        }
                        push(corners, pack_tile(tile));
                    }
                }
            }
        }
        return;
    }
    let tile = face_tile(block, 0);
    let mut panel = |mut corners: [[f32; 3]; 4]| {
        push(corners, tile);
        corners.reverse();
        push(corners, tile);
    };
    if let Some(mask) = block.lichen_faces() {
        for (i, normal) in Block::LICHEN_FACES.into_iter().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            let axis = normal.iter().position(|&n| n != 0).unwrap();
            // One eighth of a texel off the support. Keep the displacement
            // representable even at large world X/Z coordinates.
            let lo = base[axis] as f32;
            let hi = lo + 1.;
            let depth = if normal[axis] < 0 {
                0.125_f32.max((lo.next_up() - lo) * 16.)
            } else {
                15.875_f32.min((hi.next_down() - lo) * 16.)
            };
            panel(std::array::from_fn(|j| {
                let mut p = [0.; 3];
                p[axis] = depth;
                if matches!(j, 1 | 2) {
                    p[(axis + 1) % 3] = 16.;
                }
                if j >= 2 {
                    p[(axis + 2) % 3] = 16.;
                }
                p
            }));
        }
    } else {
        let (margin, top) = match block {
            Block::Seagrass => (2., 12.),
            Block::TallSeagrass => (2., 16.),
            Block::TallSeagrassUpper => (2., 14.),
            Block::KelpPlant => (0., 16.),
            _ => (0., 9.),
        };
        let end = 16. - margin;
        for (a, b) in [(margin, end), (end, margin)] {
            panel([
                [a, 0., margin],
                [b, 0., end],
                [b, top, end],
                [a, top, margin],
            ]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{column_quads, mesh_column};
    use rustcraft_voxel::{ChunkPos, Generator, World, shape};

    fn slot(v: &ColumnVertex) -> Option<u32> {
        ocean::index(u32::from((v.material & 511) | ((v.material >> 3) & 3584)))
    }

    #[test]
    fn ocean_pose_geometry_stays_inside_selection_and_retains_each_face() {
        let origin = [-17, 68, 31];
        let mut mesh = Vec::new();
        let mut total = 0;
        for &b in Block::ALL.iter().filter(|b| b.is_aquatic_plant()) {
            mesh.clear();
            append(&mut mesh, origin, b, 7);
            total += 1;
            let shape = shape::at(b, [Block::Air; 4], false);
            let local =
                |v: &ColumnVertex, axis: usize| 16. * (v.position()[axis] - origin[axis] as f32);
            for v in &mesh {
                assert!(slot(v).is_some() && !v.translucent(), "{b:?}");
                assert!(
                    shape.parts().iter().any(|part| (0..3).all(|axis| {
                        (f32::from(part.min[axis])..=f32::from(part.max[axis]))
                            .contains(&local(v, axis))
                    })),
                    "{b:?} {:?}",
                    v.position()
                );
            }
            if let Some(mask) = b.lichen_faces() {
                let mut sides = 0;
                for pair in mesh.as_chunks::<8>().0 {
                    let side = Block::LICHEN_FACES
                        .iter()
                        .position(|n| {
                            let axis = n.iter().position(|&v| v != 0).unwrap();
                            let d = if n[axis] > 0 { 15.875 } else { 0.125 };
                            pair.iter().all(|v| local(v, axis) == d)
                        })
                        .unwrap();
                    sides |= 1 << side;
                }
                assert_eq!(mesh.len(), mask.count_ones() as usize * 8);
                assert_eq!(sides, mask);
            } else if let Some(count) = b.pickle_count() {
                let cap = if b.is_waterlogged() { 20 } else { 0 };
                assert_eq!(mesh.len(), count as usize * (24 + cap));
                assert_eq!(
                    mesh.iter()
                        .filter(|v| slot(v) == Some(ocean::SIPHON))
                        .count(),
                    count as usize * cap
                );
            } else {
                assert_eq!(mesh.len(), 16);
            }
        }
        assert_eq!(total, 164);
    }

    #[test]
    fn ocean_materials_keep_water_and_light_separate_on_a_column_edge() {
        let mut world = World::with_generator(24, Generator::End);
        let pos = ChunkPos::at(-17, 31);
        for b in [
            Block::GlowLichen,
            Block::WetGlowLichen63,
            Block::Kelp,
            Block::KelpPlant,
            Block::Seagrass,
            Block::TallSeagrass,
            Block::TallSeagrassUpper,
            Block::SeaPickle4,
            Block::WetSeaPickle,
            Block::WetSeaPickle2,
            Block::WetSeaPickle3,
            Block::WetSeaPickle4,
        ] {
            world.set(-17, 120, 31, b);
            let column = world.column(pos);
            let (mesh, _) = mesh_column(pos, column, [None; 8]);
            let selected = mesh
                .iter()
                .filter(|v| slot(v).is_some())
                .collect::<Vec<_>>();
            assert!(!selected.is_empty(), "{b:?}");
            assert!(
                selected
                    .iter()
                    .all(|v| v.color_light[3] & 15 == b.emission()),
                "{b:?}"
            );
            let water = mesh
                .iter()
                .filter(|v| v.translucent() && v.position()[1] >= 120.)
                .count();
            assert_eq!(water, if b.is_waterlogged() { 24 } else { 0 }, "{b:?}");
            let (quads, _) = column_quads(pos, column, [None; 8]);
            assert_eq!(quads.len() * 4, mesh.len());
        }
    }
}
