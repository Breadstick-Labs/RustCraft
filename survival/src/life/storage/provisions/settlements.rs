use super::*;

// Replace only generic supplies after older site-specific prizes have
// claimed their slots. If this empties an original store, keep one of its
// other rolled prizes instead of drawing again.
fn replace_stock(
    slots: &mut Chest,
    other: u16,
    fill: impl FnOnce(&mut Chest),
    spare: impl FnOnce() -> Option<Stack>,
) {
    let stocked = remove_generic(slots, &[260, 297, other]);
    fill(slots);
    if stocked && slots.iter().all(Option::is_none) {
        slots[0] = spare();
    }
}

pub(super) fn house(slots: &mut Chest, roll: u64, biome: Biome) {
    use Biome::*;
    let weight = match biome {
        Plains => 43,
        Desert => 36,
        Savanna => 46,
        IcePlains => 53,
        Taiga => 54,
        _ => return,
    };
    let pool = (3, 8);
    draw(slots, roll, pool, weight, |t| match (biome, t) {
        (Plains, 4..=13) | (Taiga | IcePlains, 5..=14) => Some((POTATO, 1, 7)),
        (Savanna, 21..=30) => Some((295, 1, 5)),
        (IcePlains, 25..=34) => Some((BEETROOT_SEEDS, 1, 5)),
        (IcePlains, 35) => Some((BEETROOT_SOUP, 1, 1)),
        (Taiga, 15..=19) => Some((SWEET_BERRIES, 1, 7)),
        (Taiga, 30..=34) => Some((361, 1, 5)),
        (Taiga, 35) => Some((PUMPKIN_PIE, 1, 1)),
        _ => None,
    });
    replace_stock(
        slots,
        296,
        |slots| {
            draw(slots, roll, pool, weight, |t| match (biome, t) {
                (Plains, 14..=23)
                | (Desert, 22..=31)
                | (Savanna, 11..=20)
                | (IcePlains, 15..=24)
                | (Taiga, 20..=29) => Some((297, 1, 4)),
                (Plains, 24..=33) => Some((260, 1, 5)),
                (Desert, 12..=21) => Some((296, 1, 7)),
                (Savanna, 45) => Some((325, 1, 1)),
                _ => None,
            });
        },
        || {
            let (t, q) = tickets(roll, pool, weight).next()?;
            let (id, meta, max) = match (biome, t) {
                (Plains | Savanna, 0) => (371, 0, 3),
                (Plains, 1..=2) => (37, 0, 1),
                (Plains, 3) => (250, 9, 1),
                (Plains, 34) | (Desert, 32) => (340, 0, 1),
                (Plains, 35) => (288, 0, 1),
                (Plains, 38..=42) => (6, 0, 2),
                (Desert, 0) => (337, 0, 1),
                (Desert, 1) => (351, 2, 1),
                (Desert, 2..=11) => (81, 0, 4),
                (Desert, 33..=34) => (32, 0, 3),
                (Desert, 35) => (388, 0, 3),
                (Savanna, 1..=5) => (31, 1, 1),
                (Savanna, 6..=10) => (4198, 0, 1),
                (Savanna, 33..=42) => (6, 4, 2),
                (Savanna, 43) => (329, 0, 1),
                (Savanna, 44) => (50, 0, 2),
                (IcePlains, 0) => (4172, 0, 1),
                (IcePlains, 1..=4) => (80, 0, 1),
                (IcePlains, 36) => (61, 0, 1),
                (IcePlains, 38..=47) => (332, 0, 7),
                (IcePlains, 48..=52) => (263, 0, 4),
                (Taiga, 0) => (452, 0, 5),
                (Taiga, 1..=2) => (31, 2, 1),
                (Taiga, 3..=4) => (4189, 0, 1),
                (Taiga, 38..=42) => (6, 1, 5),
                (Taiga, 43) => (323, 1, 1),
                (Taiga, 44..=53) => (17, 1, 5),
                (Plains | Taiga, 36..=37) | (Savanna, 31..=32) | (IcePlains, 37) => (388, 0, 4),
                _ => return None,
            };
            Some(Stack {
                id,
                meta,
                count: 1 + (q % max) as u8,
            })
        },
    );
}

pub(super) fn mason(slots: &mut Chest, roll: u64) {
    let pool = (1, 5);
    replace_stock(
        slots,
        296,
        |slots| {
            draw(slots, roll, pool, 13, |t| {
                (6..=9).contains(&t).then_some((297, 1, 4))
            });
        },
        || {
            let (t, q) = tickets(roll, pool, 13).next()?;
            Some(match t {
                0 => Stack {
                    count: 1 + (q % 3) as u8,
                    ..Stack::one(337)
                },
                1 => Stack::one(249),
                2..=3 => Stack::one(1),
                4..=5 => Stack::one(98),
                10 => Stack {
                    meta: 11,
                    ..Stack::one(351)
                },
                11 => Stack::one(129),
                12 => Stack::one(388),
                _ => return None,
            })
        },
    );
}

pub(super) fn camp(slots: &mut Chest, roll: u64, block: rustcraft_voxel::Block) {
    if block.is_barrel() {
        let pool = (4, 8);
        draw(slots, roll, pool, 14, |t| (t == 10).then_some((296, 1, 4)));
        let tool = mix(roll ^ 346);
        draw(slots, tool, (1, 1), 3, |t| (t == 2).then_some((346, 1, 1)));
        replace_stock(
            slots,
            287,
            |slots| {
                draw(slots, roll, pool, 14, |t| match t {
                    1 => Some((352, 2, 4)),
                    2 => Some((281, 1, 2)),
                    3 => Some((297, 1, 3)),
                    5 => Some((30, 1, 1)),
                    6 => Some((374, 1, 3)),
                    9 => Some((287, 1, 2)),
                    _ => None,
                });
            },
            || {
                tickets(roll, pool, 14)
                    .find_map(|(t, q)| {
                        let (id, lo, range) = match t {
                            0 => (262, 1, 3),
                            4 => (263, 2, 3),
                            7 => (334, 1, 3),
                            8 => (415, 1, 4),
                            11 => (4201, 1, 3),
                            13 => (4173, 2, 3),
                            _ => return None,
                        };
                        Some(Stack {
                            count: lo + (q % range) as u8,
                            ..Stack::one(id)
                        })
                    })
                    .or_else(|| {
                        (tickets(tool, (1, 1), 3).next()?.0 == 1).then_some(Stack::one(271))
                    })
            },
        );
    } else if block.launch_id() == 54 {
        let pool = (4, 6);
        draw(slots, roll, pool, 16, |t| (t == 7).then_some((346, 1, 1)));
        let gear = mix(roll ^ 325);
        replace_stock(
            slots,
            287,
            |slots| {
                draw(slots, roll, pool, 16, |t| match t {
                    2 => Some((352, 2, 4)),
                    3 => Some((30, 1, 1)),
                    9 => Some((374, 1, 4)),
                    _ => None,
                });
                draw(slots, gear, (2, 2), 10, |t| (t == 1).then_some((325, 1, 1)));
            },
            || {
                tickets(roll, pool, 16)
                    .find_map(|(t, q)| {
                        let (id, lo, range) = match t {
                            0 => (262, 4, 1),
                            // Blank maps are individual sheets. Keep one selected sheet.
                            1 | 5 => (358, 1, 1),
                            4 => (345, 1, 1),
                            6 => (289, 2, 3),
                            8 => (259, 1, 1),
                            10 => (420, 1, 3),
                            11 => (334, 1, 4),
                            13 => (415, 1, 4),
                            14 => (329, 1, 1),
                            15 => (4201, 1, 3),
                            _ => return None,
                        };
                        Some(Stack {
                            count: lo + (q % range) as u8,
                            ..Stack::one(id)
                        })
                    })
                    .or_else(|| {
                        tickets(gear, (2, 2), 10).find_map(|(t, _)| match t {
                            0 => Some(Stack::one(261)),
                            9 => Some(Stack::one(359)),
                            _ => None,
                        })
                    })
            },
        );
    } else if block.launch_id() == 241 {
        use crate::alchemy::{Delivery, Formula, Grade, Kind as Potion};
        // Only the concealed copper chest rolls twice for drinks. Each
        // selection occupies one slot even when the potions are identical.
        replace_stock(
            slots,
            287,
            |slots| {
                let mut empty = slots.iter_mut().filter(|s| s.is_none());
                for (t, _) in tickets(roll, (2, 2), 5) {
                    let kind = match t {
                        1 => Potion::Healing,
                        2 => Potion::Leaping,
                        3 => Potion::NightVision,
                        4 => Potion::Swiftness,
                        _ => continue,
                    };
                    let Some(slot) = empty.next() else {
                        break;
                    };
                    *slot = Some(
                        Formula::find(kind, Grade::Base)
                            .expect("camp potion")
                            .stack(Delivery::Drink),
                    );
                }
            },
            || {
                // Both rolls missed drinks, so both selected a diamond.
                Some(Stack::one(264))
            },
        );
    }
}
