//! Visual subdivisions of the shared collision and picking bounds.
//! World, inventory and carried meshes use the same model-space grid.
use rustcraft_voxel::{
    Block,
    shape::{Bounds, Shape},
};

pub(crate) fn visual_parts(block: Block, shape: &Shape) -> &[Bounds] {
    match block.launch_id() {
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
