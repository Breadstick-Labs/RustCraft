use super::{
    Enchantments, FLAME, FROST_WALKER, INFINITY, LUCK_OF_THE_SEA, LUNGE, LURE, MAX_RANK, POWER,
    PUNCH, SOUL_SPEED, spells,
};

impl Enchantments {
    pub(crate) fn merge(self, other: Self) -> Option<(Self, u8)> {
        self.combine(other, false)
    }

    pub(crate) fn merge_book(self, other: Self) -> Option<(Self, u8)> {
        self.combine(other, true)
    }

    fn combine(mut self, other: Self, book: bool) -> Option<(Self, u8)> {
        let mut cost = 0u8;
        let mut conflict = false;
        let mut accepted = false;
        for (id, _) in spells() {
            let donor = other.level(id);
            if donor == 0 {
                continue;
            }
            if !self.accepts_extension(id) {
                return None;
            }
            let old = self.level(id);
            if old == 0 && !self.compatible(id) {
                conflict = true;
                cost = cost.saturating_add(1);
                continue;
            }
            let max = MAX_RANK[usize::from(id)];
            let rank = (if old == donor {
                old + 1
            } else {
                old.max(donor)
            })
            .min(max);
            if rank < old {
                return None;
            }
            self.add(id, rank);
            let multiplier = match id {
                0 | 16 | 32 | POWER => 1,
                1 | 2 | 4 | 17..=19 | 34 | LUNGE => 2,
                33 | INFINITY | SOUL_SPEED => 8,
                _ => 4,
            };
            // A book halves the multiplier with a minimum of one level
            // per rank, even for Protection, Sharpness, Efficiency and Power.
            let price = if book {
                (multiplier / 2).max(1)
            } else {
                multiplier
            };
            cost = cost.saturating_add(price * rank);
            accepted = true;
        }
        (!conflict || accepted).then_some((self, cost))
    }

    // Modern minimum costs differ from the launch enchanting table bands.
    pub(crate) fn grinding_power(self) -> u32 {
        spells()
            .map(|(id, _)| {
                let rank = self.level(id);
                if rank == 0 {
                    return 0;
                }
                let (base, step) = match id {
                    0 | 16 => (1, 11),
                    1 => (10, 8),
                    2 => (5, 6),
                    3 | 17 | 18 | 34 | LUNGE => (5, 8),
                    4 => (3, 6),
                    5 | FROST_WALKER | SOUL_SPEED => (10, 10),
                    6 => (1, 0),
                    19 => (5, 20),
                    20 => (10, 20),
                    21 | 35 | LURE | LUCK_OF_THE_SEA => (15, 9),
                    32 | POWER => (1, 10),
                    PUNCH => (12, 20),
                    FLAME | INFINITY => (20, 0),
                    33 => (15, 0),
                    _ => return 0,
                };
                base + step * u32::from(rank - 1)
            })
            .sum()
    }
}
