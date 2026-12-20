//! Sixteenth-block selection and collision boxes for ground cover and cave plants.
use super::{Block, Shape};
use crate::Tilt;

pub(super) fn shape(block: Block, neighbors: [Block; 4], collision: bool) -> Shape {
    let mut out = Shape::empty();
    match block.launch_id() {
        182..=184 | 186 | 187 | 193 | 194 => out.add([0; 3], [16; 3]),
        185 => out.add([0; 3], [16, 15, 16]),
        188 => out.add([0; 3], [16, 1, 16]),
        189 => {
            if block == Block::PaleMossCarpet {
                out.add([0; 3], [16, 1, 16]);
            }
            if !collision {
                let height = if block == Block::PaleMossFringe {
                    10
                } else {
                    16
                };
                for (i, side) in neighbors.into_iter().enumerate() {
                    if !side.is_solid() || side.launch_id() == 189 {
                        continue;
                    }
                    let axis = if i < 2 { 0 } else { 2 };
                    let mut min = [0; 3];
                    let mut max = [16, height, 16];
                    if i % 2 == 0 {
                        max[axis] = 1;
                    } else {
                        min[axis] = 15;
                    }
                    out.add(min, max);
                }
                if out.parts().is_empty() {
                    out.add([0; 3], [16, 1, 16]);
                }
            }
        }
        190 | 199 => out.add([1, 0, 1], [15, 16, 15]),
        191 | 192 => {
            out.add([6, 0, 6], [10, 8, 10]);
            out.add([0, 8, 0], [16; 3]);
        }
        195 => out.add([2, 6, 2], [14, 16, 14]),
        196 => out.add([2, 13, 2], [14, 16, 14]),
        197 => out.add([2, 0, 2], [14, 10, 14]),
        198 => out.add([0; 3], [16, 1, 16]),
        200 => out.add([2, 0, 2], [14, 16, 14]),
        201 => {
            let top = match block.tilt().unwrap() {
                Tilt::Flat | Tilt::Unstable => 15,
                Tilt::Partial => 13,
                Tilt::Full | Tilt::Stem => 0,
            };
            if top > 0 {
                out.add([0, 11, 0], [16, top, 16]);
            }
            if !collision {
                let (x, z) =
                    [(5, 9), (1, 5), (5, 1), (9, 5)][usize::from(block.plant_turn().unwrap())];
                let h = if top == 0 { 16 } else { 11 };
                out.add([x, 0, z], [x + 6, h, z + 6]);
            }
        }
        _ => unreachable!(),
    }
    out
}
