//! Visual subdivisions of the shared collision and picking bounds.
//! World, inventory and carried meshes use the same model-space grid.
use rustcraft_voxel::{
    Block,
    shape::{Bounds, Shape},
};

pub(crate) fn visual_parts(block: Block, shape: &Shape) -> &[Bounds] {
    match block.launch_id() {
        50 => {
            let index = match shape.parts()[0].min {
                [_, 4, 0] => 1,
                [_, 4, 12] => 2,
                [0, 4, _] => 3,
                [12, 4, _] => 4,
                _ => 0,
            };
            &TORCHES[index]
        }
        117 => &STAND,
        122 => &EGG,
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

// In perspective the far lattice is visible through the near one. Keep
// its inward faces one texel clear of the ground and adjoining blocks.
// The small inventory projection only needs the outer silhouette.
pub(crate) fn mesh_parts(block: Block, parts: &[Bounds]) -> impl Iterator<Item = (&Bounds, bool)> {
    const LINING: Bounds = piece([1; 3], [15; 3]);
    parts
        .iter()
        .map(|part| (part, false))
        .chain((block == Block::Spawner).then_some((&LINING, true)))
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

const STAND: [Bounds; 14] = [
    piece([1, 0, 1], [15, 2, 15]), // stone plinth
    piece([1, 2, 6], [5, 3, 10]),
    piece([11, 2, 6], [15, 3, 10]),
    piece([6, 2, 11], [10, 3, 15]),
    piece([6, 2, 6], [10, 4, 10]), // foot
    piece([7, 4, 7], [9, 12, 9]),  // mast
    piece([1, 10, 7], [7, 12, 9]), // three arms above the empty wells
    piece([1, 8, 7], [3, 10, 9]),
    piece([9, 10, 7], [15, 12, 9]),
    piece([13, 8, 7], [15, 10, 9]),
    piece([7, 10, 9], [9, 12, 15]),
    piece([7, 8, 13], [9, 10, 15]),
    piece([6, 12, 6], [10, 13, 10]),
    piece([7, 13, 7], [9, 14, 9]),
];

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
const TORCHES: [[Bounds; 4]; 5] = [
    torch(8, 0, 8),
    torch(8, 4, 2),
    torch(8, 4, 14),
    torch(2, 4, 8),
    torch(14, 4, 8),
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
        50 => match part.min[1] {
            0 | 4 => 0,
            7 | 11 => 2,
            _ => 1,
        },
        117 if axis == 1 && part.min[1] == 0 => 2,
        64 | 71 if span == 3 || axis == 1 => 2,
        65 | 101 | 102 if span == 2 => 2,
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
            .filter(|b| matches!(b.launch_id(), 50 | 117 | 122))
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
                    assert!(filled[11][2][8] && filled[11][13][8] && filled[11][8][13]);
                    assert!(!filled[6][2][8]);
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
