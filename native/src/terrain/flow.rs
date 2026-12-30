//! Carry one direction across both triangles, including at a bend.
//! The waterline dips at free edges, so the surface normal alone
//! would send ripples sideways into an empty bank.
use super::{Block, ChunkPos, ColumnVertex, WIDTH, color, face_tile, water};

// Flowing top faces have no variant, occlusion or lid. Use those four
// bits for the signed axes in voxel.wgsl without changing the quad size.
const EAST: u16 = 1 << 9;
const WEST: u16 = 1 << 10;
const SOUTH: u16 = 1 << 11;
const NORTH: u16 = 1 << 15;

pub(super) fn heading(
    [x, y, z]: [i32; 3],
    block: Block,
    read: impl Fn([i32; 3]) -> Block + Copy,
) -> u16 {
    // Same horizontal level differences and falls as water_contact.
    // Only exposed, free flowing tops get here. The center is open.
    let level = |b: Block| {
        if block.is_lava() {
            b.lava_level()
        } else {
            b.water_level()
        }
    };
    let own = i32::from(level(block).unwrap() % 8);
    let slope = |dx: i32, dz: i32| {
        let at = [x + dx, y, z + dz];
        let side = read(at);
        if let Some(other) = level(side) {
            if side.is_waterlogged() && !water::open_face(at, [-dx, 0, -dz], read) {
                return 0;
            }
            i32::from(other % 8) - own
        } else if !side.is_solid() && level(read([at[0], y - 1, at[2]])).is_some() {
            8 - own
        } else {
            0
        }
    };
    let x = slope(1, 0) - slope(-1, 0);
    let z = slope(0, 1) - slope(0, -1);
    // Snap to eight directions. A balanced split has no preferred axis.
    let limit = (x.abs().max(z.abs()) as f32 * (std::f32::consts::SQRT_2 - 1.)) as i32;
    let axis = |d, positive, negative| {
        if d > limit {
            positive
        } else if d < -limit {
            negative
        } else {
            0
        }
    };
    axis(x, EAST, WEST) | axis(z, SOUTH, NORTH)
}

// Fluid tops and exposed sides must meet at exactly the same four heights.
// Only flat source tops and bottoms can use the rectangular greedy pass.
pub(super) fn face(
    mesh: &mut Vec<ColumnVertex>,
    pos: ChunkPos,
    p: [i32; 3],
    block: Block,
    (axis, positive): (usize, bool),
    (heights, heading): ([f32; 4], u16),
    light: u8,
) {
    let base = [
        pos.x * WIDTH as i32 + p[0],
        p[1],
        pos.z * WIDTH as i32 + p[2],
    ];
    let bottom = if block.is_lower_slab() { 0.5 } else { 0. };
    let block = block.water_material();
    let tile = face_tile(block, u32::from(axis == 1));
    let color = color(block, axis, positive);
    let indices = if positive { [0, 1, 2, 3] } else { [0, 3, 2, 1] };
    for i in indices {
        let [u, v] = [[0, 0], [1, 0], [1, 1], [0, 1]][i];
        let mut d = [0; 3];
        d[axis] = usize::from(positive);
        d[(axis + 1) % 3] = u;
        d[(axis + 2) % 3] = v;
        let corner = if d[0] == 0 { d[2] } else { 3 - d[2] };
        let point = [
            base[0] as f32 + d[0] as f32,
            base[1] as f32 + if d[1] == 0 { bottom } else { heights[corner] },
            base[2] as f32 + d[2] as f32,
        ];
        let mut v = ColumnVertex::new(point, color, tile, light, 0);
        v.material |= heading;
        mesh.push(v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midstream_ripples_turn_with_the_current_and_ignore_the_banks() {
        for liquid in [Block::water, Block::lava] {
            for y in [-64, 0, 255] {
                let at = [16, y, -1];
                let flow = |cells: &[([i32; 3], Block)]| {
                    heading(at, liquid(3), |p| {
                        cells
                            .iter()
                            .find(|(q, _)| *q == p)
                            .map_or(Block::Air, |&(_, b)| b)
                    })
                };
                let west = ([15, y, -1], liquid(2));
                let south = ([16, y, 0], liquid(4));
                let east = ([17, y, -1], liquid(4));
                let north = ([16, y, -2], liquid(2));
                assert_eq!(flow(&[west, east]), EAST);
                assert_eq!(flow(&[north, south]), SOUTH);
                assert_eq!(flow(&[west, south]), EAST | SOUTH);
                assert_eq!(flow(&[north, east]), EAST | SOUTH);
                assert_eq!(flow(&[west, east, ([16, y, 0], Block::Stone)]), EAST);
                assert_eq!(flow(&[west, ([17, y, -1], liquid(2))]), 0);
                assert_eq!(flow(&[west, ([16, y - 1, -2], liquid(8))]), NORTH);
                assert_eq!(flow(&[([15, y - 1, -1], liquid(8))]), WEST);
                assert_eq!(flow(&[]), 0);
            }
        }
    }
}
