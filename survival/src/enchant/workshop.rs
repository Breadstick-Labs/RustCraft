use super::{Enchantments, FROST_WALKER, LUCK_OF_THE_SEA, LURE, launch, spells};

impl Enchantments {
    pub(crate) fn merge(mut self, other: Self) -> Option<(Self, u8)> {
        let mut cost = 0u8;
        let mut conflict = false;
        let mut accepted = false;
        for (slot, (id, _)) in spells().enumerate() {
            let donor = other.rank(slot);
            if donor == 0 {
                continue;
            }
            let old = self.rank(slot);
            if old == 0 && !self.compatible(id) {
                conflict = true;
                cost = cost.saturating_add(1);
                continue;
            }
            let max = match id {
                FROST_WALKER => 2,
                LURE | LUCK_OF_THE_SEA => 3,
                _ => launch::BANDS.iter().rev().find(|band| band.0 == id)?.1,
            };
            let rank = (if old == donor {
                old + 1
            } else {
                old.max(donor)
            })
            .min(max);
            if rank < old {
                return None;
            }
            self.0 &= !(7 << (slot * 3));
            self.add(id, rank);
            let multiplier = match id {
                0 | 16 | 32 => 1,
                1 | 2 | 4 | 17..=19 | 34 => 2,
                33 => 8,
                _ => 4,
            };
            cost = cost.saturating_add(multiplier * rank);
            accepted = true;
        }
        (!conflict || accepted).then_some((self, cost))
    }

    // Modern minimum costs differ from the launch enchanting table bands.
    pub(crate) fn grinding_power(self) -> u32 {
        spells()
            .enumerate()
            .map(|(slot, (id, _))| {
                let rank = self.rank(slot);
                if rank == 0 {
                    return 0;
                }
                let (base, step) = match id {
                    0 | 16 => (1, 11),
                    1 => (10, 8),
                    2 => (5, 6),
                    3 | 17 | 18 | 34 => (5, 8),
                    4 => (3, 6),
                    5 | FROST_WALKER => (10, 10),
                    6 => (1, 0),
                    19 => (5, 20),
                    20 => (10, 20),
                    21 | 35 | LURE | LUCK_OF_THE_SEA => (15, 9),
                    32 => (1, 10),
                    33 => (15, 0),
                    _ => return 0,
                };
                base + step * u32::from(rank - 1)
            })
            .sum()
    }
}
