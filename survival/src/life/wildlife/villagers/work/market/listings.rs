//! Saved counter positions follow listing order. Keep existing rows stable.
pub(super) mod forge;
pub(super) mod guild;
use super::*;
use crate::alchemy::{CARROT, Effect, GOLDEN_CARROT, TIPPED};
use crate::fish::{COD_BUCKET, COOKED_SALMON, PUFFER, RAW_SALMON, REEF};
use crate::orchard::{BEETROOT, POTATO, PUMPKIN_PIE};

#[derive(Clone, Copy)]
pub(super) struct Listing {
    pub cost: Stack,
    pub goods: Stack,
    pub ingredient: Option<Stack>,
    enchanted: bool,
    pub limit: u8,
    pub xp: u8,
}

const fn buy(id: u16, count: u8, limit: u8, xp: u8) -> Listing {
    Listing {
        cost: stack(id, count),
        goods: Stack::one(EMERALD),
        ingredient: None,
        enchanted: false,
        limit,
        xp,
    }
}

const fn sell(id: u16, count: u8, price: u8, limit: u8, xp: u8) -> Listing {
    Listing {
        cost: stack(EMERALD, price),
        goods: stack(id, count),
        ingredient: None,
        enchanted: false,
        limit,
        xp,
    }
}

const fn enchanted(id: u16, price: u8, xp: u8) -> Listing {
    Listing {
        enchanted: true,
        ..sell(id, 1, price, 3, xp)
    }
}

const fn cook(raw: u16, cooked: u16, xp: u8) -> Listing {
    Listing {
        ingredient: Some(stack(raw, 6)),
        ..sell(cooked, 6, 1, 16, xp)
    }
}

const FARMER: [Listing; 14] = [
    buy(296, 20, 16, 2),
    buy(POTATO, 26, 16, 2),
    buy(CARROT, 22, 16, 2),
    buy(BEETROOT, 15, 16, 2),
    sell(BREAD, 6, 1, 16, 1),
    buy(86, 6, 12, 10),
    sell(PUMPKIN_PIE, 4, 1, 12, 5),
    sell(260, 4, 1, 16, 5),
    sell(357, 18, 3, 12, 10),
    buy(103, 4, 12, 20),
    sell(354, 1, 1, 12, 15),
    sell(682, 1, 1, 12, 15),
    sell(GOLDEN_CARROT, 3, 3, 12, 30),
    sell(382, 3, 4, 12, 30),
];

pub(super) fn stew(id: u64) -> Stack {
    let (effect, ticks) = match mix(id ^ 0x10b8_6457_bfe2_023e) % 6 {
        0 => (Effect::NightVision, 100),
        1 => (Effect::JumpBoost, 160),
        2 => (Effect::Weakness, 140),
        3 => (Effect::Blindness, 120),
        4 => (Effect::Poison, 280),
        _ => (Effect::Saturation, 7),
    };
    Stack::stew_with(effect, ticks).expect("farmer stew duration")
}

const BUTCHER: [Listing; 11] = [
    buy(365, 14, 16, 2),
    buy(319, 7, 16, 2),
    buy(411, 4, 16, 2),
    sell(413, 1, 1, 12, 1),
    buy(263, 15, 16, 2),
    sell(320, 5, 1, 16, 5),
    sell(366, 8, 1, 16, 5),
    buy(423, 7, 16, 20),
    buy(363, 10, 16, 20),
    buy(4098, 10, 12, 30),
    buy(657, 10, 12, 30),
];

const FISHERMAN: [Listing; 12] = [
    buy(287, 20, 16, 2),
    buy(263, 10, 16, 2),
    cook(349, 350, 1),
    sell(COD_BUCKET, 1, 3, 16, 1),
    buy(349, 15, 16, 10),
    cook(RAW_SALMON, COOKED_SALMON, 5),
    sell(4246, 1, 2, 12, 5),
    buy(RAW_SALMON, 13, 16, 20),
    enchanted(346, 3, 10),
    buy(REEF, 6, 12, 30),
    buy(PUFFER, 4, 12, 30),
    buy(333, 1, 12, 30),
];

const fn book(xp: u8) -> Listing {
    Listing {
        ingredient: Some(Stack::one(340)),
        ..sell(403, 1, 1, 12, xp)
    }
}

const LIBRARIAN: [Listing; 15] = [
    buy(339, 24, 16, 2),
    book(1),
    sell(47, 1, 9, 12, 1),
    buy(340, 4, 12, 10),
    book(5),
    sell(4174, 1, 1, 12, 5),
    buy(601, 5, 12, 20),
    book(10),
    sell(20, 4, 1, 12, 10),
    // Only a blank book and quill matches the request. Authored books have a ticket.
    buy(386, 1, 12, 30),
    book(15),
    sell(347, 1, 5, 12, 15),
    sell(345, 1, 4, 12, 15),
    sell(4205, 1, 3, 12, 30),
    sell(4215, 1, 3, 12, 30),
];

const WEAPONSMITH: [Listing; 9] = [
    buy(263, 15, 16, 2),
    sell(258, 1, 3, 12, 1),
    enchanted(267, 2, 1),
    buy(265, 4, 12, 10),
    sell(4288, 1, 36, 12, 5),
    buy(318, 24, 12, 20),
    enchanted(279, 12, 15),
    buy(264, 1, 12, 30),
    enchanted(276, 8, 30),
];

pub(super) fn lectern(id: u64, level: u8) -> u16 {
    // Each digit in base three omits one row from a tier.
    let draw = mix(id ^ 0xa2d5_cd49_720f_bae0);
    let mut skips = draw % 27;
    let mut selected = 0;
    for tier in 0..level.min(3) {
        selected |= (0b111 ^ (1 << (skips % 3))) << (3 * tier);
        skips /= 3;
    }
    if level >= 4 {
        // The first three pairs include the book request. Guarantee at
        // least one request by expert so all sales fit in nine slots.
        let pairs = [0b0011, 0b0101, 0b1001, 0b0110, 0b1010, 0b1100];
        let count = if selected & 0b001_001_001 == 0 { 3 } else { 6 };
        selected |= pairs[(draw / 27 % count) as usize] << 9;
    }
    if level == 5 {
        selected |= 0b11 << 13;
    }
    selected
}

pub(super) fn grindstone(id: u64, level: u8) -> u16 {
    let end = [3, 5, 6, 8, 9][usize::from(level - 1)];
    let skip = mix(id ^ 0x74d3_98c7_ddac_f172) % 3;
    ((1u16 << end) - 1) ^ (1 << skip)
}

fn inscribe(listing: &mut Listing, seed: u64, expanded: bool) {
    use crate::enchant::{Enchantments, FROST_WALKER, LUCK_OF_THE_SEA, LURE};
    // Existing customers keep the original three-spell draw.
    let (spells, spell, rank) = if expanded {
        Enchantments::random_book(seed)
    } else {
        Enchantments::book_grade(seed, &[FROST_WALKER, LUCK_OF_THE_SEA, LURE])
    };
    listing.goods.enchant(spells);
    let price = 2 + 3 * rank + (mix(seed) % u64::from(5 + 10 * rank)) as u8;
    let multiplier = if spell == FROST_WALKER { 2 } else { 1 };
    listing.cost.count = (price * multiplier).min(64);
}

pub(super) fn listings(job: Profession) -> &'static [Listing] {
    match job {
        Profession::Farmer => &FARMER,
        Profession::Cleric => &forge::CLERIC,
        Profession::Armorer => &forge::ARMORER,
        Profession::Toolsmith => &forge::TOOLSMITH,
        Profession::Fletcher => &forge::FLETCHER,
        Profession::Librarian => &LIBRARIAN,
        Profession::Cartographer => &guild::CARTOGRAPHER,
        Profession::Leatherworker => &guild::LEATHERWORKER,
        Profession::Mason => &guild::MASON,
        Profession::Shepherd => &guild::SHEPHERD,
        Profession::Weaponsmith => &WEAPONSMITH,
        Profession::Butcher => &BUTCHER,
        Profession::Fisherman => &FISHERMAN,
        _ => &[],
    }
}

impl Listing {
    fn enchantment(self, id: u64, i: usize) -> (u8, u64) {
        let seed = if self.goods.id == 346 {
            mix(id ^ 0x5314_2abb_e082_0914)
        } else {
            mix(id ^ 0x3b57_c515_4d29_73d8 ^ mix(i as u64))
        };
        let levels = 5 + (seed % 15) as u8;
        (levels, seed)
    }

    fn book(&mut self, id: u64, i: usize, expanded: bool) {
        inscribe(
            self,
            mix(id ^ 0x41b7_cd60_0bb1_a1da ^ mix(i as u64)),
            expanded,
        );
    }

    // Building a customer view at each tick needs the base cost but
    // shouldn't reroll the equipment or construct every coloured item.
    pub(super) fn first_count(mut self, id: u64, i: usize, expanded: bool) -> u8 {
        if self.goods.id == 403 {
            self.book(id, i, expanded);
        } else if self.enchanted {
            self.cost.count += self.enchantment(id, i).0;
        }
        super::prices::first_input(self.goods.id, &mut self.cost, &mut self.ingredient).count
    }
}

pub(super) fn offers(
    job: Outfit,
    id: u64,
    sold_out: u16,
    choices: u32,
    expanded: bool,
) -> impl Iterator<Item = (usize, MarketOffer)> + Clone {
    let tariffs = listings(job.profession);
    (0..tariffs.len())
        .map(move |index| {
            let row = if expanded && job.profession == Profession::Cartographer {
                guild::CHART_ORDER[index]
            } else {
                index
            };
            (row, tariffs[row])
        })
        .filter(move |(i, _)| choices & (1 << i) != 0)
        .filter_map(move |(i, mut listing)| {
            guild::specialize(job, id, i, &mut listing);
            if listing.goods.id == 682 {
                listing.goods = stew(id);
            } else if listing.goods.id == 403 {
                listing.book(id, i, expanded);
            } else if listing.goods.id == TIPPED {
                // Formula indices 5..=48 are the tipped arrow effects.
                // Luck (37) is excluded from the fletcher's trade pool.
                let tag = 5 + mix(id ^ 0xfa9d_e119_7207_f8aa) % 43;
                listing.goods.meta = tag + u64::from(tag >= 37);
            } else if listing.enchanted {
                let (levels, seed) = listing.enchantment(id, i);
                listing.goods.enchant(crate::enchant::market_roll(
                    listing.goods.id,
                    levels,
                    mix(seed),
                )?);
                listing.cost.count += levels;
            } else if listing.cost.id == 333 {
                listing.cost.id = match job.origin {
                    Origin::Plains => 333,
                    Origin::Taiga | Origin::Snowy => 632,
                    Origin::Desert | Origin::Jungle => 634,
                    Origin::Savanna => 635,
                    Origin::Swamp => 636,
                };
            }
            Some((
                i,
                MarketOffer {
                    cost: listing.cost,
                    goods: listing.goods,
                    ingredient: listing.ingredient,
                    stock: listing.limit,
                    sold_out: sold_out & sold_bit(job.profession, choices, i) != 0,
                },
            ))
        })
}
