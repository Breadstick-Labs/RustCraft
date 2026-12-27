//! Static data produced by the offline Blockbench bridge. The game has
//! no model file parser. One local affine transform per box is sufficient
//! because the reusable motion kernel owns its animated attachment.
mod goat;
use super::{
    BoxKey,
    uv::{Face, Rect},
};
pub(crate) use goat::PARTS as GOAT_BEARD;

pub(crate) struct Imported {
    pub name: &'static str,
    pub key: BoxKey,
    pub pivot: [i16; 3],
    pub rest: [[f32; 4]; 3],
    pub faces: [[u16; 4]; 6],
}

impl Imported {
    pub(crate) fn place(&self, pos: [f32; 3], at: [f32; 3], unit: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = std::array::from_fn(|i| (pos[i] - at[i]) / unit[i]);
        std::array::from_fn(|i| {
            let [a, b, c, d] = self.rest[i];
            at[i] + unit[i] * (a * x + b * y + c * z + d)
        })
    }

    pub(crate) fn texel(&self, face: Face, [x, y]: [u16; 2], mut corner: [u16; 2]) -> [u16; 2] {
        let [u, v, s, t] = self.faces[face as usize];
        if s < u {
            corner[0] ^= 1;
        }
        if t < v {
            corner[1] ^= 1;
        }
        Rect([x + u.min(s), y + v.min(t), u.abs_diff(s), v.abs_diff(t)]).texel(corner)
    }
}
