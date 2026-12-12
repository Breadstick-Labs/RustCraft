//! The three offer slots scale the same base distribution differently.
//! Keep one random draw per slot so saved seeds reproduce the same offers.

use super::Draw;

const MAX_SHELVES: usize = 30;
const MAX_LEVEL: usize = 5 + MAX_SHELVES + MAX_SHELVES / 2;

// Each combination of a 1..=5 roll and two shelf bonuses is equally likely.
// The entry at level - 1 counts the tickets for that level or below.
const fn distribution(shelves: usize) -> [u16; MAX_LEVEL] {
    let mut counts = [0; MAX_LEVEL];
    let mut bonus = 0;
    while bonus <= shelves {
        let mut extra = 0;
        while extra <= shelves / 2 {
            let mut roll = 1;
            while roll <= 5 {
                counts[roll + bonus + extra - 1] += 1;
                roll += 1;
            }
            extra += 1;
        }
        bonus += 1;
    }
    let mut index = 1;
    while index < MAX_LEVEL {
        counts[index] += counts[index - 1];
        index += 1;
    }
    counts
}

static CUMULATIVE: [[u16; MAX_LEVEL]; MAX_SHELVES + 1] = {
    let mut rows = [[0; MAX_LEVEL]; MAX_SHELVES + 1];
    let mut shelves = 0;
    while shelves <= MAX_SHELVES {
        rows[shelves] = distribution(shelves);
        shelves += 1;
    }
    rows
};

fn base_level(row: &[u16; MAX_LEVEL], ticket: u16) -> u8 {
    1 + row.partition_point(|&end| end <= ticket) as u8
}

/// Returns the level cost of each slot from top to bottom.
pub fn offers(seed: u64, shelves: u8) -> [u8; 3] {
    let row = &CUMULATIVE[usize::from(shelves).min(MAX_SHELVES)];
    let tickets = u32::from(row[MAX_LEVEL - 1]);
    let mut rng = Draw(seed);
    let mut draw = || base_level(row, rng.below(tickets) as u16);
    [1 + draw() / 2, 1 + 2 * draw() / 3, draw()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ticket_selects_the_corresponding_sorted_roll() {
        for (shelves, row) in CUMULATIVE.iter().enumerate() {
            let mut outcomes = Vec::new();
            for roll in 1..=5 {
                for bonus in 0..=shelves {
                    for extra in 0..=shelves / 2 {
                        outcomes.push((roll + bonus + extra) as u8);
                    }
                }
            }
            outcomes.sort_unstable();
            assert_eq!(usize::from(row[MAX_LEVEL - 1]), outcomes.len());
            for (ticket, expected) in outcomes.into_iter().enumerate() {
                assert_eq!(base_level(row, ticket as u16), expected);
            }
        }
    }

    #[test]
    fn seeded_offers_match_the_original_weighted_tables() {
        assert_eq!(offers(0, 0), [3, 4, 5]);
        assert_eq!(offers(1, 1), [3, 4, 1]);
        assert_eq!(offers(64, 9), [6, 9, 11]);
        assert_eq!(offers(999, 17), [10, 15, 13]);
        assert_eq!(offers(u64::MAX, 30), [15, 25, 4]);
        assert_eq!(offers(1682, 30), [16, 15, 50]);
        assert_eq!(offers(1682, 255), offers(1682, 30));
    }
}
