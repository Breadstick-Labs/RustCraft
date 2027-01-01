//! Keep Frost Walker I and II in the legacy values 0 and 1. Tagged
//! books use bits 4..5 for Frost Walker and 6..7 for Soul Speed.
//! Bits 0..3 hold fishing ranks. The anvil work tag stays separate.
use super::{Enchantments, FROST_WALKER, LUCK_OF_THE_SEA, LURE, SOUL_SPEED};

const TAGGED_BOOK: u64 = 1 << 8;

impl Enchantments {
    /// Every supported legacy or tagged book, without anvil history.
    pub(crate) fn books() -> impl Iterator<Item = (u64, Self)> {
        (0..TAGGED_BOOK * 2).filter_map(|code| Some((code, Self::from_book(code)?)))
    }

    pub(crate) fn from_book(data: u64) -> Option<Self> {
        let mut spells = Self::default();
        if data <= 1 {
            spells.add(FROST_WALKER, 1 + data as u8);
        } else {
            let frost = ((data >> 4) & 3) as u8;
            let soul = ((data >> 6) & 3) as u8;
            if data & !0xff != TAGGED_BOOK || frost == 3 || (soul == 0 && data & 15 == 0) {
                return None;
            }
            spells.add(FROST_WALKER, frost);
            spells.add(SOUL_SPEED, soul);
            spells.add(LURE, ((data >> 2) & 3) as u8);
            spells.add(LUCK_OF_THE_SEA, (data & 3) as u8);
        }
        Some(spells)
    }

    pub(crate) fn book_data(self) -> Option<u64> {
        let frost = u64::from(self.level(FROST_WALKER));
        let soul = u64::from(self.level(SOUL_SPEED));
        let fishing = u64::from(self.level(LURE)) << 2 | u64::from(self.level(LUCK_OF_THE_SEA));
        let data = if soul == 0 && fishing == 0 {
            frost.checked_sub(1)?
        } else {
            TAGGED_BOOK | (frost << 4) | (soul << 6) | fishing
        };
        (Self::from_book(data)? == self).then_some(data)
    }

    // Apply only the ranks accepted by the receiving tool or armor.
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
            spells.add(SOUL_SPEED, self.level(SOUL_SPEED));
        }
        spells
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enchant::{LUNGE, PUNCH};

    #[test]
    fn mixed_boot_books_do_not_alias_weapons() {
        for id in [LUNGE, PUNCH] {
            let mut weapon = Enchantments::default();
            weapon.add(id, 2);
            let mut boots = Enchantments::default();
            boots.add(SOUL_SPEED, 2);
            boots.add(FROST_WALKER, 2);
            assert_eq!(weapon.level(SOUL_SPEED), 0);
            assert_eq!(boots.level(id), 0);
            assert_eq!(weapon.book_data(), None);
            assert_eq!(weapon.merge(boots), None);
            assert_eq!(boots.merge(weapon), None);
            assert_eq!(boots.grinding_power(), 40);
            weapon.add(id, 0);
            assert_eq!(weapon, Enchantments::default());
        }
    }

    #[test]
    fn mixed_books_keep_fishing_and_boot_ranks_separate() {
        use crate::Stack;
        for data in 0..1024u64 {
            let frost = ((data >> 4) & 3) as u8;
            let soul = ((data >> 6) & 3) as u8;
            let tagged = (256..512).contains(&data) && frost < 3 && (data & 15 != 0 || soul != 0);
            let parsed = Enchantments::from_book(data);
            assert_eq!(parsed.is_some(), data < 2 || tagged, "{data:#x}");
            if let Some(all) = parsed {
                assert_eq!(all.book_data(), Some(data));
                let boots = all.book_for(Stack::one(313));
                let rod = all.book_for(Stack::one(346));
                assert_eq!(
                    boots.level(FROST_WALKER),
                    if data < 2 { 1 + data as u8 } else { frost }
                );
                assert_eq!(boots.level(SOUL_SPEED), soul);
                assert_eq!(rod.level(LURE), (data >> 2 & 3) as u8);
                assert_eq!(
                    rod.level(LUCK_OF_THE_SEA),
                    if data < 2 { 0 } else { (data & 3) as u8 }
                );
                for id in [SOUL_SPEED, FROST_WALKER] {
                    assert_eq!(rod.level(id), 0);
                }
                for id in [LUCK_OF_THE_SEA, LURE] {
                    assert_eq!(boots.level(id), 0);
                }
                for (id, spells) in [(313, boots), (346, rod), (403, all)] {
                    let mut item = Stack::one(id);
                    item.enchant(spells);
                    assert!(item.valid(), "{item:?}");
                    assert_eq!(item.spells(), spells);
                }
            }
        }
    }
}
