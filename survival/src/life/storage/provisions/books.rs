//! Books fill free slots after the established supplies, records and
//! smithing templates. Replay the original pool including its misses.
//! A draw can never pay both a book and a different prize.

use super::{Chest, ChestSource, Kind, Stack, mix, tickets};
use crate::enchant::Enchantments;
use std::ops::RangeInclusive;

fn ordinary(seed: u64) -> Enchantments {
    Enchantments::random_book(seed).0
}

fn book(marks: Enchantments) -> Option<Stack> {
    Stack::checked(403, marks.book_data()?, 1)
}

fn draw(
    slots: &mut Chest,
    roll: u64,
    rolls: (u64, u64),
    weight: u64,
    books: RangeInclusive<u64>,
    select: fn(u64) -> Enchantments,
) {
    let free = slots.iter_mut().filter(|s| s.is_none());
    let awarded = tickets(roll, rolls, weight).filter(|(ticket, _)| books.contains(ticket));
    for (slot, (_, detail)) in free.zip(awarded) {
        *slot = book(select(mix(detail)));
    }
}

// Only reached for the side rooms. City ticket 20..=22 requires
// Swift Sneak, which is not an available enchantment.
pub(in crate::life::storage) fn city(slots: &mut Chest, roll: u64) {
    draw(slots, roll, (5, 10), 87, 60..=64, ordinary);
}

pub(super) fn mansion(slots: &mut Chest, site: u64) {
    draw(slots, mix(site ^ 701), (1, 3), 107, 97..=106, ordinary);
}

pub(super) fn large_ruin(slots: &mut Chest, roll: u64) {
    // The single treasure draw uses the roll directly, just like its rod.
    if (1..=5).contains(&(roll % 23))
        && let Some(slot) = slots.iter_mut().find(|s| s.is_none())
    {
        *slot = book(ordinary(mix(roll >> 32)));
    }
}

pub(in crate::life::storage) fn add(slots: &mut Chest, site: u64, source: ChestSource) {
    use ChestSource::*;
    match source {
        Mine => draw(slots, mix(site ^ 421), (1, 1), 71, 51..=60, ordinary),
        Dungeon => draw(slots, mix(site ^ 421), (1, 3), 144, 134..=143, ordinary),
        Landmark(Kind::DesertPyramid) => {
            draw(slots, mix(site ^ 701), (2, 4), 247, 190..=209, ordinary)
        }
        Landmark(Kind::PillagerOutpost) => {
            draw(slots, mix(site ^ 287), (2, 3), 22, 21..=21, ordinary)
        }
        Landmark(Kind::JunglePyramid) => draw(
            slots,
            mix(site ^ 0x66_6f6f_6401),
            (2, 6),
            89,
            88..=88,
            Enchantments::levelled_book,
        ),
        // Only libraries are generated. Their independent pool has 10
        // book tickets after the ordinary book, paper, map and compass.
        Stronghold => draw(
            slots,
            mix(site ^ 403),
            (2, 10),
            52,
            42..=51,
            Enchantments::levelled_book,
        ),
        _ => {}
    }
}

#[cfg(test)]
mod tests;
