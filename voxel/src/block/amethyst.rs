//! Four growth stages per outward normal, dry poses followed by wet poses.
use super::{Block, rod::FACING};

const FIRST: usize = Block::SmallAmethystBud as usize;
const STAGES: usize = 4;
const WET: usize = FACING.len() * STAGES;
const _: () = assert!(Block::WetAmethystClusterWest as usize + 1 == FIRST + 2 * WET);

impl Block {
    /// Outward direction from the supporting face to the crystal's tip.
    pub const fn amethyst_facing(self) -> Option<[i32; 3]> {
        let i = (self as usize).wrapping_sub(FIRST);
        if i < 2 * WET {
            Some(FACING[i % WET / STAGES])
        } else {
            None
        }
    }

    pub(crate) const fn wet_amethyst(self) -> bool {
        (self as usize).wrapping_sub(FIRST + WET) < WET
    }

    pub(super) fn amethyst_water(self, wet: bool) -> Self {
        let i = (self as usize - FIRST) % WET;
        Self::ALL[FIRST + i + usize::from(wet) * WET]
    }

    pub(super) fn amethyst_attached(self, support: [i32; 3]) -> Option<Self> {
        let side = FACING.iter().position(|&d| d.map(|v| -v) == support)?;
        let stage = (self as usize - FIRST) % STAGES;
        Some(Self::ALL[FIRST + side * STAGES + stage].amethyst_water(self.wet_amethyst()))
    }
}
