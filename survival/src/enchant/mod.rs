//! Java 1.0 table offers with a separate modern roll for fishing rods.
mod book;
mod costs;
mod launch;
#[cfg(test)]
mod validation;
mod workshop;

pub use costs::offers;
use serde::{Deserialize, Serialize};

// Three bits per rank in the existing save format. Keep IDs in this order.
const ENCHANTMENTS: [(u8, &str); 17] = [
    (0, "Protection"),
    (1, "Fire Protection"),
    (2, "Feather Falling"),
    (3, "Blast Protection"),
    (4, "Projectile Protection"),
    (5, "Respiration"),
    (6, "Aqua Affinity"),
    (16, "Sharpness"),
    (17, "Smite"),
    (18, "Bane of Arthropods"),
    (19, "Knockback"),
    (20, "Fire Aspect"),
    (21, "Looting"),
    (32, "Efficiency"),
    (33, "Silk Touch"),
    (34, "Unbreaking"),
    (35, "Fortune"),
];

// Item-specific ranks follow the 17 saved ranks in memory only. Keep the
// table's sorted launch registry and its draw order unchanged.
pub const FROST_WALKER: u8 = 9;
pub const LUCK_OF_THE_SEA: u8 = 61;
pub const LURE: u8 = 62;
const FISHING: u64 = (1 << LURE) | (1 << LUCK_OF_THE_SEA);
const EXTRA: [(u8, &str); 3] = [
    (FROST_WALKER, "Frost Walker"),
    (LUCK_OF_THE_SEA, "Luck of the Sea"),
    (LURE, "Lure"),
];

// (enchantment, level, weight, minimum power, maximum power)
type Band = (u8, u8, u8, u8, u8);
const FISHING_BANDS: &[Band] = &[
    (FROST_WALKER, 1, 2, 10, 25),
    (FROST_WALKER, 2, 2, 20, 35),
    (34, 1, 5, 5, 55),
    (34, 2, 5, 13, 63),
    (34, 3, 5, 21, 71),
    (LUCK_OF_THE_SEA, 1, 2, 15, 65),
    (LUCK_OF_THE_SEA, 2, 2, 24, 74),
    (LUCK_OF_THE_SEA, 3, 2, 33, 83),
    (LURE, 1, 2, 15, 65),
    (LURE, 2, 2, 24, 74),
    (LURE, 3, 2, 33, 83),
];

fn spells() -> impl Iterator<Item = (u8, &'static str)> {
    ENCHANTMENTS.into_iter().chain(EXTRA)
}

fn slot(id: u8) -> Option<usize> {
    ENCHANTMENTS
        .binary_search_by_key(&id, |&(key, _)| key)
        .ok()
        .or_else(|| {
            EXTRA
                .iter()
                .position(|&(key, _)| key == id)
                .map(|i| ENCHANTMENTS.len() + i)
        })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Enchantments(pub u64);

impl Enchantments {
    fn rank(self, slot: usize) -> u8 {
        ((self.0 >> (slot * 3)) & 7) as u8
    }

    pub fn level(self, id: u8) -> u8 {
        slot(id).map_or(0, |index| self.rank(index))
    }

    pub fn names(self) -> impl Iterator<Item = (&'static str, u8)> {
        spells().enumerate().filter_map(move |(index, (_, name))| {
            let level = self.rank(index);
            (level > 0).then_some((name, level))
        })
    }

    pub(crate) fn add(&mut self, id: u8, level: u8) {
        if let Some(index) = slot(id) {
            self.0 |= u64::from(level) << (index * 3);
        }
    }

    fn compatible(self, id: u8) -> bool {
        self.level(id) == 0
            && !launch::EXCLUDES
                .iter()
                .any(|&(a, b)| (id == a && self.level(b) != 0) || (id == b && self.level(a) != 0))
    }
}

struct Draw(u64);

impl Draw {
    fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut v = self.0;
        v = (v ^ (v >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        v = (v ^ (v >> 27)).wrapping_mul(0x94d049bb133111eb);
        (((v ^ (v >> 31)) >> 32) as u32) % n
    }
}

pub fn roll(id: u16, levels: u8, seed: u64) -> Option<Enchantments> {
    if levels == 0 {
        return None;
    }
    // Turtle shells and iron helmets share both enchantability (9)
    // and the eligible armor and breathing enchantments.
    let equipment = if id == crate::alchemy::SHELL { 306 } else { id };
    let (quality, mask, bands) = if equipment == 346 {
        (1, FISHING | (1 << 34), FISHING_BANDS)
    } else {
        let i = launch::EQUIPMENT
            .binary_search_by_key(&equipment, |v| v.0)
            .ok()?;
        let (_, quality, mask) = launch::EQUIPMENT[i];
        (quality, mask, launch::BANDS)
    };
    roll_bands(levels, seed, quality, mask, bands)
}

/// The fishing book supports Frost Walker, Luck of the Sea and Lure.
/// Keep it separate from rods and from enchanting-table offers.
pub(crate) fn fishing_book(seed: u64) -> Enchantments {
    roll_bands(30, seed, 1, FISHING | (1 << FROST_WALKER), FISHING_BANDS)
        .expect("level 30 fishing book")
}

fn roll_bands(
    levels: u8,
    seed: u64,
    quality: u8,
    mask: u64,
    bands: &[Band],
) -> Option<Enchantments> {
    let mut rng = Draw(seed);
    let bonus = u32::from(quality) / 4 + 1;
    let base = u32::from(levels) + 1 + rng.below(bonus) + rng.below(bonus);
    let pct = 85 + rng.below(16) + rng.below(16);
    let mut power = ((base * pct + 50) / 100).max(1);
    let mut candidates = [None; ENCHANTMENTS.len() + EXTRA.len()];
    for &(ench, rank, weight, min, max) in bands {
        if (mask & (1u64 << ench)) != 0 && (u32::from(min)..=u32::from(max)).contains(&power) {
            let index = slot(ench).expect("registered enchantment");
            candidates[index] = Some((ench, rank, weight));
        }
    }
    let mut out = Enchantments::default();
    loop {
        let weights: u32 = candidates
            .iter()
            .flatten()
            .filter(|&&(id, _, _)| out.compatible(id))
            .map(|&(_, _, weight)| u32::from(weight))
            .sum();
        if weights == 0 {
            break;
        }
        let mut ticket = rng.below(weights);
        for &(ench, rank, weight) in candidates.iter().flatten() {
            if !out.compatible(ench) {
                continue;
            }
            if ticket < u32::from(weight) {
                out.add(ench, rank);
                break;
            }
            ticket -= u32::from(weight);
        }
        if rng.below(50) > power {
            break;
        }
        power /= 2;
    }
    (out.0 != 0).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_level_slots_keep_their_ids_and_names() {
        let value = Enchantments(3 | (5 << 21) | (2 << 48));
        assert_eq!(value.level(0), 3);
        assert_eq!(value.level(16), 5);
        assert_eq!(value.level(35), 2);
        assert_eq!(value.level(7), 0);
        assert_eq!(
            value.names().collect::<Vec<_>>(),
            [("Protection", 3), ("Sharpness", 5), ("Fortune", 2)]
        );
    }

    #[test]
    fn registry_order_supports_binary_search_and_band_selection() {
        assert!(ENCHANTMENTS.windows(2).all(|p| p[0].0 < p[1].0));
        assert!(launch::EQUIPMENT.windows(2).all(|p| p[0].0 < p[1].0));
        assert!(launch::BANDS.windows(2).all(|p| p[0] < p[1]));
        for &(id, rank, weight, min, max) in launch::BANDS {
            assert!(slot(id).is_some() && rank <= 7 && weight > 0 && min <= max);
        }
    }

    #[test]
    fn original_table_accepts_diamond_tools_but_no_bows() {
        assert_eq!(roll(261, 30, 100), None);
        for seed in 0..2048 {
            let sword = roll(276, 24, seed).unwrap();
            assert!(sword.level(16) == 0 || (sword.level(17) == 0 && sword.level(18) == 0));
            assert!(sword.level(17) == 0 || sword.level(18) == 0);
            assert_eq!(sword.level(32), 0);
        }
    }
}
