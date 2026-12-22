//! The face available for an attachment can differ from the collision box.
//! All offsets point from the placed item to its anchor.
use super::{Block, Cell};
use rustcraft_voxel::shape;

pub(super) const FLOOR: Cell = [0, -1, 0];
const CEILING: Cell = [0, 1, 0];

pub(crate) fn supports(w: &mut super::World, p: Cell, part: Block, offset: Cell) -> bool {
    let base = w.get(p[0], p[1], p[2]);
    if part.launch_id() == 171 {
        return offset == FLOOR && base != Block::Air;
    }
    if !base.is_solid() {
        return false;
    }
    let item = part.circuit_id();
    if !matches!(item,27|28|50|55|64..=66|69..=72|75..=77|93|94|211|215|217|228) {
        // Keep the existing local rules for hatch hinges and sunreed.
        return true;
    }
    if offset == FLOOR && matches!(item, 27 | 28 | 55 | 66 | 211) {
        return shape::supports_trail(base, part);
    }
    if offset == CEILING {
        match item {
            50 | 75 | 76 => return false,
            // Levers exclude the undersides of lower slabs and upright stairs.
            69 if base.is_lower_slab() || base.is_lower_stair() => {
                return false;
            }
            _ => (),
        }
    }
    if base.is_wall() {
        return offset == FLOOR && matches!(item, 50 | 70 | 72 | 75 | 76);
    }
    match base.launch_id() {
        18 | 26 => false, // Foliage and mattresses
        88 => true,       // Soul sand has a full support face despite its lower walking height.
        85 | 101 | 102 | 107 | 113 | 160 | 226 => {
            offset == FLOOR && matches!(item, 50 | 70 | 72 | 75 | 76)
        }
        // The basin has a continuous lip but an open center.
        118 | 210 => offset == FLOOR && matches!(item, 70 | 72 | 93 | 94),
        _ if base.stair().is_some() && offset[1] == 0 => shape::full_face_with(
            base,
            offset,
            shape::horizontal(p, |[x, y, z]| w.get(x, y, z)),
        ),
        _ => shape::full_face(base, offset),
    }
}
