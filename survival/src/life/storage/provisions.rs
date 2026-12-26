//! Missing food and farming entries in generated stores. A ticket for an
//! existing prize does nothing. Keep the original slot order and contents.
use super::{Cell, Chest, ChestSource, Stack, mix, site_seed};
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

#[cfg(test)]
mod tests;

/// Draw from the full weight of a pool. Each accepted ticket gives one
/// stack, with inclusive quantity bounds independent of the low ticket bits.
fn draw(
    slots: &mut Chest,
    mut roll: u64,
    (min, max): (u64, u64),
    weight: u64,
    ticket: impl Fn(u64) -> Option<(u16, u8, u8)>,
) {
    let mut empty = slots.iter_mut().filter(|s| s.is_none());
    for _ in 0..min + roll % (max + 1 - min) {
        roll = mix(roll.wrapping_add(1));
        if let Some((id, lo, hi)) = ticket(roll % weight)
            && let Some(slot) = empty.next()
        {
            *slot = Some(Stack {
                count: lo + ((roll >> 32) % u64::from(hi + 1 - lo)) as u8,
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
}

pub(super) fn city(slots: &mut Chest, roll: u64) {
    draw(slots, roll, (5, 10), 87, |t| {
        (38..=40).contains(&t).then_some((199, 1, 15))
    });
    // The original sculk and berry slots take precedence, even when the
    // apple ticket occurs earlier in this same sequence of rolls.
    draw(slots, roll, (5, 10), 87, |t| {
        (t == 0).then_some((ENCHANTED_GOLDEN_APPLE, 1, 2))
    });
}

fn house(slots: &mut Chest, roll: u64, biome: Biome) {
    let weight = match biome {
        Biome::Plains => 43,
        Biome::Savanna => 46,
        Biome::IcePlains => 53,
        Biome::Taiga => 54,
        _ => return,
    };
    draw(slots, roll, (3, 8), weight, |t| match (biome, t) {
        (Biome::Plains, 4..=13) | (Biome::Taiga | Biome::IcePlains, 5..=14) => Some((POTATO, 1, 7)),
        (Biome::Savanna, 21..=30) => Some((295, 1, 5)),
        (Biome::IcePlains, 25..=34) => Some((BEETROOT_SEEDS, 1, 5)),
        (Biome::IcePlains, 35) => Some((BEETROOT_SOUP, 1, 1)),
        (Biome::Taiga, 15..=19) => Some((SWEET_BERRIES, 1, 7)),
        (Biome::Taiga, 30..=34) => Some((361, 1, 5)),
        (Biome::Taiga, 35) => Some((PUMPKIN_PIE, 1, 1)),
        _ => None,
    });
}

fn camp(slots: &mut Chest, roll: u64, block: rustcraft_voxel::Block) {
    if block.is_barrel() {
        draw(slots, roll, (4, 8), 14, |t| {
            (t == 10).then_some((296, 1, 4))
        });
        draw(slots, mix(roll ^ 346), (1, 1), 3, |t| {
            (t == 2).then_some((346, 1, 1))
        });
    } else if block.launch_id() == 54 {
        // The concealed copper chest has a separate table.
        draw(slots, roll, (4, 6), 16, |t| (t == 7).then_some((346, 1, 1)));
    }
}

// One draw from the ruin's equipment and map pool. A rod carries one
// random compatible enchantment, independent of enchanting-table power.
fn ruin(slots: &mut Chest, roll: u64, large: bool) {
    use crate::enchant::{Enchantments, LUCK_OF_THE_SEA, LURE};

    let (weight, tickets) = if large { (23, 8..13) } else { (12, 2..7) };
    if tickets.contains(&(roll % weight))
        && let Some(slot) = slots.iter_mut().find(|s| s.is_none())
    {
        let choice = (mix(roll) % 9) as u8;
        let spell = [34, LUCK_OF_THE_SEA, LURE][usize::from(choice / 3)];
        let mut spells = Enchantments::default();
        spells.add(spell, 1 + choice % 3);
        let mut rod = Stack::one(346);
        rod.enchant(spells);
        *slot = Some(rod);
    }
}

pub(super) fn add(seed: u64, p: Cell, source: ChestSource, slots: &mut Chest) {
    use ChestSource::*;
    use Kind::*;
    let site = site_seed(seed, p);
    let roll = mix(site ^ 0x66_6f6f_6401);
    match source {
        Dungeon => draw(slots, roll, (1, 4), 125, |t| match t {
            95..=104 => Some((362, 2, 4)),
            105..=114 => Some((361, 2, 4)),
            115..=124 => Some((BEETROOT_SEEDS, 2, 4)),
            _ => None,
        }),
        Mine => draw(slots, roll, (2, 4), 98, |t| match t {
            53..=67 => Some((199, 3, 6)),
            88..=97 => Some((BEETROOT_SEEDS, 2, 4)),
            _ => None,
        }),
        Landmark(PillagerOutpost) => draw(slots, roll, (2, 3), 17, |t| {
            Some(match t {
                0..=6 => (296, 3, 5),
                7..=11 => (POTATO, 2, 5),
                _ => (CARROT, 3, 5),
            })
        }),
        Landmark(kind @ (ColdOceanRuins | WarmOceanRuins)) => {
            let sites = sites_in(Generator::Fields, seed, ChunkPos::at(p[0], p[2]));
            if let Some(ruins) = sites.iter().find(|s| {
                s.kind == kind
                    && p[0].abs_diff(s.origin[0]).max(p[2].abs_diff(s.origin[2]))
                        <= s.radius() as u32
            }) {
                ruin(slots, mix(site ^ 346), ruins.is_large_ocean_ruin());
            }
        }
        Landmark(BuriedTreasure) => draw(slots, roll, (2, 2), 2, |t| {
            Some((
                if t == 0 {
                    350
                } else {
                    crate::fish::COOKED_SALMON
                },
                2,
                4,
            ))
        }),
        Landmark(Igloo) => {
            draw(slots, roll, (2, 8), 63, |t| {
                (t >= 53).then_some((296, 2, 3))
            });
            // The basement's separate curing supply is guaranteed.
            if let Some(slot) = slots.iter_mut().find(|s| s.is_none()) {
                *slot = Some(Stack::one(322));
            }
        }
        // All four chamber chest pads currently use the supply piece.
        Landmark(TrialChambers) => draw(slots, roll, (3, 5), 18, |t| match t {
            4..=5 => Some((BAKED_POTATO, 2, 4)),
            6..=7 => Some((199, 2, 10)),
            _ => None,
        }),
        Landmark(
            kind @ (Village | SavannaVillage | TaigaVillage | SnowyVillage | AbandonedVillage
            | AbandonedCamp),
        ) => {
            for site in sites_in(Generator::Fields, seed, ChunkPos::at(p[0], p[2])) {
                if site.kind != kind {
                    continue;
                }
                if kind == AbandonedCamp {
                    if let Some(block) = site.original_container(seed, p) {
                        return camp(slots, roll, block);
                    }
                } else if let Some(biome) = site.house_biome(seed, p) {
                    return house(slots, roll, biome);
                }
            }
        }
        _ => {}
    }

    // Replay the name-tag stream in rooms and mines. Its first 20 and
    // 30 tickets respectively are reserved, so a single draw cannot give
    // both prizes. In a mine, put the apple after the ordinary apple range.
    let (salt, rolls, total, tickets) = match source {
        Dungeon => (421, (1, 3), 144, 35..=36),
        Mine => (421, (1, 1), 71, 50..=50),
        Landmark(DesertPyramid) => (701, (2, 4), 247, 230..=231),
        Landmark(RuinedPortal) => (701, (4, 8), 398, 396..=396),
        _ => return,
    };
    draw(slots, mix(site ^ salt), rolls, total, |t| {
        tickets
            .contains(&t)
            .then_some((ENCHANTED_GOLDEN_APPLE, 1, 1))
    });
}
