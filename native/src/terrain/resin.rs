//! Vines, resin, sculk veins and clinging flames use two-sided faces so
//! each cutout mirrors its front through a glass support.
use super::{Block, ColumnVertex, color, face_tile};

pub(super) fn append(mesh: &mut Vec<ColumnVertex>, base: [i32; 3], block: Block, light: u8) {
    let mut faces = block.vine_faces() | block.resin_faces();
    // Sculk stores its mask in a different order, starting at the floor.
    for d in block.sculk_faces() {
        let i = Block::FACE_OFFSETS
            .iter()
            .position(|&offset| offset == d)
            .unwrap();
        faces |= 1 << i;
    }
    append_faces(mesh, base, block, light, faces);
}

/// Legacy vines have no saved backing. Follow adjacent walls when
/// available. A free curtain folds along its spine so it still reads
/// from the side, without a second layer crossing through the middle.
pub(super) fn hanging(
    mesh: &mut Vec<ColumnVertex>,
    base: [i32; 3],
    light: u8,
    neighbor: impl Fn([i32; 3]) -> Block,
) {
    let mut faces = 0;
    for (i, d) in Block::FACE_OFFSETS.into_iter().enumerate() {
        if d[1] == 0 && rustcraft_voxel::shape::full_face(neighbor(d), d) {
            faces |= 1 << i;
        }
    }
    let block = Block::Vines;
    if faces != 0 {
        append_faces(mesh, base, block, light, faces);
        return;
    }
    let tile = face_tile(block, 0);
    for (x, z) in [(0., 7.), (16., 7.)] {
        let tint = color(block, 2, x > 0.);
        let quad = [[x, 0., z], [8., 0., 9.], [8., 16., 9.], [x, 16., z]];
        for point in quad.into_iter().chain(quad.into_iter().rev()) {
            let p = std::array::from_fn(|i| base[i] as f32 + point[i] / 16.);
            mesh.push(ColumnVertex::new(p, tint, tile, light, 0));
        }
    }
}

#[test]
fn hanging_vines_use_walls_but_never_a_floor() {
    let mut mesh = Vec::new();
    hanging(&mut mesh, [0; 3], 15, |d| {
        if d[0] == 1 || d[1] < 0 {
            Block::Stone
        } else {
            Block::Air
        }
    });
    assert_eq!(mesh.len(), 8);
    assert!(mesh.iter().all(|v| v.position()[0] == 63. / 64.));
    mesh.clear();
    hanging(&mut mesh, [0; 3], 15, |_| Block::Air);
    assert_eq!(mesh.len(), 16);
    assert!(mesh.iter().all(|v| (0.25..0.75).contains(&v.position()[2])));
}

/// A grounded fire leans in over the fuel. Each side has its own
/// phase in the shader, so the orange silhouettes can separate.
pub(super) fn blaze(mesh: &mut Vec<ColumnVertex>, base: [i32; 3], block: Block, light: u8) {
    let tile = face_tile(block, 0);
    let base = base.map(|v| v as f32);
    // The four sides surround two hotter, tilted tongues. The latter
    // overlap in plan, keeping the hearth full when seen from above.
    for (axis, other) in [(0, 2), (2, 0)] {
        for (positive, inner) in [(false, false), (true, false), (axis == 0, true)] {
            let tint = color(block, axis, positive);
            let corners = if inner {
                [[2., 0.], [14., 0.], [13., 16.], [3., 16.]]
            } else {
                [[0., 0.], [16., 0.], [15., 16.], [1., 16.]]
            };
            for [across, up] in corners.into_iter().chain(corners.into_iter().rev()) {
                let inset = match (inner, up == 0.) {
                    (true, true) => 4.,
                    (true, false) => 12.,
                    (false, true) => 1.,
                    (false, false) => 4.,
                };
                let mut point = base;
                point[axis] += if positive { 16. - inset } else { inset } / 16.;
                point[other] += across / 16.;
                point[1] += up / 16.;
                mesh.push(ColumnVertex::new(point, tint, tile, light, 0));
            }
        }
    }
}

#[test]
fn every_grounded_fire_has_a_tilted_center_and_a_complete_foot() {
    for block in [Block::Fire, Block::Fire15, Block::SoulFire] {
        let mut mesh = Vec::new();
        blaze(&mut mesh, [-1, 5, 4], block, block.emission());
        assert_eq!(mesh.len(), 48);
        let mut crossings = [0; 2];
        for face in mesh.as_chunks::<8>().0 {
            let mut bounds = [[16., 0.]; 2];
            for j in 0..4 {
                assert_eq!(face[j].position(), face[7 - j].position());
                let [x, y, z] = face[j].position();
                assert!(y == 5. || y == 6.);
                for (axis, u) in [(x + 1.) * 16., (z - 4.) * 16.].into_iter().enumerate() {
                    assert!((0.0..=16.).contains(&u));
                    let [lo, hi]: [f32; 2] = bounds[axis];
                    bounds[axis] = [lo.min(u), hi.max(u)];
                }
            }
            for (axis, [lo, hi]) in bounds.into_iter().enumerate() {
                if lo == 4. && hi == 12. {
                    crossings[axis] += 1;
                }
            }
        }
        assert_eq!(crossings, [1, 1]);
    }
}

/// A suspended flame follows each flammable face, including the underside of a ceiling.
pub(super) fn flame(
    mesh: &mut Vec<ColumnVertex>,
    base: [i32; 3],
    block: Block,
    light: u8,
    neighbor: impl Fn([i32; 3]) -> Block,
) -> bool {
    let faces = rustcraft_voxel::shape::fire_faces(neighbor);
    if faces == 0 {
        return false;
    }
    append_faces(mesh, base, block, light, faces);
    true
}

fn append_faces(mesh: &mut Vec<ColumnVertex>, base: [i32; 3], block: Block, light: u8, faces: u8) {
    let tile = face_tile(block, 0);
    for (i, offset) in Block::FACE_OFFSETS.into_iter().enumerate() {
        if faces & (1 << i) == 0 {
            continue;
        }
        let axis = i / 2;
        let positive = offset[axis] > 0;
        let tint = color(block, axis, !positive);
        // Inside the one-texel picking layer, away from the support plane.
        let plane = if positive { 63. / 64. } else { 1. / 64. };
        let panel = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
        for [u, v] in panel.into_iter().chain(panel.into_iter().rev()) {
            let mut p = base.map(|c| c as f32);
            p[axis] += plane;
            p[(axis + 1) % 3] += u;
            p[(axis + 2) % 3] += v;
            mesh.push(ColumnVertex::new(p, tint, tile, light, 0));
        }
    }
}

#[test]
fn pale_resin_keeps_every_mask_and_water_state_on_the_selected_faces() {
    use super::{ChunkPos, mesh_column};
    use rustcraft_voxel::{Generator, World};
    let mut world = World::with_generator(64, Generator::End);
    let pos = ChunkPos::at(-517, 516);
    use crate::textures::pale::RESIN;
    for wet in [false, true] {
        for mask in 1..64u8 {
            let b = Block::resin_clump(mask, wet);
            world.set(-517, 110, 516, b);
            let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
            let mut seen = [0; 6];
            let mut water = 0;
            for panel in mesh.as_chunks::<4>().0 {
                if panel.iter().any(|v| v.position()[1] < 110.) {
                    continue;
                }
                if panel[0].translucent() {
                    water += 1;
                    continue;
                }
                let m = panel[0].material;
                assert_eq!(u32::from(m & 511 | m >> 3 & 3584), RESIN);
                let (i, _) = Block::RESIN_SUPPORTS
                    .into_iter()
                    .enumerate()
                    .find(|(i, d)| {
                        let axis = *i / 2;
                        let plane = [-517., 110., 516.][axis]
                            + if d[axis] < 0 { 1. / 64. } else { 63. / 64. };
                        panel.iter().all(|v| v.position()[axis] == plane)
                    })
                    .unwrap();
                seen[i] += 1;
            }
            assert_eq!(
                seen,
                std::array::from_fn(|i| 2 * ((mask >> i) & 1)),
                "{b:?}"
            );
            assert_eq!(water, if wet { 6 } else { 0 }, "{b:?}");
        }
    }
}

#[test]
fn vine_faces_mesh_both_sides_of_the_selected_backings() {
    use super::{ChunkPos, mesh_column};
    use rustcraft_voxel::{Generator, World};
    let mut world = World::with_generator(64, Generator::End);
    let pos = ChunkPos::at(-517, 516);
    for mask in 1..64 {
        let Some(b) = Block::vine(mask) else { continue };
        world.set(-517, 110, 516, b);
        let (mesh, _) = mesh_column(pos, world.column(pos), [None; 8]);
        let mut panels = mesh
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|quad| quad.iter().all(|v| v.position()[1] >= 110.));
        for (i, d) in Block::FACE_OFFSETS.into_iter().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            let axis = i / 2;
            let plane = [-517., 110., 516.][axis] + if d[axis] < 0 { 1. / 64. } else { 63. / 64. };
            for _ in 0..2 {
                let quad = panels.next().unwrap();
                assert!(quad.iter().all(|v| v.position()[axis] == plane));
                assert_eq!(quad[0].material & 511, face_tile(Block::Vines, 0) as u16);
            }
        }
        assert!(panels.next().is_none());
    }
}

#[test]
fn fire_follows_adjacent_fuel_and_remains_grounded_on_a_full_floor() {
    for age in [0, 8, 15] {
        let b = Block::fire(age).unwrap();
        for mask in 0u8..64 {
            let mut mesh = Vec::new();
            let attached = flame(&mut mesh, [0; 3], b, 15, |face| {
                let i = Block::FACE_OFFSETS.iter().position(|&d| d == face).unwrap();
                if mask & (1 << i) != 0 {
                    Block::Planks
                } else {
                    Block::Air
                }
            });
            let expected = if mask & 4 == 0 { mask } else { 0 };
            assert_eq!(attached, expected != 0);
            assert_eq!(mesh.len(), expected.count_ones() as usize * 8);
        }
        let mut mesh = Vec::new();
        assert!(!flame(&mut mesh, [0; 3], b, 15, |d| {
            if d == [0, -1, 0] {
                Block::Stone
            } else {
                Block::Planks
            }
        }));
        assert!(mesh.is_empty());
    }
}
