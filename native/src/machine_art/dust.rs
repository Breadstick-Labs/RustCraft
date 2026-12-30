//! Placed dust follows the same supported steps as the circuit and pick ray.
//! Each pattern is a small set of disjoint, flat spans. Only the lower cell
//! draws a wall and the fold over its lip.
use super::{Block, Vertex, cuboid};
use glam::Vec3;
use rustcraft_voxel::shape;
use std::sync::OnceLock;

const SIDES: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];
// Two packed height units separate the deposit from its support.
const LIFT: f32 = 2. / 256.;
const GRAIN: [&[u8; 16]; 16] = [
    b".......22.......",
    b"......132.......",
    b".......231......",
    b".......32.......",
    b"......1241......",
    b".......22.......",
    b"..1.1.12211..1..",
    b"2232322333233222",
    b"2223423242342322",
    b".11.1.1221.11...",
    b"......132.......",
    b".......241......",
    b".......32.......",
    b"......123.......",
    b".......231......",
    b".......22.......",
];
// Garnet edge, red bed, crushed grains, exposed crystal. The block state
// carries on/off. Exact signal strength belongs to the simulation.
const OFF: [[u8; 3]; 4] = [[66, 11, 22], [94, 16, 25], [115, 21, 29], [146, 36, 38]];
const ON: [[u8; 3]; 4] = [[191, 27, 26], [255, 46, 29], [255, 92, 40], [255, 183, 92]];

// Four bits describe links. The single extra pattern is an isolated dot.
const DOT: usize = 16;
const PILE: [&[u8; 6]; 6] = [
    b"..11..", b".2232.", b"122341", b"134221", b".2321.", b"..1...",
];

fn ink(links: usize, x: usize, z: usize) -> u8 {
    if links == DOT {
        return if (5..11).contains(&x) && (5..11).contains(&z) {
            PILE[z - 5][x - 5].saturating_sub(b'0')
        } else {
            0
        };
    }
    // Leave an inset tip on the four arms of an isolated piece and on
    // the free end of a line. Only a real connection reaches a seam.
    let side = match (x, z) {
        (10.., _) => Some((0, 15 - x)),
        (..=5, _) => Some((1, x)),
        (_, 10..) => Some((2, 15 - z)),
        (_, ..=5) => Some((3, z)),
        _ => None,
    };
    if let Some((i, edge)) = side
        && links & (1 << i) == 0
        && (edge < 3 || links != 0 && links != 1 << (i ^ 1))
    {
        return 0;
    }
    match GRAIN[z][x] {
        b'.' => 0,
        n => n - b'0',
    }
}

pub(crate) fn pixel(x: u32, y: u32) -> Option<[u8; 3]> {
    let n = ink(0, x as usize, y as usize);
    (n != 0).then(|| OFF[n as usize - 1])
}

struct Span {
    low: [usize; 2],
    high: [usize; 2],
    shade: usize,
}

// Merge adjacent grains once for each of the sixteen horizontal masks.
fn spans(links: usize) -> &'static [Span] {
    static CACHE: [OnceLock<Vec<Span>>; DOT + 1] = [const { OnceLock::new() }; DOT + 1];
    CACHE[links].get_or_init(|| {
        let mut grid: [[u8; 16]; 16] =
            std::array::from_fn(|z| std::array::from_fn(|x| ink(links, x, z)));
        let mut spans = Vec::new();
        // Keep the two-grain-wide tips independent of interior runs.
        // Both tiles then present the same vertices at a column border.
        let limit = |start| match start {
            0 => 1,
            15 => 16,
            _ => 15,
        };
        for z in 0..16 {
            for x in 0..16 {
                let n = grid[z][x];
                if n == 0 {
                    continue;
                }
                let mut end = x + 1;
                while end < limit(x) && grid[z][end] == n {
                    end += 1;
                }
                let mut row = z;
                while row < limit(z) && grid[row][x..end].iter().all(|&value| value == n) {
                    grid[row][x..end].fill(0);
                    row += 1;
                }
                spans.push(Span {
                    low: [x, z],
                    high: [end, row],
                    shade: usize::from(n - 1),
                });
            }
        }
        spans
    })
}

fn colors(powered: bool) -> [[f32; 3]; 4] {
    (if powered { ON } else { OFF }).map(|rgb| rgb.map(|v| f32::from(v) / 255.))
}

pub(super) fn portable(out: &mut Vec<Vertex>, powered: bool) {
    let palette = colors(powered);
    for span in spans(0) {
        let [x, z] = span.low.map(|v| v as f32 / 16.);
        let [a, b] = span.high.map(|v| v as f32 / 16.);
        cuboid(
            out,
            [0.; 3],
            0.,
            [(x + a) * 0.5, 0., (z + b) * 0.5],
            [(a - x) * 0.5, 0.018, (b - z) * 0.5],
            palette[span.shade],
        );
    }
}

fn direction(face: &shape::Bounds) -> usize {
    match (face.min[0], face.min[2]) {
        (15, _) => 0,
        (0, _) => 1,
        (_, 15) => 2,
        _ => 3,
    }
}

fn bed(base: Block) -> f32 {
    // Soul sand supports a trail two texels below the usual plane.
    f32::from(shape::layer_height(base).unwrap_or(16)) / 16. - 1. + LIFT
}

fn patch(out: &mut Vec<Vertex>, p: Vec3, u: Vec3, v: Vec3, color: [f32; 3]) {
    out.extend(
        [p, p + u, p + u + v, p, p + u + v, p + v].map(|pos| Vertex {
            pos: pos.to_array(),
            color,
            tile: u32::MAX,
        }),
    );
}

pub(super) fn placed(
    out: &mut Vec<Vertex>,
    p: [f32; 3],
    powered: bool,
    dot: bool,
    mut read: impl FnMut([i32; 3]) -> Block,
) {
    let palette = colors(powered);
    let support = read([0, -1, 0]);
    let height = bed(support);
    // The lower face shows through clear blocks and when Studio lifts the
    // wire for inspection. Opaque supports only need the upper face.
    let exposed = rustcraft_voxel::lighting::opacity(support) < 15;
    let mut rise = [0.; 4];
    let mut links = 0;
    for face in shape::wire_faces([0; 3], &mut read) {
        links |= 1 << direction(&face);
    }
    // Match the visible sources in Machines::wire_end. Repeater
    // direction lives only in the circuit node, so leave its ends free
    // instead of guessing that a side face can transmit.
    for (i, [x, _, z]) in SIDES.into_iter().enumerate() {
        let side = read([x, 0, z]);
        let below = [x, -1, z];
        if links & (1 << i) != 0 {
            rise[i] = 1. + bed(side) - height;
        } else if side.launch_id() == 55 {
            links |= 1 << i;
            rise[i] = (bed(read(below)) - height).max(0.);
        } else if side.wire_contact([x, 0, z])
            || read(below).launch_id() == 55
                && shape::wire_faces(below, &mut read).any(|face| direction(&face) == (i ^ 1))
        {
            links |= 1 << i;
        }
    }

    let origin = Vec3::from(p) + Vec3::Y * height;
    let edge = |cell: usize, side: usize| match cell {
        0 if rise[side + 1] > 0. => LIFT,
        16 if rise[side] > 0. => 1. - LIFT,
        _ => cell as f32 / 16.,
    };
    let pattern = if dot && links == 0 { DOT } else { links };
    for span in spans(pattern) {
        let x = edge(span.low[0], 0);
        let z = edge(span.low[1], 2);
        let width = edge(span.high[0], 0) - x;
        let length = edge(span.high[1], 2) - z;
        let p = origin + Vec3::new(x, 0., z);
        let u = Vec3::Z * length;
        let v = Vec3::X * width;
        patch(out, p, u, v, palette[span.shade]);
        if exposed {
            patch(out, p, v, u, palette[span.shade]);
        }
    }
    for (side, h) in SIDES.into_iter().zip(rise) {
        if h <= 0. {
            continue;
        }
        let dir = Vec3::from(side.map(|v| v as f32));
        let grain = Vec3::new(dir.z, 0., -dir.x) / 16.;
        let foot = origin + Vec3::new(0.5, 0., 0.5) + dir * (0.5 - LIFT);
        let up = Vec3::Y * h;
        patch(out, foot - grain, up, grain, palette[1]);
        patch(out, foot, up * 0.625, grain, palette[2]);
        patch(out, foot + up * 0.625, up * 0.375, grain, palette[1]);
        patch(out, foot + up - grain, dir * LIFT, grain * 2., palette[1]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dot_uses_distinct_grains_and_rejoins_at_the_seam() {
        let draw = |wire, neighbor| {
            let mut out = Vec::new();
            crate::machine_art::device(&mut out, [0.; 3], wire, |p| match p {
                [0, -1, 0] => Block::Stone,
                [1, 0, 0] => neighbor,
                _ => Block::Air,
            });
            out
        };
        let dot = draw(Block::RedstoneDot, Block::Air);
        let lit = draw(Block::LitRedstoneDot, Block::Air);
        assert!(!dot.is_empty());
        assert!(dot.iter().all(|v| {
            [v.pos[0], v.pos[2]]
                .into_iter()
                .all(|axis| (0.3..=0.7).contains(&axis))
        }));
        assert_eq!(dot.len(), lit.len());
        assert_eq!(dot[0].pos, lit[0].pos);
        assert_ne!(dot[0].color, lit[0].color);
        let cross = draw(Block::RedstoneWire, Block::Air);
        assert!(cross.iter().any(|v| v.pos[0] > 0.7));
        let joined = draw(Block::RedstoneDot, Block::RedstoneWire);
        assert!(joined.iter().any(|v| v.pos[0] == 1.));
    }
}
