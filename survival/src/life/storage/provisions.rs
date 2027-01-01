//! Missing food and farming entries in generated stores. A ticket for an
//! existing prize does nothing. Keep unrelated prizes in their slots.
use super::{Cell, Chest, ChestSource, Stack, finds, mix, site_seed};
use crate::alchemy::CARROT;
use crate::orchard::{
    BAKED_POTATO, BEETROOT_SEEDS, BEETROOT_SOUP, POISONOUS_POTATO, POTATO, PUMPKIN_PIE,
    SWEET_BERRIES,
};
use rustcraft_voxel::{
    ChunkPos, Generator,
    climate::Biome,
    structures::{Kind, sites_in},
};

const ENCHANTED_GOLDEN_APPLE: u16 = 701;

pub(super) mod books;
mod coast;
mod keepsakes;
pub(super) use keepsakes::add as add_keepsakes;
mod settlements;
use settlements::{camp, house, mason};

#[cfg(test)]
mod tests;

// Keep the high bits for quantity, independent of the pool ticket.
fn tickets(mut roll: u64, (min, max): (u64, u64), weight: u64) -> impl Iterator<Item = (u64, u64)> {
    (0..min + roll % (max + 1 - min)).map(move |_| {
        roll = mix(roll.wrapping_add(1));
        (roll % weight, roll >> 32)
    })
}

fn draw(
    slots: &mut Chest,
    roll: u64,
    rolls: (u64, u64),
    weight: u64,
    ticket: impl Fn(u64) -> Option<(u16, u8, u8)>,
) {
    let mut empty = slots.iter_mut().filter(|s| s.is_none());
    for (t, quantity) in tickets(roll, rolls, weight) {
        if let Some((id, lo, hi)) = ticket(t)
            && let Some(slot) = empty.next()
        {
            *slot = Some(Stack {
                count: lo + (quantity % u64::from(hi + 1 - lo)) as u8,
                ..Stack::one(id)
            });
        }
    }
}

// The first ten tickets are already used by the ship's stew roll. Replay
// that stream only after the stews have taken their original slots.
pub(super) fn ship(slots: &mut Chest, roll: u64) {
    draw(slots, roll, (3, 10), 84, |t| match t {
        10..=16 => Some((POTATO, 2, 6)),
        17..=23 => Some((POISONOUS_POTATO, 2, 6)),
        24..=30 => Some((CARROT, 4, 8)),
        31..=37 => Some((296, 8, 21)),
        38..=39 => Some((86, 1, 3)),
        _ => None,
    });
    // Pay flesh last even when its ticket preceded a crop roll.
    draw(slots, roll, (3, 10), 84, |t| {
        (59..=63).contains(&t).then_some((367, 5, 24))
    });
}

pub(super) fn end_city(slots: &mut Chest, seed: u64, p: Cell) {
    let roll = mix(site_seed(seed, p) ^ 0x66_6f6f_6401);
    draw(slots, roll, (2, 6), 89, |t| {
        (32..=36).contains(&t).then_some((BEETROOT_SEEDS, 1, 10))
    });
}

// Only called while preparing a fresh Fields store. Let established
// prizes choose slots before retiring any generic entries.
fn remove_generic(slots: &mut Chest, ids: &[u16]) -> bool {
    let mut removed = false;
    for slot in slots {
        if slot.is_some_and(|s| ids.contains(&s.id)) {
            *slot = None;
            removed = true;
        }
    }
    removed
}

// Only when retiring generic stock would empty a chest, keep the first
// supported item from the original draws. No rerolls or extra food.
fn keep_one(
    slots: &mut Chest,
    removed: bool,
    mut draws: impl Iterator<Item = (u64, u64)>,
    entry: impl Fn(u64) -> Option<(u16, u64, u8, u8)>,
) {
    if removed && slots.iter().all(Option::is_none) {
        slots[0] = draws.find_map(|(ticket, quantity)| {
            let (id, meta, lo, hi) = entry(ticket)?;
            Some(Stack {
                id,
                meta,
                count: lo + (quantity % u64::from(hi + 1 - lo)) as u8,
            })
        });
    }
}

pub(super) fn city(slots: &mut Chest, roll: u64) {
    use crate::alchemy::{Delivery, Formula, Grade, Kind as Potion};

    draw(slots, roll, (5, 10), 87, |t| {
        (38..=40).contains(&t).then_some((199, 1, 15))
    });
    // The original sculk and berry slots take precedence, even when the
    // apple ticket occurs earlier in this same sequence of rolls.
    draw(slots, roll, (5, 10), 87, |t| {
        (t == 0).then_some((ENCHANTED_GOLDEN_APPLE, 1, 2))
    });
    // Only side chambers use this table. Each unstackable potion needs
    // its own slot. Make retired string slots available after the apple.
    let removed = remove_generic(slots, &[287]);
    let mut empty = slots.iter_mut().filter(|s| s.is_none());
    for (t, quantity) in tickets(roll, (5, 10), 87) {
        let (stack, copies) = match t {
            55..=59 => (
                Formula::find(Potion::Regeneration, Grade::Strong)
                    .expect("city potion")
                    .stack(Delivery::Drink),
                1 + (quantity % 3) as usize,
            ),
            70..=74 => (
                Stack {
                    count: 1 + (quantity % 15) as u8,
                    ..Stack::one(352)
                },
                1,
            ),
            _ => continue,
        };
        for slot in empty.by_ref().take(copies) {
            *slot = Some(stack);
        }
    }
    // The central shrine uses a different, fixed table. Only these
    // side chambers contain shards and pieces of the broken record.
    keepsakes::city(slots, roll);
    keep_one(slots, removed, tickets(roll, (5, 10), 87), |t| match t {
        2..=3 => Some((345, 0, 1, 1)),
        8..=9 => Some((420, 0, 1, 1)),
        10..=11 => Some((419, 0, 1, 1)),
        12..=13 => Some((334, 0, 1, 5)),
        14..=15 => Some((2256, 0, 1, 1)),
        16..=17 => Some((2257, 0, 1, 1)),
        29..=31 => Some((4200, 0, 1, 4)),
        32..=34 => Some((655, 0, 1, 15)),
        44..=46 => Some((4152, 0, 1, 1)),
        65..=69 => Some((340, 0, 3, 10)),
        75..=79 => Some((4176, 0, 1, 15)),
        80..=86 => Some((263, 0, 6, 15)),
        _ => None,
    });
    finds::city(slots, roll);
}

// One draw from the ruin's equipment and map pool. A rod carries one
// random compatible enchantment, independent of enchanting-table power.
fn ruin(slots: &mut Chest, roll: u64, large: bool) {
    use crate::enchant::{Enchantments, LUCK_OF_THE_SEA, LURE};

    let (weight, tickets) = if large { (23, 8..13) } else { (12, 2..7) };
    let Some(slot) = slots.iter_mut().find(|s| s.is_none()) else {
        return;
    };
    let ticket = roll % weight;
    if large && ticket == 0 {
        *slot = Some(Stack::one(322));
    } else if tickets.contains(&ticket) {
        let choice = (mix(roll) % 9) as u8;
        let spell = [34, LUCK_OF_THE_SEA, LURE][usize::from(choice / 3)];
        let mut spells = Enchantments::default();
        spells.add(spell, 1 + choice % 3);
        let mut rod = Stack::one(346);
        rod.enchant(spells);
        *slot = Some(rod);
    } else if ticket >= if large { 13 } else { 7 } {
        *slot = Some(Stack::one(823));
    }
}

// Replay the same supply rolls after the original food has claimed its
// slots. A two-potion ticket needs two separate drinkable stacks.
fn trial_supplies(slots: &mut Chest, roll: u64) {
    use crate::alchemy::{Delivery, Formula, Grade, Kind as Potion};

    let pool = (3, 5);
    draw(slots, roll, pool, 18, |t| match t {
        4..=5 => Some((BAKED_POTATO, 2, 4)),
        6..=7 => Some((199, 2, 10)),
        _ => None,
    });
    let mut empty = slots.iter_mut().filter(|s| s.is_none());
    for (ticket, quantity) in tickets(roll, pool, 18) {
        let (stack, copies) = match ticket {
            10 => (
                Stack {
                    count: 2 + (quantity % 4) as u8,
                    ..crate::life::BONE_MEAL
                },
                1,
            ),
            13 | 14 => {
                let kind = if ticket == 13 {
                    Potion::Regeneration
                } else {
                    Potion::Strength
                };
                let bottle = Formula::find(kind, Grade::Base)
                    .expect("trial supply potion")
                    .stack(Delivery::Drink);
                (bottle, 2)
            }
            17 => (Stack::one(335), 1),
            _ => continue,
        };
        for slot in empty.by_ref().take(copies) {
            *slot = Some(stack);
        }
    }
}

// Only the Chest markers in b3, b4, d2 and se1 use the mansion loot table.
// The source already identifies a generated chest, even after a blast.
// Sorted horizontal offsets survive quarter turns and distinguish those
// markers from the fixed sapling, axe and empty rooms on the ground floor.
fn mansion_marker(seed: u64, [x, y, z]: Cell) -> bool {
    sites_in(Generator::Fields, seed, ChunkPos::at(x, z))
        .into_iter()
        .filter(|s| s.kind == Kind::WoodlandMansion)
        .any(|s| {
            let [a, b, c] = s.origin;
            let dx = x.abs_diff(a);
            let dz = z.abs_diff(c);
            matches!(
                (dx.min(dz), y - b, dx.max(dz)),
                (1, 1, 8) | (9, 3, 10) | (3, 15, 11) | (11, 15, 13) | (2, 17, 8) | (8, 17, 14)
            )
        })
}

fn room_loot(slots: &mut Chest, site: u64, roll: u64, mansion: bool) {
    let (supply, rare, salt) = if mansion {
        (175, 107, 701)
    } else {
        // Replay the name-tag draw. Its first twenty tickets already paid.
        (125, 144, 421)
    };
    // Keep the same slots for existing seeds and both kinds of apple.
    draw(slots, roll, (1, 4), supply, |t| match t {
        95..=104 => Some((362, 2, 4)),
        105..=114 => Some((361, 2, 4)),
        115..=124 => Some((BEETROOT_SEEDS, 2, 4)),
        _ => None,
    });
    let treasure = mix(site ^ salt);
    draw(slots, treasure, (1, 3), rare, |t| {
        (35..=36)
            .contains(&t)
            .then_some((ENCHANTED_GOLDEN_APPLE, 1, 1))
    });
    draw(slots, treasure, (1, 3), rare, |t| {
        (20..=34).contains(&t).then_some((322, 1, 1))
    });

    // Replace only the generic entries now covered by the two room pools.
    let removed = remove_generic(slots, &[287, 296, 297, 325]);
    draw(slots, roll, (1, 4), supply, |t| match t {
        15..=34 => Some((297, 1, 1)),
        35..=54 => Some((296, 1, 4)),
        55..=64 => Some((325, 1, 1)),
        _ => None,
    });
    // Preserve existing gunpowder. Only recover a ticket on an empty draw.
    let common = mix(site ^ 352);
    draw(slots, common, (3, 3), 40, |t| match t {
        0..=9 => Some((352, 1, 8)),
        20..=29 => Some((367, 1, 8)),
        30..=39 => Some((287, 1, 8)),
        _ => None,
    });
    keep_one(slots, removed, tickets(common, (3, 3), 40), |t| {
        (10..=19).contains(&t).then_some((289, 0, 1, 8))
    });
}

pub(super) fn add(seed: u64, p: Cell, source: ChestSource, slots: &mut Chest) {
    use ChestSource::*;
    use Kind::*;
    let site = site_seed(seed, p);
    let roll = mix(site ^ 0x66_6f6f_6401);
    let mut retired_mine = false;
    match source {
        Dungeon => return room_loot(slots, site, roll, false),
        Landmark(WoodlandMansion) => {
            if mansion_marker(seed, p) {
                room_loot(slots, site, roll, true);
                finds::mansion(slots, site);
                books::mansion(slots, site);
            }
            return;
        }
        Mine => {
            // New Fields mines share two to four supply draws. Remove
            // generic bread and seeds first, leaving other prizes in place.
            retired_mine = remove_generic(slots, &[297, 361, 362]);
            draw(slots, roll, (2, 4), 98, |t| match t {
                38..=52 => Some((297, 1, 3)),
                53..=67 => Some((199, 3, 6)),
                68..=77 => Some((362, 2, 4)),
                78..=87 => Some((361, 2, 4)),
                88..=97 => Some((BEETROOT_SEEDS, 2, 4)),
                _ => None,
            });
        }
        Landmark(PillagerOutpost) => {
            draw(slots, roll, (2, 3), 17, |t| {
                Some(match t {
                    0..=6 => (296, 3, 5),
                    7..=11 => (POTATO, 2, 5),
                    _ => (CARROT, 3, 5),
                })
            });
            remove_generic(slots, &[260, 287, 297]);
            // The materials pool is independent of the produce and horn.
            draw(slots, mix(site ^ 287), (2, 3), 22, |t| {
                (7..=10).contains(&t).then_some((287, 1, 6))
            });
        }
        Landmark(JunglePyramid) => {
            let removed = remove_generic(slots, &[287]);
            draw(slots, roll, (2, 6), 89, |t| match t {
                45..=64 => Some((352, 4, 6)),
                65..=80 => Some((367, 3, 7)),
                _ => None,
            });
            keep_one(slots, removed, tickets(roll, (2, 6), 89), |t| match t {
                0..=2 => Some((264, 0, 1, 3)),
                3..=12 => Some((265, 0, 1, 5)),
                13..=27 => Some((266, 0, 2, 7)),
                28..=42 => Some((203, 0, 1, 3)),
                43..=44 => Some((388, 0, 1, 3)),
                81..=83 => Some((334, 0, 1, 5)),
                84 => Some((513, 0, 1, 1)),
                85 => Some((417, 0, 1, 1)),
                86 => Some((418, 0, 1, 1)),
                87 => Some((419, 0, 1, 1)),
                _ => None,
            });
        }
        Landmark(AncientCity) => {
            remove_generic(slots, &[287]);
        }
        Landmark(Shipwreck) => coast::wreck(slots, seed, p, site),
        Landmark(kind @ (ColdOceanRuins | WarmOceanRuins)) => {
            coast::ruins(slots, seed, p, kind, site, roll)
        }
        Landmark(BuriedTreasure) => {
            use crate::alchemy::{Delivery, Formula, Grade, Kind as Potion};
            draw(slots, roll, (2, 2), 2, |t| {
                Some((
                    if t == 0 {
                        350
                    } else {
                        crate::fish::COOKED_SALMON
                    },
                    2,
                    4,
                ))
            });
            remove_generic(slots, &[297]);
            let potion = Formula::find(Potion::WaterBreathing, Grade::Base)
                .expect("buried treasure potion")
                .stack(Delivery::Drink);
            for slot in slots
                .iter_mut()
                .filter(|s| s.is_none())
                .take((mix(site ^ 373) % 3) as usize)
            {
                *slot = Some(potion);
            }
        }
        Landmark(Igloo) => {
            draw(slots, roll, (2, 8), 63, |t| {
                (t >= 53).then_some((296, 2, 3))
            });
            // The basement's separate curing supply is guaranteed.
            if let Some(slot) = slots.iter_mut().find(|s| s.is_none()) {
                *slot = Some(Stack::one(322));
            }
            remove_generic(slots, &[260, 287, 297]);
            draw(slots, roll, (2, 8), 63, |t| match t {
                0..=14 => Some((260, 1, 3)),
                42..=51 => Some((367, 1, 1)),
                _ => None,
            });
        }
        // All four chamber chest pads currently use the supply piece.
        Landmark(TrialChambers) => {
            trial_supplies(slots, roll);
            let removed = remove_generic(slots, &[287]);
            keep_one(slots, removed, tickets(roll, (3, 5), 18), |t| match t {
                0..=1 => Some((262, 0, 4, 14)),
                2 => Some((581, 26, 4, 8)), // poison arrows
                3 => Some((581, 17, 4, 8)), // slowness arrows
                8 => Some((5, 4, 3, 6)),
                9 => Some((186, 0, 2, 5)),
                11 => Some((168, 0, 5, 10)),
                12 => Some((50, 0, 3, 6)),
                _ => None,
            });
        }
        Landmark(
            kind @ (Village | DesertVillage | SavannaVillage | TaigaVillage | SnowyVillage
            | AbandonedVillage | AbandonedCamp),
        ) => {
            for site in sites_in(Generator::Fields, seed, ChunkPos::at(p[0], p[2])) {
                if site.kind != kind {
                    continue;
                }
                if kind == AbandonedCamp {
                    if let Some(block) = site.original_container(seed, p) {
                        camp(slots, roll, block);
                        return keepsakes::camp(slots, roll, block);
                    }
                } else if let Some(biome) = site.house_biome(seed, p) {
                    house(slots, roll, biome);
                    return keepsakes::house(slots, roll);
                } else if kind == SavannaVillage
                    && site
                        .original_container(seed, p)
                        .is_some_and(rustcraft_voxel::Block::is_chest)
                {
                    // Only the occupied savanna mason owns a non-house chest.
                    return mason(slots, roll);
                }
            }
        }
        _ => {}
    }

    // The first 30 mine tickets belong to name tags. Replay the same
    // draw for both apple types.
    let (salt, rolls, total, ordinary, enchanted) = match source {
        Mine => (421, (1, 1), 71, 30..=49, 50..=50),
        Landmark(DesertPyramid) => (701, (2, 4), 247, 210..=229, 230..=231),
        Landmark(RuinedPortal) => (701, (4, 8), 398, 200..=214, 396..=396),
        _ => return,
    };
    // Keep enchanted apples in their original slots even when an earlier
    // draw hit one of the new entries.
    let treasures = mix(site ^ salt);
    draw(slots, treasures, rolls, total, |t| {
        enchanted
            .contains(&t)
            .then_some((ENCHANTED_GOLDEN_APPLE, 1, 1))
    });
    draw(slots, treasures, rolls, total, |t| match (source, t) {
        (_, t) if ordinary.contains(&t) => Some((322, 1, 1)),
        (Landmark(RuinedPortal), 365..=369) => Some((382, 4, 12)),
        (Landmark(RuinedPortal), 380..=384) => Some((crate::alchemy::GOLDEN_CARROT, 4, 12)),
        _ => None,
    });
    if retired_mine {
        keep_one(slots, true, tickets(roll, (2, 4), 98), |t| match t {
            0..=9 => Some((265, 0, 1, 5)),
            10..=14 => Some((266, 0, 1, 3)),
            15..=19 => Some((331, 0, 4, 9)),
            20..=24 => Some((775, 0, 4, 9)),
            25..=27 => Some((264, 0, 1, 2)),
            28..=37 => Some((263, 0, 3, 8)),
            _ => None,
        });
    }
    if source == Landmark(DesertPyramid) {
        let removed = remove_generic(slots, &[287]);
        // Replay the apple pool, then roll the four common items separately.
        draw(slots, treasures, rolls, total, |t| match t {
            50..=74 => Some((352, 4, 6)),
            75..=99 => Some((375, 1, 3)),
            100..=124 => Some((367, 3, 7)),
            _ => None,
        });
        let common = mix(site ^ 287);
        draw(slots, common, (4, 4), 50, |t| match t {
            0..=9 => Some((352, 1, 8)),
            20..=29 => Some((367, 1, 8)),
            30..=39 => Some((287, 1, 8)),
            _ => None,
        });
        keep_one(slots, removed, tickets(common, (4, 4), 50), |t| match t {
            10..=19 => Some((289, 0, 1, 8)),
            40..=49 => Some((12, 0, 1, 8)),
            _ => None,
        });
    }
}
