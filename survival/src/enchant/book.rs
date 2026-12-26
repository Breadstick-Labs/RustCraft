//! Book metadata lives below the untouched anvil work tag.
//! Legacy 0/1 mean Frost Walker I/II. Only books with a fishing rank
//! use the new tag, followed by three two-bit ranks in bits 0..5.
use super::{Enchantments, FROST_WALKER, LUCK_OF_THE_SEA, LURE};

const FISHING_BOOK: u64 = 1 << 8;

impl Enchantments {
    pub(crate) fn from_book(data: u64) -> Option<Self> {
        let mut spells = Self::default();
        if data <= 1 {
            spells.add(FROST_WALKER, 1 + data as u8);
        } else {
            let frost = ((data >> 4) & 3) as u8;
            if data & !63 != FISHING_BOOK || frost == 3 || data & 15 == 0 {
                return None;
            }
            spells.add(FROST_WALKER, frost);
            spells.add(LURE, ((data >> 2) & 3) as u8);
            spells.add(LUCK_OF_THE_SEA, (data & 3) as u8);
        }
        Some(spells)
    }

    pub(crate) fn book_data(self) -> Option<u64> {
        let frost = u64::from(self.level(FROST_WALKER));
        let fishing = u64::from(self.level(LURE)) << 2 | u64::from(self.level(LUCK_OF_THE_SEA));
        let data = if fishing == 0 {
            frost.checked_sub(1)?
        } else {
            FISHING_BOOK | (frost << 4) | fishing
        };
        (Self::from_book(data)? == self).then_some(data)
    }

    // On mixed books, apply and charge for the target's ranks only.
    pub(crate) fn book_for(self, target: crate::Stack) -> Self {
        let mut spells = Self::default();
        if target.id == 403 {
            return self;
        }
        if target.id == 346 {
            spells.add(LURE, self.level(LURE));
            spells.add(LUCK_OF_THE_SEA, self.level(LUCK_OF_THE_SEA));
        } else if target.armor_slot() == Some(3) {
            spells.add(FROST_WALKER, self.level(FROST_WALKER));
        }
        spells
    }
}
