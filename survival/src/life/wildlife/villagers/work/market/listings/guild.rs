//! Save stock by tariff and draw distinct materials from the resident's
//! stable identity. The client reconstructs the same rows from the outfit.
use super::*;

const fn chart(id: u16, price: u8, xp: u8) -> Listing {
    Listing {
        ingredient: Some(Stack::one(345)),
        ..sell(id, 1, price, 12, xp)
    }
}

pub(super) const CARTOGRAPHER: [Listing; 13] = [
    buy(339, 24, 12, 2),
    sell(358, 1, 7, 12, 1),
    buy(102, 11, 12, 10),
    buy(345, 1, 12, 20),
    sell(4257, 1, 2, 12, 15),
    sell(4257, 1, 2, 12, 15),
    // Append offers so promotions never shift a banner to another hotbar key.
    chart(829, 8, 5),
    chart(824, 12, 10),
    chart(835, 14, 30),
    sell(crate::stations::GLOBE, 1, 8, 12, 30),
    sell(838, 1, 7, 12, 15),
    chart(829, 8, 5),
    chart(828, 13, 10),
];

// Saved counters follow the tariff order above. A new customer's hotbar
// follows promotion order, so a higher tier never displaces a previous sale.
pub(super) const CHART_ORDER: [usize; CARTOGRAPHER.len()] =
    [0, 1, 2, 6, 11, 3, 7, 12, 4, 5, 10, 8, 9];

pub(in super::super) fn regional(id: u64, level: u8) -> u32 {
    let mut rows = 3;
    let mut draw = mix(id ^ 0x6368_6172_7473);
    for pool in [[2, 6, 11], [3, 7, 12], [4, 5, 10]]
        .into_iter()
        .take(usize::from(level.saturating_sub(1)))
    {
        for slot in pair(draw, pool.len()) {
            rows |= 1 << pool[slot];
        }
        draw /= 6;
    }
    if level == 5 {
        rows |= 3 << 8;
    }
    rows
}

pub(super) const LEATHERWORKER: [Listing; 12] = [
    buy(334, 6, 16, 2),
    sell(300, 1, 3, 12, 1),
    sell(299, 1, 7, 12, 1),
    buy(318, 26, 12, 10),
    sell(298, 1, 5, 12, 5),
    sell(301, 1, 4, 12, 5),
    buy(415, 9, 12, 20),
    sell(299, 1, 7, 12, 1),
    buy(589, 4, 12, 30),
    sell(512, 1, 6, 12, 15),
    sell(329, 1, 6, 12, 30),
    sell(298, 1, 5, 12, 5),
];

pub(super) const MASON: [Listing; 16] = [
    buy(337, 10, 16, 2),
    sell(336, 10, 1, 16, 1),
    buy(1, 20, 16, 10),
    sell(128, 4, 1, 16, 5),
    buy(161, 16, 16, 20),
    buy(161, 16, 16, 20),
    buy(161, 16, 16, 20),
    sell(4251, 4, 1, 16, 10),
    sell(161, 4, 1, 16, 10),
    sell(161, 4, 1, 16, 10),
    sell(161, 4, 1, 16, 10),
    buy(560, 12, 12, 30),
    sell(159, 1, 1, 12, 15),
    sell(159, 1, 1, 12, 15),
    sell(162, 1, 1, 12, 30),
    sell(162, 1, 1, 12, 30),
];

pub(super) const SHEPHERD: [Listing; 16] = [
    buy(35, 18, 16, 2),
    buy(35, 18, 16, 2),
    sell(359, 1, 2, 12, 1),
    buy(351, 12, 16, 10),
    buy(351, 12, 16, 10),
    sell(35, 1, 1, 16, 5),
    sell(35, 1, 1, 16, 5),
    buy(351, 12, 16, 20),
    buy(351, 12, 16, 20),
    sell(355, 1, 3, 12, 10),
    sell(355, 1, 3, 12, 10),
    buy(351, 12, 16, 30),
    buy(351, 12, 16, 30),
    sell(4257, 1, 3, 12, 15),
    sell(4257, 1, 3, 12, 15),
    sell(321, 3, 2, 12, 30),
];

fn pair(draw: u64, count: usize) -> [usize; 2] {
    let a = (draw % count as u64) as usize;
    let other = (draw / count as u64 % (count - 1) as u64) as usize;
    [a, other + usize::from(other >= a)]
}

// Keep requests ahead of sales. Reserve two rows for each direction,
// except the sole novice sale (shears). Each tier adds just two offers.
const FIBRES: [&[u8]; 4] = [
    &[0, 12, 7, 15],     // wool
    &[15, 8, 0, 12, 10], // dyes
    &[11, 7, 14, 1, 9],
    &[3, 5, 4, 2, 13, 6],
];

fn loom(id: u64, tier: usize) -> [(usize, usize); 2] {
    let first = [0, 3, 7, 11][tier];
    let buys = FIBRES[tier].len();
    let draw = mix(id ^ 0x9977_c170_3ae4_4151 ^ mix(tier as u64));
    let mut picked = pair(draw, buys + [1, 32, 16, 16][tier]);
    picked.sort_unstable();
    let [a, b] = picked;
    let start = if a < buys { first } else { first + 2 };
    let next = if a < buys && b >= buys {
        first + 2
    } else {
        start + 1
    };
    [(start, a), (next, b)]
}

pub(in super::super) fn draw(job: Profession, id: u64, level: u8) -> u32 {
    match job {
        Profession::Cartographer => (1 << [2, 3, 4, 8, 10][usize::from(level - 1)]) - 1,
        Profession::Shepherd => {
            let mut rows = if level == 5 { 1 << 15 } else { 0 };
            for tier in 0..usize::from(level.min(4)) {
                for (i, _) in loom(id, tier) {
                    rows |= 1 << i;
                }
            }
            rows
        }
        Profession::Mason => {
            let mut rows = if level == 1 { 3 } else { 15 };
            let stone = orders::stone_draw(id);
            if level >= 3 {
                rows |= u32::from(stone & 127) << 4;
            }
            if level >= 4 {
                rows |= if stone & 128 != 0 { 0b011 } else { 0b110 } << 11;
            }
            if level == 5 {
                rows |= 0b11 << 14;
            }
            rows
        }
        _ => 0,
    }
}

fn banner_colours(origin: Origin) -> &'static [u8] {
    match origin {
        Origin::Plains => &[0, 4, 6, 12],
        Origin::Desert => &[1, 5, 7, 9, 13],
        Origin::Jungle => &[4, 12, 13],
        Origin::Savanna => &[1, 2, 13, 14],
        Origin::Snowy => &[0, 3, 9, 11, 14],
        Origin::Swamp => &[3, 10, 15],
        Origin::Taiga => &[5, 6, 10, 11],
    }
}

fn thread(id: u64, i: usize, listing: &mut Listing) {
    let tier = (i + 1) / 4;
    let [a, b] = loom(id, tier);
    let color = if i == a.0 { a.1 } else { b.1 };
    let fibres = FIBRES[tier];
    if let Some(&requested) = fibres.get(color) {
        if tier == 0 {
            listing.cost.meta = u64::from(requested);
        } else {
            listing.cost = Stack {
                count: listing.cost.count,
                ..Stack::dye(requested).expect("loom dye")
            };
        }
        return;
    }
    let shade = color - fibres.len();
    match tier {
        1 => {
            if shade >= 16 {
                listing.goods = stack(171, 4);
            }
            listing.goods.meta = (shade % 16) as u64;
        }
        // The original red bed owns metadata 0, white uses 14.
        2 => {
            listing.goods.meta = match shade {
                0 => 14,
                14 => 0,
                n => n as u64,
            }
        }
        3 => listing.goods.id += shade as u16,
        _ => {}
    }
}

pub(super) fn specialize(job: Outfit, id: u64, i: usize, listing: &mut Listing) {
    match job.profession {
        Profession::Shepherd if i < 15 => thread(id, i, listing),
        Profession::Cartographer if matches!(i, 4 | 5) => {
            let colors = banner_colours(job.origin);
            let slots = pair(mix(id ^ 0xf0b4_7b2a_937e_5d8b), colors.len());
            listing.goods.id += u16::from(colors[slots[i - 4]]);
        }
        Profession::Cartographer if matches!(i, 6 | 11) => {
            // The two apprentice map slots draw distinct local destinations.
            use Origin::*;
            let routes: &[u16] = match job.origin {
                Plains => &[830, 833],
                Desert => &[827, 829, 830],
                Jungle => &[826, 830, 832],
                Savanna => &[826, 827, 829],
                Snowy => &[829, 832, 833],
                Swamp => &[827, 831, 833],
                Taiga => &[829, 831, 832],
            };
            let choices = pair(mix(id ^ 0x746f_776e), routes.len());
            listing.goods.id = routes[choices[usize::from(i == 11)]];
        }
        Profession::Mason => match i {
            4..=6 => listing.cost.meta = (i - 4) as u64,
            8..=10 => listing.goods.meta = (i - 5) as u64,
            12 | 13 => {
                let tile = pair(mix(id ^ 0x739b_e439_fca3_6778), 32)[i - 12];
                if tile >= 16 {
                    listing.goods.id = 235;
                }
                listing.goods.meta = (tile % 16) as u64;
            }
            14 => listing.goods.meta = 2,
            _ => {}
        },
        Profession::Leatherworker if matches!(listing.goods.id, 298..=301 | 512) => {
            use crate::{crafting::horse_dye::pigment, life::horses::Armor};
            // One pigment and two independent three-in-four extra colors.
            // Keep each garment stable across customers, restocks and reloads.
            let draw = mix(id ^ 0x3cca_cfba_9030_1065 ^ mix(i as u64));
            let count = 1 + usize::from((draw >> 12) & 3 != 0) + usize::from((draw >> 14) & 3 != 0);
            let colors = [0, 4, 8].map(|shift| pigment(((draw >> shift) & 15) as u8));
            listing.goods = Armor::dye(listing.goods, &colors[..count]).expect("dyeable leather");
        }
        _ => {}
    }
}
