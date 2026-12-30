//! Java 1.0 table offers and separate modern rolls for fishing, spears and spawned bows.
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
pub const SOUL_SPEED: u8 = 11;
pub const LUNGE: u8 = 41;
pub const POWER: u8 = 48;
pub const PUNCH: u8 = 49;
pub const FLAME: u8 = 50;
pub const INFINITY: u8 = 51;
pub const LUCK_OF_THE_SEA: u8 = 61;
pub const LURE: u8 = 62;
const FISHING: u64 = (1 << LURE) | (1 << LUCK_OF_THE_SEA);
const EXTRA: [(u8, &str); 4] = [
    (FROST_WALKER, "Frost Walker"),
    (LUCK_OF_THE_SEA, "Luck of the Sea"),
    (LURE, "Lure"),
    (SOUL_SPEED, "Soul Speed"),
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
    ENCHANTMENTS.into_iter().chain(EXTRA).chain([
        (LUNGE, "Lunge"),
        (POWER, "Power"),
        (PUNCH, "Punch"),
        (FLAME, "Flame"),
        (INFINITY, "Infinity"),
    ])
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
    // Frost Walker only needs bits 51 and 52. Bit 53 distinguishes weapon
    // ranks from the fishing and Soul Speed ranks in bits 54 and above. Only the original
    // 51 bits are copied directly into a stack, so no save tags change.
    const WEAPON: u64 = 1 << 53;

    fn field(self, id: u8) -> Option<(usize, u64)> {
        let weapon = self.0 & Self::WEAPON != 0;
        Some(match id {
            FROST_WALKER => (51, 3),
            SOUL_SPEED | LUCK_OF_THE_SEA | LURE if weapon => return None,
            SOUL_SPEED => (60, 3),
            LUNGE | POWER | PUNCH | FLAME | INFINITY if !weapon => return None,
            LUNGE => (54, 7),
            POWER => (57, 7),
            PUNCH => (60, 3),
            FLAME => (62, 1),
            INFINITY => (63, 1),
            _ => (slot(id)? * 3, 7),
        })
    }

    pub fn level(self, id: u8) -> u8 {
        self.field(id)
            .map_or(0, |(shift, mask)| ((self.0 >> shift) & mask) as u8)
    }

    pub fn names(self) -> impl Iterator<Item = (&'static str, u8)> {
        spells().filter_map(move |(id, name)| {
            let level = self.level(id);
            (level > 0).then_some((name, level))
        })
    }

    // Books can combine both boot ranks and both fishing ranks. Weapons
    // cannot accept book ranks or another weapon type's special ranks.
    fn accepts_extension(self, id: u8) -> bool {
        if self.0 >> 51 == 0 {
            return true;
        }
        let weapon = self.0 & Self::WEAPON != 0;
        match id {
            FROST_WALKER | SOUL_SPEED | LUCK_OF_THE_SEA | LURE => !weapon,
            LUNGE => weapon && self.bow_ranks() == 0,
            POWER | PUNCH | FLAME | INFINITY => weapon && self.level(LUNGE) == 0,
            _ => true,
        }
    }

    pub(crate) fn add(&mut self, id: u8, level: u8) {
        if level != 0 {
            if !self.accepts_extension(id) {
                return;
            }
            if matches!(id, LUNGE | POWER | PUNCH | FLAME | INFINITY) {
                self.0 |= Self::WEAPON;
            }
        }
        if let Some((shift, mask)) = self.field(id) {
            self.0 = (self.0 & !(mask << shift)) | ((u64::from(level) & mask) << shift);
            if self.0 >> 54 == 0 {
                self.0 &= !Self::WEAPON;
            }
        }
    }

    pub(crate) fn bow_ranks(self) -> u64 {
        if self.0 & Self::WEAPON == 0 {
            return 0;
        }
        self.0 >> 57
    }

    pub(crate) fn add_bow_ranks(&mut self, bits: u64) {
        self.add(POWER, (bits & 7) as u8);
        self.add(PUNCH, ((bits >> 3) & 3) as u8);
        self.add(FLAME, ((bits >> 5) & 1) as u8);
        self.add(INFINITY, ((bits >> 6) & 1) as u8);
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
    generate(id, levels, seed, false)
}

/// Additional Fields table offers. Other rolls retain their existing
/// eligibility, including generated loot, old worlds and merchant stock.
pub(crate) fn table_roll(id: u16, levels: u8, seed: u64) -> Option<Enchantments> {
    if levels == 0 {
        return None;
    }
    match id {
        340 => Enchantments::table_book(levels, seed),
        261 => roll_bands(levels, seed, 1, Bands::Weapon(&BOW_BANDS)),
        // These three can currently carry only Unbreaking. Use their
        // actual enchantability and decline any offer below its first rank.
        531 | 532 | 678 => {
            let quality = if id == 678 { 15 } else { 1 };
            roll_bands(levels, seed, quality, Bands::Table(1 << 34, FISHING_BANDS))
        }
        _ => roll(id, levels, seed),
    }
}

pub(crate) fn spawn_roll(id: u16, levels: u8, seed: u64) -> Option<Enchantments> {
    generate(id, levels, seed, true)
}

/// Market crossbows can carry Unbreaking without ammunition. Keep their
/// enchantment roll separate from enchanting tables and natural equipment.
pub(crate) fn market_roll(id: u16, levels: u8, seed: u64) -> Option<Enchantments> {
    match id {
        532 => roll_bands(levels, seed, 1, Bands::Table(1 << 34, FISHING_BANDS)),
        261 => spawn_roll(id, levels, seed),
        _ => roll(id, levels, seed),
    }
}

fn generate(id: u16, levels: u8, seed: u64, spawn: bool) -> Option<Enchantments> {
    if levels == 0 {
        return None;
    }
    let (quality, bands) = profile(id, spawn)?;
    roll_bands(levels, seed, quality, bands)
}

fn profile(id: u16, spawn: bool) -> Option<(u8, Bands)> {
    // Turtle shells and iron helmets share both enchantability (9)
    // and the eligible armor and breathing enchantments.
    let equipment = if id == crate::alchemy::SHELL { 306 } else { id };
    Some(match equipment {
        346 => (1, Bands::Table(FISHING | (1 << 34), FISHING_BANDS)),
        261 if spawn => (1, Bands::Weapon(&BOW_BANDS)),
        533..=539 => (
            [15, 5, 13, 14, 22, 10, 15][usize::from(equipment - 533)],
            Bands::Weapon(&SPEAR_BANDS),
        ),
        _ => {
            let i = launch::EQUIPMENT
                .binary_search_by_key(&equipment, |v| v.0)
                .ok()?;
            let (_, quality, mask) = launch::EQUIPMENT[i];
            (quality, Bands::Table(mask, launch::BANDS))
        }
    })
}

/// The fishing book supports Frost Walker, Luck of the Sea and Lure.
/// Keep it separate from rods and from enchanting-table offers.
pub(crate) fn fishing_book(seed: u64) -> Enchantments {
    let bands = Bands::Table(FISHING | (1 << FROST_WALKER), FISHING_BANDS);
    roll_bands(30, seed, 1, bands).expect("level 30 fishing book")
}

type WeaponBand = (u8, u8, u8, u32, u32, u32);

enum Bands {
    Table(u64, &'static [Band]),
    Weapon(&'static [WeaponBand]),
}

type Candidate = (u8, u8, u8);

fn weapon_choice(power: u32, band: WeaponBand) -> Option<Candidate> {
    let (id, cap, weight, base, step, span) = band;
    let rank = (1..=cap).rev().find(|&r| {
        let min = base + step * u32::from(r - 1);
        (min..=min + span).contains(&power)
    })?;
    Some((id, rank, weight))
}

fn table_choices(power: u32, mask: u64, bands: &[Band], choices: &mut [Option<Candidate>]) {
    for &(ench, rank, weight, min, max) in bands {
        if mask & (1u64 << ench) != 0 && (u32::from(min)..=u32::from(max)).contains(&power) {
            let index = slot(ench).expect("registered enchantment");
            choices[index] = Some((ench, rank, weight));
        }
    }
}

fn roll_bands(levels: u8, seed: u64, quality: u8, bands: Bands) -> Option<Enchantments> {
    let mut rng = Draw(seed);
    let power = rng.power(levels, quality);
    let mut candidates = [None; ENCHANTMENTS.len() + EXTRA.len()];
    match bands {
        Bands::Weapon(bands) => {
            for (choice, &band) in candidates.iter_mut().zip(bands) {
                *choice = weapon_choice(power, band);
            }
        }
        Bands::Table(mask, bands) => table_choices(power, mask, bands, &mut candidates),
    }
    rng.choose(power, &candidates)
}

impl Draw {
    fn power(&mut self, levels: u8, quality: u8) -> u32 {
        let bonus = u32::from(quality) / 4 + 1;
        let base = u32::from(levels) + 1 + self.below(bonus) + self.below(bonus);
        let pct = 85 + self.below(16) + self.below(16);
        ((base * pct + 50) / 100).max(1)
    }

    fn choose(&mut self, mut power: u32, candidates: &[Option<Candidate>]) -> Option<Enchantments> {
        let mut out = Enchantments::default();
        loop {
            let mut eligible = candidates
                .iter()
                .flatten()
                .copied()
                .filter(|&(id, _, _)| out.compatible(id) && out.accepts_extension(id));
            let weights: u32 = eligible
                .clone()
                .map(|(_, _, weight)| u32::from(weight))
                .sum();
            if weights == 0 {
                break;
            }
            let mut ticket = self.below(weights);
            let (id, rank, _) = eligible.find(|&(_, _, weight)| {
                if ticket < u32::from(weight) {
                    true
                } else {
                    ticket -= u32::from(weight);
                    false
                }
            })?;
            out.add(id, rank);
            if self.below(50) > power {
                break;
            }
            power /= 2;
        }
        (out.0 != 0).then_some(out)
    }
}

// Spell, maximum rank, weight, first cost, cost per additional rank, window.
const SPEAR_BANDS: [WeaponBand; 8] = [
    (16, 5, 10, 1, 11, 20),
    (17, 5, 5, 5, 8, 20),
    (18, 5, 5, 5, 8, 20),
    (19, 2, 5, 5, 20, 50),
    (20, 2, 2, 10, 20, 50),
    (21, 3, 2, 15, 9, 50),
    (34, 3, 5, 5, 8, 50),
    (LUNGE, 3, 5, 5, 8, 20),
];

const BOW_BANDS: [WeaponBand; 5] = [
    (POWER, 5, 10, 1, 10, 15),
    (PUNCH, 2, 2, 12, 20, 25),
    (FLAME, 1, 2, 20, 0, 30),
    (INFINITY, 1, 1, 20, 0, 30),
    (34, 3, 5, 5, 8, 50),
];

// Compile the highest offered rank once for inventory, anvils and the
// persisted catalog. Table and weapon rows have different trailing fields.
const MAX_RANK: [u8; 64] = {
    let mut caps = [0; 64];
    macro_rules! include_bands {
        ($source:expr) => {{
            let mut entries = $source;
            while let Some((&(id, rank, ..), rest)) = entries.split_first() {
                if rank > caps[id as usize] {
                    caps[id as usize] = rank;
                }
                entries = rest;
            }
        }};
    }
    include_bands!(launch::BANDS);
    include_bands!(FISHING_BANDS);
    include_bands!(SPEAR_BANDS.as_slice());
    include_bands!(BOW_BANDS.as_slice());
    // Soul Speed comes exclusively from a book or barter.
    caps[SOUL_SPEED as usize] = 3;
    caps
};

pub(crate) fn stored_ranks() -> impl Iterator<Item = (u8, usize, u8)> {
    ENCHANTMENTS
        .into_iter()
        .enumerate()
        .map(|(offset, (id, _))| (id, 13 + 3 * offset, MAX_RANK[usize::from(id)]))
}

pub(crate) fn ranks() -> impl Iterator<Item = (u8, u8)> {
    spells().flat_map(|(id, _)| (1..=MAX_RANK[usize::from(id)]).map(move |rank| (id, rank)))
}

impl Enchantments {
    /// The offer table decides where a rank fits. Loot and books also
    /// supply Unbreaking and the two additional boot enchantments.
    pub(crate) fn valid_on(self, item: u16) -> bool {
        if self.0 == 0 {
            return true;
        }
        let mut mask = match profile(item, true) {
            Some((_, Bands::Table(mask, _))) => mask,
            Some((_, Bands::Weapon(bands))) => bands.iter().fold(0, |m, &(id, ..)| m | (1 << id)),
            None => 0,
        };
        mask |= 1 << 34;
        if crate::equipment(item).kind == crate::EquipmentKind::Boots {
            mask |= (1 << FROST_WALKER) | (1 << SOUL_SPEED);
        }
        let mut accepted = Self::default();
        while mask != 0 {
            let id = mask.trailing_zeros() as u8;
            mask &= mask - 1;
            let rank = self.level(id);
            if rank > MAX_RANK[usize::from(id)] || (rank != 0 && !accepted.compatible(id)) {
                return false;
            }
            accepted.add(id, rank);
        }
        self == accepted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bow_spells_survive_repair_without_aliasing_wear_or_other_equipment() {
        let mut base = Enchantments::default();
        for (id, level) in [(48, 4), (49, 1), (50, 1), (51, 1), (34, 2)] {
            base.add(id, level);
        }
        let (top, cost) = base.merge(base).unwrap();
        assert_eq!(cost, 31);
        assert_eq!(top.grinding_power(), 41 + 32 + 20 + 20 + 21);
        assert_eq!(
            top.names().collect::<Vec<_>>(),
            [
                ("Unbreaking", 3),
                ("Power", 5),
                ("Punch", 2),
                ("Flame", 1),
                ("Infinity", 1)
            ]
        );
        let mut bow = crate::Stack::one(261);
        bow.meta = (23 << 13) | 241;
        bow.enchant(top);
        assert!(bow.valid_for_transfer());
        assert_eq!((bow.work_tag(), bow.damage()), (23 << 13, 241));
        assert_eq!(bow.spells(), top);
        let saved = serde_json::to_vec(&bow).unwrap();
        assert_eq!(serde_json::from_slice::<crate::Stack>(&saved).unwrap(), bow);
        for tag in [6 << 19, 3 << 22, 1 << 26, 4 << 58] {
            let mut bad = crate::Stack::one(261);
            bad.meta = tag;
            assert!(!bad.valid_for_transfer(), "{tag}");
        }
        bow.enchant(Enchantments::default());
        assert_eq!(bow.meta, (23 << 13) | 241);
        assert_eq!(
            crate::Stack::charged_crossbow().spells(),
            Enchantments::default()
        );
    }

    #[test]
    fn spear_offers_keep_saved_ranks_wear_and_prior_work_separate() {
        for id in 533..=539 {
            let mut seen = 0u8;
            for cost in [5, 12, 20, 30, 40] {
                for seed in 0..96 {
                    let Some(spells) = roll(id, cost, seed) else {
                        continue;
                    };
                    assert!(spells.valid_on(id));
                    let mut s = crate::Stack::one(id);
                    s.meta = (15 << 13) | 9;
                    s.enchant(spells);
                    assert_eq!(s.spells(), spells);
                    assert_eq!((s.work_tag(), s.damage()), (15 << 13, 9));
                    assert!(s.valid_for_transfer());
                    seen |= 1 << spells.level(LUNGE);
                }
            }
            assert_eq!(seen, 15, "spear {id}");
            let mut forged = crate::Stack::one(id);
            for meta in [4 << 19, 1 << 22, 6 << 34, (1 << 34) | (1 << 37), 4 << 58] {
                forged.meta = meta;
                assert!(!forged.valid_for_transfer());
            }
        }
    }

    #[test]
    fn lunge_anvil_caps_at_three_and_grinds_at_its_minimum_cost() {
        for rank in 1..=3 {
            let mut a = Enchantments::default();
            a.add(LUNGE, rank);
            let (out, cost) = a.merge(a).unwrap();
            assert_eq!(out.level(LUNGE), (rank + 1).min(3));
            assert_eq!(cost, 2 * out.level(LUNGE));
            assert_eq!(a.grinding_power(), 5 + 8 * u32::from(rank - 1));
        }
    }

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
