//! Player leather stores exact RGB, including black. The much smaller
//! 16-bit worn appearance uses the nearest dye in the loom palette.
//!
//! Bit 63 would be Fortune IV on an old stack, impossible on any leather.
//! Leave the anvil and trim fields untouched. The four protection spells
//! exclude each other. A helmet has Respiration and Aqua Affinity where
//! boots have Feather Falling. This leaves 24 bits for the color.
//!
//!   0..7    wear (longest lasting leather has 80 uses)
//!   7..9    Unbreaking
//!   9..13   original boot tag, zero on the other three pieces
//!  13..18   1 for no protection, 2..=17 for a kind and rank
//!  18..21   helmet or boot ranks
//!  21..34   low 13 RGB bits
//!  34..52   original prior work and trim bits
//!  52..63   high 11 RGB bits
//!  63       dyed leather

use super::Stack;
use crate::enchant::Enchantments;

const DYED: u64 = 1 << 63;
const PROTECTIONS: [u8; 4] = [0, 1, 3, 4];
const DECORATION: u64 = 0x3ffff << 34;
const BOOTS: u64 = 15 << 9;

impl Stack {
    pub(super) fn dyed_leather(self) -> bool {
        matches!(self.id, 298..=301) && self.meta & DYED != 0
    }

    pub(super) fn leather_color(self) -> [u8; 3] {
        let rgb = (self.meta >> 21 & 0x1fff) | ((self.meta >> 52 & 0x7ff) << 13);
        let [_, r, g, b] = (rgb as u32).to_be_bytes();
        [r, g, b]
    }

    pub fn leather_tint(self) -> Option<[u8; 3]> {
        (self.dyed_leather() && self.valid()).then(|| self.leather_color())
    }

    /// Return to the original layout before applying any ordinary gear rules.
    /// Malformed work, trim and wear still pass through normal validation.
    pub(crate) fn without_leather_tint(self) -> Option<Self> {
        if !self.dyed_leather() {
            return None;
        }
        match (self.id, (self.meta & BOOTS) >> 9) {
            (_, 0) | (301, 1..=10 | 12) => {}
            _ => return None,
        }
        let protection = (self.meta >> 13 & 31) as u8;
        let mut ranks = Enchantments::default();
        match protection {
            1 => {}
            2..=17 => {
                let code = protection - 2;
                ranks.add(PROTECTIONS[usize::from(code / 4)], code % 4 + 1);
            }
            _ => return None,
        }
        match (self.id, (self.meta >> 18 & 7) as u8) {
            (298, extra) => {
                ranks.add(5, extra & 3);
                ranks.add(6, extra >> 2);
            }
            (301, feather @ 0..=4) => ranks.add(2, feather),
            (_, 0) => {}
            _ => return None,
        }
        ranks.add(34, (self.meta >> 7 & 3) as u8);
        Some(Self {
            meta: (self.meta & (DECORATION | BOOTS | 127)) | (ranks.0 << 13),
            ..self
        })
    }

    /// The caller validates the source. Recoloring never touches wear or work.
    pub(super) fn paint_leather(mut self, rgb: u64) -> Self {
        let ranks = self.spells();
        let protection = PROTECTIONS
            .iter()
            .enumerate()
            .find_map(|(i, &id)| {
                let rank = ranks.level(id);
                (rank != 0).then_some(1 + i as u64 * 4 + u64::from(rank))
            })
            .unwrap_or(1);
        let extra = match self.id {
            298 => ranks.level(5) | (ranks.level(6) << 2),
            301 => ranks.level(2),
            _ => 0,
        };
        self.meta = DYED
            | (self.meta & (DECORATION | BOOTS | 127))
            | (u64::from(ranks.level(34)) << 7)
            | (protection << 13)
            | (u64::from(extra) << 18)
            | ((rgb & 0x1fff) << 21)
            | ((rgb >> 13) << 52);
        self
    }
}

#[cfg(test)]
mod tests;
