//! Additional tickets for fresh Fields claims. The earlier food rolls
//! used these same quotients to keep or discard a carrot or apple. Use
//! the rest of those tickets for equipment without rerolling the food.
use super::{Stack, mix};

fn enchanted(id: u16, low: u8, high: u8, roll: u64) -> Stack {
    let levels = low + (mix(roll) % u64::from(high + 1 - low)) as u8;
    let mut item = Stack::one(id);
    if let Some(spells) = crate::enchant::market_roll(id, levels, mix(roll ^ u64::from(id))) {
        item.enchant(spells);
    }
    item
}

fn book(roll: u64, choices: &[u8]) -> Stack {
    let mut item = Stack::one(403);
    let (spells, _, _) = crate::enchant::Enchantments::book_grade(mix(roll), choices);
    item.enchant(spells);
    item
}

pub(super) fn rare(roll: u64, ominous: bool) -> Option<Stack> {
    if ominous {
        // The first thirteen tickets keep the original 5/4/3/1 split.
        return Some(match roll / 13 % 29 {
            0..=12 => Stack::one(match roll % 13 {
                0..=4 => 144,
                5..=8 => 42,
                9..=11 => 322,
                _ => 57,
            }),
            13..=16 => enchanted(532, 5, 20, roll),
            17..=19 => enchanted(279, 10, 20, roll),
            20..=22 => enchanted(311, 10, 20, roll),
            // The combat pool omits Multishot. Mace enchantments have
            // no compatible grades yet, so their tickets stay empty.
            23..=24 => book(roll, &[19, crate::enchant::PUNCH, 17, 21]),
            _ => return None,
        });
    }
    Some(match roll / 2 % 23 {
        ticket @ 0..=3 if roll & 1 != 0 => Stack {
            count: 1 + (ticket % 2) as u8,
            ..Stack::one(584)
        },
        0..=4 => Stack {
            count: 2 + (roll % 3) as u8,
            ..Stack::one(388)
        },
        5..=7 => {
            let mut shield = Stack::one(700);
            // At least half the 336 uses remain.
            shield.set_damage((mix(roll) % 169) as u16);
            shield
        }
        8..=10 => enchanted(261, 5, 15, roll),
        11..=12 => enchanted(532, 5, 20, roll),
        13..=14 => enchanted(258, 0, 10, roll),
        15..=16 => enchanted(307, 0, 10, roll),
        17..=18 => book(roll, &[16, 18, 32, 35, 33, 2]),
        19..=20 => return None, // Trident and Mending grades are unavailable.
        21 => enchanted(311, 5, 15, roll),
        _ => enchanted(279, 5, 15, roll),
    })
}

#[test]
fn every_rare_ticket_pays_its_weight_without_replacing_unsupported_books() {
    use std::collections::BTreeMap;
    for (ominous, span, scale, expected) in [
        (
            false,
            23,
            2,
            &[
                (0, 2),
                (403, 2),
                (700, 3),
                (388, 3),
                (261, 3),
                (532, 2),
                (258, 2),
                (307, 2),
                (584, 2),
                (311, 1),
                (279, 1),
            ][..],
        ),
        (
            true,
            29,
            13,
            &[
                (0, 4),
                (403, 2),
                (144, 5),
                (42, 4),
                (532, 4),
                (322, 3),
                (279, 3),
                (311, 3),
                (57, 1),
            ],
        ),
    ] {
        let mut counts = BTreeMap::new();
        for roll in 0..span * scale {
            let item = rare(roll, ominous);
            let id = item.map_or(0, |s| s.id);
            *counts.entry(id).or_insert(0u64) += 1;
            if let Some(s) = item {
                assert!(s.valid());
                match id {
                    403 => assert_eq!(s.spells().names().count(), 1),
                    700 => assert!(s.damage() <= 168),
                    388 => assert!((2..=4).contains(&s.count)),
                    584 => assert!((1..=2).contains(&s.count)),
                    261 | 532 | 258 | 307 | 311 | 279 => assert_ne!(s.spells().0, 0),
                    _ => assert_eq!(s, Stack::one(id)),
                }
            }
        }
        for &(id, weight) in expected {
            assert_eq!(counts.remove(&id), Some(scale * weight), "{ominous} {id}");
        }
        assert!(counts.is_empty());
    }
}
