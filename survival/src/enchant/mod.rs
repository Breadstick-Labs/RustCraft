//! Table offers use the value distributions and equipment eligibility of Java 1.0.
mod launch;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Enchantments(pub u64);

const IDS: [u8; 17] = [0, 1, 2, 3, 4, 5, 6, 16, 17, 18, 19, 20, 21, 32, 33, 34, 35];
impl Enchantments {
    pub fn level(self, id: u8) -> u8 {
        IDS.binary_search(&id)
            .map_or(0, |i| ((self.0 >> (i * 3)) & 7) as u8)
    }
    pub fn names(self) -> impl Iterator<Item = (&'static str, u8)> {
        const LABELS: [&str; 17] = [
            "Protection",
            "Fire Protection",
            "Feather Falling",
            "Blast Protection",
            "Projectile Protection",
            "Respiration",
            "Aqua Affinity",
            "Sharpness",
            "Smite",
            "Bane of Arthropods",
            "Knockback",
            "Fire Aspect",
            "Looting",
            "Efficiency",
            "Silk Touch",
            "Unbreaking",
            "Fortune",
        ];
        IDS.into_iter().zip(LABELS).filter_map(move |(id, name)| {
            let level = self.level(id);
            (level > 0).then_some((name, level))
        })
    }
    fn add(&mut self, id: u8, level: u8) {
        if let Ok(i) = IDS.binary_search(&id) {
            self.0 |= u64::from(level) << (i * 3);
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

pub fn offers(seed: u64, shelves: u8) -> [u8; 3] {
    let mut rng = Draw(seed);
    std::array::from_fn(|i| {
        let row = launch::OFFERS[usize::from(shelves.min(30)) * 3 + i];
        let mut choice = rng.below(row.iter().map(|t| u32::from(t.1)).sum());
        for &(level, weight) in row {
            if choice < u32::from(weight) {
                return level;
            }
            choice -= u32::from(weight);
        }
        unreachable!("each offer distribution has positive weight")
    })
}

pub fn roll(id: u16, levels: u8, seed: u64) -> Option<Enchantments> {
    if levels == 0 {
        return None;
    }
    let i = launch::EQUIPMENT.binary_search_by_key(&id, |v| v.0).ok()?;
    let (_, quality, mask) = launch::EQUIPMENT[i];
    let mut rng = Draw(seed);
    let bonus = u32::from(quality) / 4 + 1;
    let base = u32::from(levels) + 1 + rng.below(bonus) + rng.below(bonus);
    let pct = 85 + rng.below(16) + rng.below(16);
    let mut power = ((base * pct + 50) / 100).max(1);
    let mut candidates = [None; 17];
    for &(ench, rank, weight, min, max) in launch::BANDS {
        if (mask & (1u64 << ench)) != 0 && (u32::from(min)..=u32::from(max)).contains(&power) {
            let index = IDS.binary_search(&ench).unwrap();
            candidates[index] = Some((ench, rank, weight));
        }
    }
    let mut out = Enchantments::default();
    loop {
        let weights: u32 = candidates
            .iter()
            .flatten()
            .filter(|p| out.compatible(p.0))
            .map(|v| u32::from(v.2))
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
    fn costs_cap_at_thirty_shelves_and_rarely_offer_fifty() {
        assert_eq!(offers(15, 30), offers(15, 255));
        assert!(launch::OFFERS[92].contains(&(50, 1)));
        assert!(launch::OFFERS[0].iter().all(|(l, _)| *l < 10));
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
