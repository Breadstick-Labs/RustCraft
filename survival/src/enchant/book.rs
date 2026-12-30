//! Keep Frost Walker I and II in the legacy values 0 and 1. Tagged
//! books use bits 4..5 for Frost Walker and 6..7 for Soul Speed.
//! Bits 0..3 hold fishing ranks. The anvil work tag stays separate.
use super::{Enchantments, FROST_WALKER, LUCK_OF_THE_SEA, LURE, SOUL_SPEED};

const TAGGED_BOOK: u64 = 1 << 8;

// A direct book code fits the Creative selector. Keep the original two
// formats canonical for all old ranks. Additional single ranks store the
// public spell number and grade in bits 3..8 and 0..2 respectively.
const SINGLE: u64 = 1 << 10;

// A mixed book has one digit per supported spell, from zero (absent) to
// that spell's maximum rank. Freeze their order and widths: all products
// fit in 51 bits. Bits 13..18 stay exclusively for the prior-work count.
const MIXED: u64 = 1 << 57;
const LOW: u64 = (1 << 13) - 1;
const GRADES: [(u8, u8); 26] = [
    (0, 4),
    (1, 4),
    (2, 4),
    (3, 4),
    (4, 4),
    (5, 3),
    (6, 1),
    (16, 5),
    (17, 5),
    (18, 5),
    (19, 2),
    (20, 2),
    (21, 3),
    (32, 5),
    (33, 1),
    (34, 3),
    (35, 3),
    (FROST_WALKER, 2),
    (LUCK_OF_THE_SEA, 3),
    (LURE, 3),
    (SOUL_SPEED, 3),
    (super::LUNGE, 3),
    (super::POWER, 5),
    (super::PUNCH, 2),
    (super::FLAME, 1),
    (super::INFINITY, 1),
];

fn direct(id: u8, rank: u8) -> u64 {
    SINGLE | (u64::from(id) << 3) | u64::from(rank)
}

impl Enchantments {
    /// Select a supported spell first and then one of its permitted ranks.
    pub(crate) fn book_grade(seed: u64, choices: &[u8]) -> (Self, u8, u8) {
        let len = choices.len() as u64;
        let id = choices[(seed % len) as usize];
        let rank = 1 + (seed / len % u64::from(super::MAX_RANK[usize::from(id)])) as u8;
        let mut spells = Self::default();
        spells.add(id, rank);
        (spells, id, rank)
    }

    /// Ordinary loot and new librarian offers share these supported
    /// enchantments. Preserve their order for existing merchant seeds.
    /// Soul Speed comes from a separate treasure pool.
    pub(crate) fn random_book(seed: u64) -> (Self, u8, u8) {
        use super::{FLAME, INFINITY, LUNGE, POWER, PUNCH};
        Self::book_grade(
            seed,
            &[
                FROST_WALKER,
                LUCK_OF_THE_SEA,
                LURE,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                16,
                17,
                18,
                19,
                20,
                21,
                32,
                33,
                34,
                35,
                LUNGE,
                POWER,
                PUNCH,
                FLAME,
                INFINITY,
            ],
        )
    }

    /// Jungle temples and stronghold libraries use a level-30 book, with
    /// the same power adjustment and repeated draws as ordinary equipment.
    pub(crate) fn levelled_book(seed: u64) -> Self {
        Self::draw_book(&mut super::Draw(seed), 30, true).expect("level 30 book")
    }

    /// Table books exclude treasure ranks. When several ranks are drawn,
    /// discard one at random before converting the rest into a stored book.
    pub(super) fn table_book(levels: u8, seed: u64) -> Option<Self> {
        let mut rng = super::Draw(seed);
        let selected = Self::draw_book(&mut rng, levels, false)?;
        let count = selected.names().count();
        if count == 1 {
            return Some(selected);
        }
        let discard = rng.below(count as u32) as usize;
        let mut kept = Self::default();
        for (i, (id, _)) in GRADES
            .into_iter()
            .filter(|&(id, _)| selected.level(id) != 0)
            .enumerate()
        {
            if i != discard {
                kept.add(id, selected.level(id));
            }
        }
        Some(kept)
    }

    /// The extra fishing and weapon ranks appear once each, with no
    /// duplicate Unbreaking ticket. Frost Walker is exclusive to loot here.
    fn draw_book(rng: &mut super::Draw, levels: u8, frost: bool) -> Option<Self> {
        use super::{
            BOW_BANDS, ENCHANTMENTS, EXTRA, FISHING, FISHING_BANDS, SPEAR_BANDS, launch, slot,
            table_choices, weapon_choice,
        };
        let power = rng.power(levels, 1);
        let mut choices = [None; GRADES.len()];
        table_choices(power, u64::MAX, launch::BANDS, &mut choices);
        table_choices(
            power,
            FISHING | if frost { 1 << FROST_WALKER } else { 0 },
            FISHING_BANDS,
            &mut choices,
        );
        let weapons = SPEAR_BANDS
            .iter()
            .chain(&BOW_BANDS)
            .filter(|&&(id, ..)| slot(id).is_none());
        let extra = &mut choices[ENCHANTMENTS.len() + EXTRA.len()..];
        for (choice, &band) in extra.iter_mut().zip(weapons) {
            *choice = weapon_choice(power, band);
        }
        rng.choose(power, &choices)
    }

    /// All historical books and each selectable single grade. Combinations
    /// can also arise from levelled loot and the anvil.
    pub(crate) fn books() -> impl Iterator<Item = (u64, Self)> {
        (0..TAGGED_BOOK * 2)
            .chain(super::ranks().map(|(id, rank)| direct(id, rank)))
            .filter_map(|code| Some((code, Self::from_book(code)?)))
    }

    pub(crate) fn from_book(data: u64) -> Option<Self> {
        let mut spells = Self::default();
        if data & MIXED != 0 {
            if data & (63 << 13) != 0 {
                return None;
            }
            let mut digits = (data & LOW) | (((data ^ MIXED) >> 19) << 13);
            let mut count = 0;
            for (id, cap) in GRADES {
                let radix = u64::from(cap) + 1;
                let rank = (digits % radix) as u8;
                digits /= radix;
                if rank != 0 {
                    if !spells.compatible(id) || !spells.accepts_extension(id) {
                        return None;
                    }
                    spells.add(id, rank);
                    count += 1;
                }
            }
            return (digits == 0 && count >= 2 && spells.legacy_code().is_none()).then_some(spells);
        }
        if data & !0x1ff == SINGLE {
            let id = (data >> 3 & 63) as u8;
            let rank = (data & 7) as u8;
            if !(1..=super::MAX_RANK[usize::from(id)]).contains(&rank) {
                return None;
            }
            spells.add(id, rank);
            return (spells.level(id) == rank && spells.legacy_code().is_none()).then_some(spells);
        }
        Self::legacy(data)
    }

    fn legacy(data: u64) -> Option<Self> {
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

    fn legacy_code(self) -> Option<u64> {
        let frost = u64::from(self.level(FROST_WALKER));
        let soul = u64::from(self.level(SOUL_SPEED));
        let fishing = u64::from(self.level(LURE)) << 2 | u64::from(self.level(LUCK_OF_THE_SEA));
        let data = if soul == 0 && fishing == 0 {
            frost.checked_sub(1)?
        } else {
            TAGGED_BOOK | (frost << 4) | (soul << 6) | fishing
        };
        (Self::legacy(data)? == self).then_some(data)
    }

    pub(crate) fn book_data(self) -> Option<u64> {
        if let Some(code) = self.legacy_code() {
            return Some(code);
        }
        let mut single = 0;
        let mut count = 0;
        let mut digits = 0;
        for (id, cap) in GRADES.into_iter().rev() {
            let rank = self.level(id);
            digits = digits * (u64::from(cap) + 1) + u64::from(rank);
            if rank != 0 {
                single = direct(id, rank);
                count += 1;
            }
        }
        let data = match count {
            0 => return None,
            1 => single,
            _ => MIXED | (digits & LOW) | ((digits >> 13) << 19),
        };
        (Self::from_book(data)? == self).then_some(data)
    }

    pub(crate) fn book_for(self, target: crate::Stack) -> Self {
        if target.id == 403 {
            return self;
        }
        let mut spells = Self::default();
        if target.durability().is_some() {
            for (id, _) in GRADES {
                let rank = self.level(id);
                if rank == 0 {
                    continue;
                }
                let mut one = Self::default();
                one.add(id, rank);
                if one.valid_on(target.id) {
                    spells.add(id, rank);
                }
            }
        }
        spells
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enchant::{LUNGE, PUNCH};

    #[test]
    fn table_books_keep_a_nonempty_encodable_subset_of_supported_non_treasure_ranks() {
        use crate::enchant::Draw;
        let mut seen = std::collections::BTreeSet::new();
        let mut mixed = 0;
        for levels in [1, 8, 16, 24, 30, 40, 50] {
            for seed in 0..256 {
                let initial = Enchantments::draw_book(&mut Draw(seed), levels, false).unwrap();
                let output = Enchantments::table_book(levels, seed).unwrap();
                let count = output.names().count();
                assert_eq!(count, initial.names().count().saturating_sub(1).max(1));
                assert!(
                    output
                        .names()
                        .all(|mark| initial.names().any(|m| m == mark))
                );
                assert_eq!(output.level(FROST_WALKER), 0);
                assert_eq!(output.level(SOUL_SPEED), 0);
                let code = output.book_data().unwrap();
                assert_eq!(Enchantments::from_book(code), Some(output));
                seen.extend(output.names().map(|(name, _)| name));
                mixed += usize::from(count > 1);
            }
        }
        assert!(mixed > 0);
        assert_eq!(seen.len(), GRADES.len() - 2);
    }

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
            assert_eq!(
                Enchantments::from_book(weapon.book_data().unwrap()),
                Some(weapon)
            );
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

#[cfg(test)]
mod grades;
