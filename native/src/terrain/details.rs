//! Visual subdivisions of the shared collision and picking bounds.
//! World, inventory and carried meshes use the same model-space grid.
use rustcraft_voxel::{
    Block,
    shape::{Bounds, Shape},
};

pub(crate) fn visual_parts(block: Block, shape: &Shape) -> &[Bounds] {
    match block.launch_id() {
        50 | 223 => match shape.parts()[0].min {
            [_, 4, 0] => &WALL_TORCHES[0],
            [_, 4, 12] => &WALL_TORCHES[1],
            [0, 4, _] => &WALL_TORCHES[2],
            [12, 4, _] => &WALL_TORCHES[3],
            _ => &STANDING_TORCH,
        },
        117 => super::brewing::parts(block),
        214 => &CHAINS[block.chain_axis().unwrap()],
        221 => match block.rod_facing().unwrap() {
            [1, 0, 0] => &RODS[0],
            [-1, 0, 0] => &RODS[1],
            [0, 1, 0] => &RODS[2],
            [0, -1, 0] => &RODS[3],
            [0, 0, 1] => &RODS[4],
            _ => &RODS[5],
        },
        122 => &EGG,
        149 => super::stonecutter::parts(block),
        65 => {
            const LADDERS: [[Bounds; 6]; 5] = [
                ladder(false, 7),
                ladder(false, 0),
                ladder(false, 14),
                ladder(true, 0),
                ladder(true, 14),
            ];
            let sheet = shape.parts()[0];
            let index = match sheet.min {
                [0, _, 7] => 0, // centered portable sheet
                [14, _, _] => 4,
                [_, _, 14] => 2,
                _ if sheet.max[0] == 2 => 3,
                _ => 1,
            };
            &LADDERS[index]
        }
        _ => shape.parts(),
    }
}

const fn piece(min: [u8; 3], max: [u8; 3]) -> Bounds {
    Bounds { min, max }
}

// The square terminal occupies the last four texels along the axis.
// Signed faces use identical cap geometry in the world and on a pickup.
const RODS: [[Bounds; 2]; 6] = [
    rod(0, true),
    rod(0, false),
    rod(1, true),
    rod(1, false),
    rod(2, true),
    rod(2, false),
];
const fn rod(axis: usize, positive: bool) -> [Bounds; 2] {
    let (base, end, edge) = if positive { (0, 12, 16) } else { (4, 16, 0) };
    let mut stem = piece([7; 3], [9; 3]);
    stem.min[axis] = base;
    stem.max[axis] = end;
    let mut cap = piece([6; 3], [10; 3]);
    cap.min[axis] = if positive { end } else { edge };
    cap.max[axis] = if positive { edge } else { base };
    [stem, cap]
}

// The middle loop passes through both end loops. Each occupies a
// separate set of texels within the four-pixel collision column.
const CHAINS: [[Bounds; 12]; 3] = [chain(0), chain(1), chain(2)];
const fn chain(axis: usize) -> [Bounds; 12] {
    let mut parts = [
        piece([6, 0, 7], [10, 1, 8]),
        piece([6, 1, 7], [7, 5, 8]),
        piece([9, 1, 7], [10, 5, 8]),
        piece([6, 5, 7], [10, 6, 8]),
        piece([7, 4, 6], [8, 5, 10]),
        piece([7, 5, 6], [8, 11, 7]),
        piece([7, 5, 9], [8, 11, 10]),
        piece([7, 11, 6], [8, 12, 10]),
        piece([6, 10, 7], [10, 11, 8]),
        piece([6, 11, 7], [7, 15, 8]),
        piece([9, 11, 7], [10, 15, 8]),
        piece([6, 15, 7], [10, 16, 8]),
    ];
    let mut i = 0;
    while i < parts.len() {
        parts[i].min.swap(1, axis);
        parts[i].max.swap(1, axis);
        i += 1;
    }
    parts
}

// In perspective the far lattice is visible through the near one. Keep
// its inward faces one texel clear of the ground and adjoining blocks.
// The small inventory projection only needs the outer silhouette.
pub(crate) fn mesh_parts(block: Block, parts: &[Bounds]) -> impl Iterator<Item = (&Bounds, bool)> {
    const LINING: Bounds = piece([1; 3], [15; 3]);
    parts
        .iter()
        .map(|part| (part, false))
        .chain(matches!(block.launch_id(), 52 | 227).then_some((&LINING, true)))
}

// Rounded stair steps at the shoulders and crown. Draw disjoint strips
// from back to front so the slot painter can use the same ordering.
const EGG: [Bounds; 39] = {
    // Bottom, top, edge inset and corner radius, in sixteenths of a block.
    let bands = [
        (0, 1, 4, 2),
        (1, 3, 2, 3),
        (3, 8, 1, 3),
        (8, 11, 2, 3),
        (11, 13, 3, 2),
        (13, 15, 4, 2),
        (15, 16, 6, 1),
    ];
    let mut result = [piece([0; 3], [0; 3]); 39];
    let mut row = 0;
    let mut i = 0;
    while i < bands.len() {
        let (base, top, inset, cut) = bands[i];
        let rim: u8 = inset + cut;
        let mut z = inset;
        while z < 16 - inset {
            let start = inset + rim.saturating_sub(z) + rim.saturating_sub(15 - z);
            let next = if z == rim { 16 - rim } else { z + 1 };
            result[row] = piece([start, base, z], [16 - start, top, next]);
            row += 1;
            z = next;
        }
        i += 1;
    }
    result
};

// A recessed wooden shaft, brass binding, amber crown and hot center.
// Wall torches use the same dimensions at each anchor.
const fn torch(x: u8, y: u8, z: u8) -> [Bounds; 4] {
    [
        piece([x - 1, y, z - 1], [x + 1, y + 7, z + 1]),
        piece([x - 2, y + 7, z - 2], [x + 2, y + 8, z + 2]),
        piece([x - 2, y + 8, z - 2], [x + 2, y + 10, z + 2]),
        piece([x - 1, y + 10, z - 1], [x + 1, y + 11, z + 1]),
    ]
}
const STANDING_TORCH: [Bounds; 4] = torch(8, 0, 8);

// Step the foot of the handle back into the mounting face. Otherwise
// only the flame touches the wall, with daylight behind the entire stem.
const fn wall_torch(x: u8, z: u8, foot_x: u8, foot_z: u8) -> [Bounds; 5] {
    let [mut stem, band, crown, tip] = torch(x, 4, z);
    stem.min[1] = 8;
    let foot = piece([foot_x - 1, 4, foot_z - 1], [foot_x + 1, 8, foot_z + 1]);
    [foot, stem, band, crown, tip]
}

const WALL_TORCHES: [[Bounds; 5]; 4] = [
    wall_torch(8, 2, 8, 1),
    wall_torch(8, 14, 8, 15),
    wall_torch(2, 8, 1, 8),
    wall_torch(14, 8, 15, 8),
];

const fn ladder(along_z: bool, offset: u8) -> [Bounds; 6] {
    let mut result = [Bounds {
        min: [0; 3],
        max: [0; 3],
    }; 6];
    let mut i = 0;
    while i < 6 {
        let (x0, x1, y0, y1) = if i < 2 {
            let start = 13 * i;
            (start, start + 3, 0, 16)
        } else {
            let y = (i - 2) * 4 + 1;
            (3, 13, y, y + 2)
        };
        result[i as usize] = if along_z {
            Bounds {
                min: [offset, y0, x0],
                max: [offset + 2, y1, x1],
            }
        } else {
            Bounds {
                min: [x0, y0, offset],
                max: [x1, y1, offset + 2],
            }
        };
        i += 1;
    }
    result
}

// Thin exposed ends need the edge material, not a narrow slice
// through the holes of a broad panel. This applies after rotation.
pub(crate) fn part_face(block: Block, part: &Bounds, axis: usize, positive: bool) -> u32 {
    let span = if axis == 1 {
        16
    } else {
        part.max[2 - axis] - part.min[2 - axis]
    };
    match block.launch_id() {
        221 => {
            let facing = block.rod_facing().unwrap();
            if part.max.iter().zip(part.min).any(|(hi, lo)| *hi - lo > 4) {
                0
            } else if facing[axis] == if positive { 1 } else { -1 } {
                1
            } else {
                2
            }
        }
        50 | 223 => match part.min[1] {
            0 | 4 => 0,
            8 if part.max[1] == 11 => 0,
            7 | 11 => 2,
            _ => 1,
        },
        // The azalea stem uses the bark tile on all sides. The canopy
        // has matching upper and lower leaf faces.
        191 | 192 if part.min[1] == 0 => 2,
        191 | 192 => u32::from(axis == 1),
        117 if (axis == 1 && matches!(part.min[1], 0 | 2 | 3 | 6))
            || matches!(part.min[1], 9 | 10) =>
        {
            2
        }
        64 | 71 | 228 if span == 3 || axis == 1 => 2,
        96 | 229 if block.is_open_trapdoor() => {
            if span == 3 || axis == 1 {
                return 2;
            }
            // A lower hatch folds up, placing its top against the mount.
            // An upper hatch folds down, exposing the opposite face.
            let toward_mount = (block.hatch_side().unwrap()[axis] > 0) == positive;
            u32::from(toward_mount == block.is_upper_hatch())
        }
        65 | 101 | 102 | 160 | 226 if span == 2 => 2,
        _ => super::face_index(block, axis, positive),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::shape;

    #[test]
    fn detailed_silhouettes_are_solid_inside_and_stay_within_one_cell() {
        for block in Block::ALL
            .iter()
            .copied()
            .filter(|b| matches!(b.launch_id(), 50 | 117 | 122 | 221 | 223))
        {
            let shape = shape::at(block, [Block::Air; 4], false);
            let parts = visual_parts(block, &shape);
            let mut filled = [[[false; 16]; 16]; 16];
            for p in parts {
                for i in 0..3 {
                    assert!(p.min[i] < p.max[i] && p.max[i] <= 16);
                }
                for x in p.min[0]..p.max[0] {
                    for y in p.min[1]..p.max[1] {
                        for z in p.min[2]..p.max[2] {
                            let cell = &mut filled[usize::from(y)][usize::from(x)][usize::from(z)];
                            assert!(!*cell, "{block:?} overlap at {x},{y},{z}");
                            *cell = true;
                        }
                    }
                }
            }
            let area = |y: usize| filled[y].iter().flatten().filter(|&&b| b).count();
            match block.launch_id() {
                122 => {
                    assert!(
                        area(0) < area(3)
                            && area(3) > area(9)
                            && area(9) > area(13)
                            && area(13) > area(15)
                    );
                    assert!(filled.iter().all(|row| row[8][8]));
                }
                117 => {
                    let mask = block.brewing_wells().unwrap();
                    for (slot, (x, z)) in [(8, 13), (13, 8), (8, 3)].into_iter().enumerate() {
                        assert!(filled[11][x][z]);
                        assert_eq!(filled[4][x][z], mask & (1 << slot) != 0);
                    }
                }
                _ => {
                    let envelope = shape.parts()[0];
                    for p in parts {
                        for i in 0..3 {
                            assert!(p.min[i] >= envelope.min[i] && p.max[i] <= envelope.max[i]);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn torch_feet_touch_their_support_on_every_face() {
        for support in [[0, -1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]] {
            let block = Block::Torch.attached(support).unwrap();
            let shape = shape::at(block, [Block::Air; 4], false);
            let foot = visual_parts(block, &shape)[0];
            let axis = support.iter().position(|&d| d != 0).unwrap();
            if support[axis] < 0 {
                assert_eq!(foot.min[axis], 0, "{block:?}");
            } else {
                assert_eq!(foot.max[axis], 16, "{block:?}");
            }
        }
    }

    #[test]
    fn ladder_rails_and_rungs_stay_in_the_sheet_at_every_attachment() {
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == 65) {
            for s in [shape::item(b), shape::at(b, [Block::Air; 4], false)] {
                let envelope = s.parts()[0];
                let parts = visual_parts(b, &s);
                assert_eq!(parts.len(), 6);
                for p in parts {
                    for axis in 0..3 {
                        assert!(p.min[axis] >= envelope.min[axis]);
                        assert!(p.max[axis] <= envelope.max[axis]);
                        assert!(p.min[axis] < p.max[axis]);
                    }
                }
                let axis = if envelope.max[0] - envelope.min[0] == 2 {
                    0
                } else {
                    2
                };
                assert_eq!(part_face(b, &parts[0], axis, true), 0);
                assert_eq!(part_face(b, &parts[0], 2 - axis, true), 2);
            }
        }
    }
}
