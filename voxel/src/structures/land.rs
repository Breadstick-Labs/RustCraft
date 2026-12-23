//! The entry side is local -Z. Half-step runs remain walkable when the
//! placement pass turns a building without having to turn any stair states.
use super::{Brush, Kind};
use crate::Block;

mod depths;
mod estates;
mod shelters;
mod temples;

pub(super) fn build(b: &mut Brush, kind: Kind) {
    match kind {
        Kind::DesertPyramid => temples::desert(b),
        Kind::JunglePyramid => temples::jungle(b),
        Kind::Igloo => shelters::igloo(b),
        Kind::SwampHut => shelters::hut(b),
        Kind::AbandonedCamp => shelters::camp(b),
        Kind::PillagerOutpost => estates::outpost(b),
        Kind::WoodlandMansion => estates::mansion(b),
        Kind::AncientCity => depths::city(b),
        Kind::TrailRuins => depths::trail(b),
        Kind::TrialChambers => depths::trial(b),
        _ => unreachable!("only land structures use these plans"),
    }
}

/// Starting one cell past the lower landing, climb a block every two
/// treads, leaving clearance through any upper floor. The sign of rise
/// selects the Z direction. Width extends toward positive X.
pub(super) fn flight(
    b: &mut Brush,
    [x, floor, start]: [i32; 3],
    width: i32,
    rise: i32,
    solid: Block,
    slab: Block,
) {
    for i in 0..2 * rise.abs() {
        let z = start + i * rise.signum();
        let y = floor + 1 + i / 2;
        let end = x + width - 1;
        b.fill([x, y + 1, z], [end, y + 3, z], Block::Air);
        b.fill(
            [x, y, z],
            [end, y, z],
            if i % 2 == 0 { slab } else { solid },
        );
        // A stringer under the steps seals exposed rock in buried passages.
        b.fill([x, y - 1, z], [end, y - 1, z], solid);
    }
}

/// A thin border. Leave the interior intact, including any stairs or doorways.
fn rim(b: &mut Brush, [x, y, z]: [i32; 3], rx: i32, rz: i32, block: Block) {
    for s in [-1, 1] {
        b.fill([x - rx, y, z + s * rz], [x + rx, y, z + s * rz], block);
        b.fill(
            [x + s * rx, y, z - rz + 1],
            [x + s * rx, y, z + rz - 1],
            block,
        );
    }
}

#[cfg(test)]
mod tests;
