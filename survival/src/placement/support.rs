//! The face available for an attachment can differ from the collision box.
//! All offsets point from the placed item to its anchor.
use super::{Block, Cell};
use rustcraft_voxel::shape;

pub(super) const FLOOR: Cell = [0, -1, 0];
const CEILING: Cell = [0, 1, 0];

pub(crate) fn supports(w: &mut super::World, p: Cell, part: Block, offset: Cell) -> bool {
    let base = w.get(p[0], p[1], p[2]);
    if part.snow_layers().is_some() {
        return offset == FLOOR && super::supports_snow(base);
    }
    if part.launch_id() == 171 {
        return offset == FLOOR && base != Block::Air;
    }
    if matches!(part.launch_id(), 75 | 76) && base.is_open_trapdoor() {
        return offset[1] == 0 && shape::full_face(base, offset);
    }
    if !base.is_solid() {
        return false;
    }
    if part.launch_id() == 4334 {
        return shape::full_face_with(
            base,
            offset,
            shape::horizontal(p, |[x, y, z]| w.get(x, y, z)),
        );
    }
    if part.shelf().is_some() {
        return offset[1] == 0
            && shape::full_face_with(
                base,
                offset,
                shape::horizontal(p, |[x, y, z]| w.get(x, y, z)),
            );
    }
    if part.scaffolding().is_some() {
        // A partial collision box below a frame need not reach the deck.
        return offset == FLOOR && (base == Block::SoulSand || shape::full_face(base, offset));
    }
    if part.resin_faces() != 0 {
        return shape::full_face(base, offset);
    }
    if let Some((hanging, _)) = part.spike_profile() {
        return offset == if hanging { CEILING } else { FLOOR }
            && (base.launch_id() == part.launch_id()
                && base.spike_profile().is_some_and(|s| s.0 == hanging)
                || shape::full_face(base, offset));
    }
    if part.candle().is_some() && offset != FLOOR {
        return false;
    }
    if (part.launch_id() == 4288 && offset == CEILING)
        || part.lantern_hanging().is_some()
        || matches!(
            part,
            Block::CactusFlower | Block::BrownMushroom | Block::RedMushroom
        )
        || part.candle().is_some()
    {
        // These attachments need the central two pixels on a horizontal face.
        // A vertical chain and the narrow post of a fence both qualify.
        if !matches!(offset, FLOOR | CEILING) || matches!(base.launch_id(), 18 | 26) {
            return false;
        }
        if base.is_wall() || matches!(base.launch_id(), 85 | 88 | 113 | 156) {
            return true;
        }
        let face = shape::resolve(base, p, false, |[x, y, z]| w.get(x, y, z));
        return face.parts().iter().any(|part| {
            (if offset == FLOOR {
                part.max[1] == 16
            } else {
                part.min[1] == 0
            }) && [0, 2]
                .into_iter()
                .all(|i| part.min[i] <= 7 && part.max[i] >= 9)
        });
    }
    if part.pickle_count().is_some() {
        // A lip or a narrow post at the upper edge can carry a cluster.
        let face = shape::resolve(base, p, false, |[x, y, z]| w.get(x, y, z));
        return offset == FLOOR
            && (base == Block::SoulSand || face.parts().iter().any(|part| part.max[1] >= 16));
    }
    if part.ice_crystal_facing().is_some() {
        return !base.is_leaves()
            && !matches!(base, Block::HoneyBlock)
            && !matches!(base.launch_id(), 201 | 4301)
            && !(base.stair().is_some() && offset[1] == 0)
            && shape::full_face(base, offset);
    }
    if part.amethyst_facing().is_some()
        && (base.is_leaves() || matches!(base, Block::HoneyBlock) || base.launch_id() == 201)
    {
        return false;
    }
    let item = part.circuit_id();
    if !matches!(item,27|28|50|55|64..=66|69..=72|75..=77|93|94|4284|211|215|217|228|247|4235|4237..=4239|4278..=4283|4288)
    {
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
        18 | 26 | 4173 => false, // Foliage and mattresses
        88 => true, // Soul sand has a full support face despite its lower walking height.
        85 | 101 | 102 | 107 | 113 | 160 | 226 => {
            offset == FLOOR && matches!(item, 50 | 70 | 72 | 75 | 76)
        }
        // The basin has a continuous lip but an open center.
        118 | 210 => offset == FLOOR && matches!(item, 70 | 72 | 93 | 94 | 4284),
        _ if base.stair().is_some() && offset[1] == 0 => shape::full_face_with(
            base,
            offset,
            shape::horizontal(p, |[x, y, z]| w.get(x, y, z)),
        ),
        _ => shape::full_face(base, offset),
    }
}
