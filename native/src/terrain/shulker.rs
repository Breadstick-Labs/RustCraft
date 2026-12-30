//! Each piece owns four sides, one outer cap and one recessed lining.
//! All poses share the same local UV order, even on a ceiling.
use super::{Block, ColumnVertex, color, face_tile, pack_tile};
use glam::Vec3;
use rustcraft_voxel::lighting::ColumnLight;

pub(super) fn append(
    mesh: &mut Vec<ColumnVertex>,
    base: [i32; 3],
    p: [i32; 3],
    block: Block,
    field: &ColumnLight,
) {
    let axis_of = |d: Vec3| {
        if d.x != 0. {
            0
        } else if d.y != 0. {
            1
        } else {
            2
        }
    };
    let center = Vec3::from(base.map(|v| v as f32)) + Vec3::splat(0.5);
    let up = Vec3::from(block.shulker_face().map(|v| v as f32));
    let right = if up.x == 0. { Vec3::X } else { Vec3::Z };
    let front = right.cross(up);
    // A wall lid can turn its floor-facing side into daylight. Include the
    // cell it opens into so that side doesn't rotate with the floor shadow.
    let face = block.shulker_face();
    let opening = field.sample(std::array::from_fn(|i| p[i] + face[i]));
    // The cap wraps two texels past the equator, matching the side tile.
    // Both linings meet on this plane until the lid starts to turn.
    let joint = -up * (2. / 16.);
    for lid in [false, true] {
        let outward = if lid { up } else { -up };
        let half_height = if lid { 5. / 16. } else { 3. / 16. };
        let mut panel = |u: Vec3, v: Vec3, origin: Vec3, face: u32| {
            let n = u.cross(v);
            let axis = axis_of(n);
            let tile = if face == 3 {
                pack_tile(crate::textures::shulker::LINING)
            } else {
                face_tile(block, face)
            };
            let tint = color(block, axis, n[axis] > 0.);
            let mut neighbor = p;
            neighbor[axis] += n[axis] as i32;
            let mut light = field.sample(neighbor);
            if lid {
                light = (light & 0xf0).max(opening & 0xf0) | (light & 15).max(opening & 15);
            }
            // The shader reconstructs the owning cell even at a shared edge.
            // The six bits fit in the first three unused corner shades. These
            // planar faces always use the rectangle layout in ColumnQuad.
            let direction = |d: Vec3| 2 * axis_of(d) as u8 + u8::from(d.min_element() < 0.);
            let axes = direction(u) | direction(v) << 3;
            let half_v = if face == 0 { half_height } else { 0.5 };
            for (i, (s, t)) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                .into_iter()
                .enumerate()
            {
                let pos = center + origin + u * (s * 0.5) + v * (t * half_v);
                let mut vert =
                    ColumnVertex::new(pos.to_array(), tint, tile, light, (axes >> (2 * i)) & 3);
                if lid {
                    vert.material |= 1 << 15;
                }
                mesh.push(vert);
            }
        };
        for u in [right, front, -right, -front] {
            panel(u, up, u.cross(up) * 0.5 + joint + outward * half_height, 0);
        }
        panel(
            right,
            outward.cross(right),
            outward * 0.5,
            if lid { 1 } else { 2 },
        );
        panel(right, right.cross(outward), joint, 3);
    }
}

#[test]
fn shulker_lids_recover_only_their_own_cell_at_touching_edges() {
    use rustcraft_voxel::{ChunkPos, World};
    let mut world = World::new(23);
    let field = ColumnLight::build(world.column(ChunkPos::at(-16, 15)), [None; 8]);
    let axis = |code: u16| {
        let d = [Vec3::X, Vec3::Y, Vec3::Z][usize::from((code & 7) >> 1)];
        if code & 1 != 0 { -d } else { d }
    };
    for &b in Block::ALL.iter().filter(|b| b.is_shulker_box()) {
        for base in [[-16, -50, 15], [-15, -50, 15], [-16, 318, 15]] {
            let mut mesh = vec![];
            append(&mut mesh, base, [0, base[1], 15], b, &field);
            assert_eq!(mesh.len(), 48);
            let up = Vec3::from(b.shulker_face().map(|v| v as f32));
            let origin = Vec3::from(base.map(|v| v as f32)) + Vec3::splat(0.5);
            for (index, face) in mesh.as_chunks::<4>().0.iter().enumerate() {
                if index % 6 == 5 {
                    for v in face {
                        let height = (Vec3::from(v.position()) - origin).dot(up);
                        assert_eq!(height, -2. / 16., "{b:?} lining at {base:?}");
                    }
                }
                let mut bits = 0;
                for (i, v) in face.iter().enumerate() {
                    assert_eq!(v.material & (1 << 15) != 0, index >= 6);
                    bits |= ((v.material >> 10) & 3) << (i * 2);
                }
                if index < 6 {
                    continue;
                }
                let (u, v) = (axis(bits), axis(bits >> 3));
                for (i, vertex) in face.iter().enumerate() {
                    let du = if i == 1 || i == 2 { -0.25 } else { 0.25 };
                    let dv = if i >= 2 { -0.25 } else { 0.25 };
                    let inside =
                        Vec3::from(vertex.position()) + du * u + dv * v - u.cross(v) * 0.25;
                    assert_eq!(
                        inside.floor().as_ivec3().to_array(),
                        base,
                        "{b:?} panel {index} vertex {i}"
                    );
                }
            }
        }
    }
}

#[test]
fn shulker_turn_lifts_the_dark_bottom_side_into_daylight() {
    use rustcraft_voxel::{ChunkPos, World};
    let mut world = World::new(73);
    let p = [8, 115, 8];
    let box_block = Block::ShulkerBox.shulker_pose([1, 0, 0]);
    world.set(8, 114, 8, Block::Stone);
    world.set(8, 115, 8, box_block);
    let field = ColumnLight::build(world.column(ChunkPos::at(8, 8)), [None; 8]);
    assert_eq!(field.sample([8, 114, 8]), 0);
    assert_eq!(field.sample([9, 115, 8]), 0xf0);
    let mut mesh = Vec::new();
    append(&mut mesh, p, p, box_block, &field);
    for v in &mesh[24..] {
        assert_eq!(v.color_light[3], 0xf0);
    }
}
