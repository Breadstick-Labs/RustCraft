//! Carvings are meshed facing south. The terrain shader turns them after
//! decoding the quad, keeping the original grid available for projection.
use super::{BRIGHT, MINIATURE, Vertex, color, face_tile, part_face};
use glam::{Quat, Vec3};
use rustcraft_voxel::{Block, Head, shape::Bounds};

const fn piece(min: [u8; 3], max: [u8; 3]) -> Bounds {
    Bounds { min, max }
}

const MASK: [Bounds; 1] = [piece([4, 0, 4], [12, 8, 12])];
const SKULL: [Bounds; 2] = [piece([5, 0, 5], [11, 2, 12]), piece([4, 2, 4], [12, 8, 12])];
const JAW: Bounds = piece([5, 2, 11], [11, 3, 15]);
const DRAGON: [Bounds; 5] = [
    piece([4, 0, 3], [12, 8, 11]),
    piece([5, 8, 5], [7, 11, 7]),
    piece([9, 8, 5], [11, 11, 7]),
    JAW,
    piece([5, 3, 11], [11, 5, 15]),
];
const BOAR: [Bounds; 6] = [
    piece([1, 3, 8], [3, 7, 9]),
    piece([3, 0, 4], [13, 8, 12]),
    piece([13, 3, 8], [15, 7, 9]),
    piece([5, 1, 12], [6, 3, 13]),
    piece([10, 1, 12], [11, 3, 13]),
    piece([6, 1, 12], [10, 4, 14]),
];

pub(super) fn parts(block: Block) -> &'static [Bounds] {
    match block.launch_id() {
        4321 => &DRAGON,
        4322 => &BOAR,
        4324 | 4325 => &SKULL,
        _ => &MASK,
    }
}

fn joint(part: &Bounds) -> u8 {
    match part.min {
        [5, 2, 11] => 1,
        [1, 3, 8] => 2,
        [13, 3, 8] => 3,
        _ => 0,
    }
}

// Low nibbles of the distant fallback color carry the pose. This keeps
// static worlds on the same packed mesh even as a powered jaw moves.
pub(super) fn tint(head: Head, part: &Bounds, rgb: [f32; 3]) -> [f32; 3] {
    let flags = u8::from(head.wall) | u8::from(head.powered) << 1 | joint(part) << 2;
    let put = |c: f32, bits| f32::from(((c * 255.) as u8 & 0xf0) | bits) / 255.;
    [put(rgb[0], head.rotation), put(rgb[1], flags), rgb[2]]
}

// Match the hinge positions in voxel.wgsl. Carried carvings rest with
// their ears lowered. Worn ones move with the wearer's steps.
fn hinge(part: &Bounds, tick: Option<u64>) -> (Vec3, Quat) {
    let pulse = |period| {
        1. - (std::f32::consts::TAU * (tick.unwrap_or(0) % period) as f32 / period as f32).cos()
    };
    match joint(part) {
        1 => (
            Vec3::new(8., 3., 11.),
            Quat::from_rotation_x(0.22 * pulse(10)),
        ),
        j @ (2 | 3) => {
            let (side, period) = if j == 2 { (-1., 10) } else { (1., 8) };
            (
                Vec3::new(8. + side * 5., 5., 8.),
                Quat::from_rotation_z(side * (0.32 - 0.47 * pulse(period))),
            )
        }
        _ => (Vec3::ZERO, Quat::IDENTITY),
    }
}

pub(crate) fn portable(
    out: &mut Vec<Vertex>,
    block: Block,
    tick: Option<u64>,
    transform: impl Fn(Vec3) -> Vec3,
) {
    for part in parts(block) {
        let low = Vec3::from(part.min.map(f32::from));
        let high = Vec3::from(part.max.map(f32::from));
        let start = out.len();
        crate::avatars::cuboid(
            out,
            [0.; 3],
            0.,
            ((high + low) * 0.5).to_array(),
            ((high - low) * 0.5).to_array(),
            color(block, 1, true),
        );
        let (pivot, rotation) = hinge(part, tick);
        for (i, face) in out[start..].as_chunks_mut::<6>().0.iter_mut().enumerate() {
            let side = part_face(block, part, i / 2, i % 2 == 1);
            let tile = face_tile(block, side) | MINIATURE | BRIGHT;
            for v in face {
                v.project_face(i / 2);
                v.tile = tile;
                v.pos = transform(pivot + rotation * (Vec3::from(v.pos) - pivot)).to_array();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        terrain::{partial_block, tile_index, visual_parts},
        textures::heads,
    };

    #[test]
    fn trophy_mesh_preserves_every_mount_turn_and_power_bit() {
        let mut counts = [0; 7];
        for &block in Block::ALL.iter().filter(|b| b.is_head()) {
            let head = block.head().unwrap();
            let index = usize::from(block.launch_id() - 4320);
            counts[index] += 1;
            assert!(partial_block(block));
            let shape = rustcraft_voxel::shape::item(block);
            let parts = visual_parts(block, &shape);
            assert_eq!(parts.len(), [1, 5, 6, 1, 2, 2, 1][index]);
            for part in parts {
                assert!(part.min[0] > 0 && part.min[2] > 0 && part.max.iter().all(|&a| a < 16));
                let [r, g, _] =
                    tint(head, part, color(block, 1, true)).map(|v| (v * 255.).round() as u8);
                assert_eq!(r & 15, head.rotation);
                assert_eq!(g & 1 != 0, head.wall);
                assert_eq!(g & 2 != 0, head.powered);
                assert_eq!((g >> 2) & 3, joint(part));
                for (i, expected) in [2, 2, 4, 1, 3, 0].into_iter().enumerate() {
                    let face = part_face(block, part, i / 2, i % 2 == 1);
                    assert_eq!(
                        face,
                        if joint(part) == 1 && i == 3 {
                            4
                        } else {
                            expected
                        }
                    );
                    let tile = tile_index(face_tile(block, face));
                    assert_eq!(heads::index(tile), Some(index as u32 * 5 + face));
                }
            }
        }
        assert_eq!(counts, [40; 7]);
    }

    #[test]
    fn trophy_motion_moves_only_the_lower_jaw_and_ears_and_resets() {
        let pose = |id, tick| {
            let mut out = vec![];
            portable(&mut out, Block::from_launch_id(id).unwrap(), tick, |v| v);
            out
        };
        for id in 4320..=4326 {
            let rest = pose(id, None);
            let middle = pose(id, Some(5));
            let end = pose(id, Some(40));
            let mut moved = 0;
            for ((a, b), c) in rest.iter().zip(middle).zip(end) {
                assert_eq!(a.pos, c.pos);
                assert_eq!(a.color, b.color);
                assert!(a.color[2] < 0.);
                moved += usize::from(a.pos != b.pos);
            }
            // The two points on the jaw hinge remain stationary.
            assert_eq!(
                moved,
                match id {
                    4321 => 27,
                    4322 => 72,
                    _ => 0,
                }
            );
        }
    }
}
