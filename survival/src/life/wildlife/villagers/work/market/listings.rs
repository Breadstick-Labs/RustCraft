//! The counter order also determines each sold-out bit. Keep existing rows stable.
use super::*;
use crate::alchemy::{CARROT, Effect, GOLDEN_CARROT};
use crate::fish::{COD_BUCKET, COOKED_SALMON, PUFFER, RAW_SALMON, REEF};
use crate::orchard::{BEETROOT, POTATO, PUMPKIN_PIE};

#[derive(Clone, Copy)]
pub(super) struct Listing {
    pub cost: Stack,
    pub goods: Stack,
    pub ingredient: Option<Stack>,
    pub limit: u8,
    pub xp: u8,
}

const fn buy(id: u16, count: u8, limit: u8, xp: u8) -> Listing {
    Listing {
        cost: stack(id, count),
        goods: Stack::one(EMERALD),
        ingredient: None,
        limit,
        xp,
    }
}

const fn sell(id: u16, count: u8, price: u8, limit: u8, xp: u8) -> Listing {
    Listing {
        cost: stack(EMERALD, price),
        goods: stack(id, count),
        ingredient: None,
        limit,
        xp,
    }
}

const fn cook(raw: u16, cooked: u16, xp: u8) -> Listing {
    Listing {
        ingredient: Some(stack(raw, 6)),
        ..sell(cooked, 6, 1, 16, xp)
    }
}

// Both existing brewing stand trades stay available from the first shift.
const CLERIC: [Listing; 2] = [buy(367, 32, 16, 2), sell(331, 2, 1, 12, 1)];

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
    sell(346, 1, 3, 3, 10),
    buy(REEF, 6, 12, 30),
    buy(PUFFER, 4, 12, 30),
    buy(333, 1, 12, 30),
];

pub(super) fn listings(job: Profession) -> &'static [Listing] {
    match job {
        Profession::Farmer => &FARMER,
        Profession::Cleric => &CLERIC,
        Profession::Butcher => &BUTCHER,
        Profession::Fisherman => &FISHERMAN,
        _ => &[],
    }
}

pub(super) fn offers(
    job: Outfit,
    id: u64,
    grateful: bool,
    sold_out: u16,
) -> impl Iterator<Item = (usize, MarketOffer)> + Clone {
    listings(job.profession)
        .iter()
        .copied()
        .enumerate()
        .filter_map(move |(i, mut listing)| {
            if listing.goods.id == 682 {
                listing.goods = stew(id);
            } else if listing.goods.id == 346 {
                let seed = mix(id ^ 0x5314_2abb_e082_0914);
                let levels = 5 + (seed % 15) as u8;
                listing
                    .goods
                    .enchant(crate::enchant::roll(346, levels, mix(seed))?);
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
            if grateful {
                // For cooking the raw fish are the first input. The additional
                // emerald is never discounted.
                let first = listing.ingredient.as_mut().unwrap_or(&mut listing.cost);
                first.count = first.count.saturating_sub(1).max(1);
            }
            Some((
                i,
                MarketOffer {
                    cost: listing.cost,
                    goods: listing.goods,
                    ingredient: listing.ingredient,
                    stock: listing.limit,
                    sold_out: sold_out & (1 << i) != 0,
                },
            ))
        })
}
