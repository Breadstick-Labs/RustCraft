//! The face available for an attachment can differ from the collision box.
//! All offsets point from the placed item to its anchor.
use super::{Block, Cell};
use rustcraft_voxel::shape;

pub(super) const FLOOR: Cell = [0, -1, 0];
const CEILING: Cell = [0, 1, 0];

pub(crate) fn supports(base: Block, part: Block, offset: Cell) -> bool {
    if !base.is_solid() {
        return false;
    }
    let item = part.launch_id();
    if !matches!(item,27|28|50|55|64..=66|69..=72|75..=77|93|94) {
        // Keep the existing local rules for hatch hinges and sunreed.
        return true;
    }
    if offset == CEILING {
        match item {
            50 | 75 | 76 => return false,
            // Levers exclude the undersides of lower slabs and upright stairs.
            69 if matches!(base.launch_id(), 44 | 53 | 67 | 108 | 109 | 114) => return false,
            _ => (),
        }
    }
    match base.launch_id() {
        18 | 26 => false, // Foliage and mattresses
        88 => true,       // Soul sand has a full support face despite its lower walking height.
        85 | 101 | 102 | 107 | 113 => offset == FLOOR && matches!(item, 50 | 70 | 72 | 75 | 76),
        // The basin has a continuous lip but an open center.
        118 => offset == FLOOR && matches!(item, 27 | 28 | 66 | 70 | 72 | 93 | 94),
        _ => full_face(base, offset),
    }
}

// A stair's back is the union of two rectangles. A bounding box alone
// would treat its open front and the narrow rod on a piston as full too.
fn full_face(base: Block, offset: Cell) -> bool {
    let (depth, across, along) = match offset {
        [1 | -1, 0, 0] => (0, 1, 2),
        [0, 1 | -1, 0] => (1, 0, 2),
        [0, 0, 1 | -1] => (2, 0, 1),
        _ => return false,
    };
    let shape = shape::at(base, [Block::Air; 4], true);
    if shape.full() {
        return true;
    }
    let mut rows = [0u16; 16];
    for bounds in shape.parts() {
        let touches = if offset[depth] < 0 {
            bounds.max[depth] == 16
        } else {
            bounds.min[depth] == 0
        };
        if !touches {
            continue;
        }
        let bits = (1u32 << bounds.max[across].min(16)) - (1u32 << bounds.min[across].min(16));
        let from = usize::from(bounds.min[along].min(16));
        let to = usize::from(bounds.max[along].min(16));
        for row in &mut rows[from..to] {
            *row |= bits as u16;
        }
    }
    rows == [u16::MAX; 16]
}
