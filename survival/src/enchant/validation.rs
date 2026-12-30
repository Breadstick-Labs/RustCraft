use super::{ENCHANTMENTS, roll};
use crate::{ITEMS, Stack, validation::record};
use serde_json::json;
use std::collections::BTreeSet;

#[test]
fn fishing_rod_ranks_coexist_with_legacy_wear_work_and_unbreaking() {
    use super::{Enchantments, LUCK_OF_THE_SEA, LURE};
    let mut saved = BTreeSet::new();
    for damage in 0..64 {
        for bits in 0..64u8 {
            let mut spells = Enchantments::default();
            spells.add(34, bits >> 4);
            spells.add(LURE, (bits >> 2) & 3);
            spells.add(LUCK_OF_THE_SEA, bits & 3);
            for work in [0, 15 << 13] {
                let mut rod = Stack {
                    meta: work | damage,
                    ..Stack::one(346)
                };
                rod.enchant(spells);
                assert!(saved.insert(rod.meta));
                assert!(rod.valid() && rod.valid_for_transfer());
                assert_eq!(rod.damage(), damage as u16);
                assert_eq!(rod.work_tag(), work);
                assert_eq!(rod.spells(), spells);
                if bits & 15 == 0 {
                    assert_eq!(rod.meta, work | damage | (spells.0 << 13));
                }
                let restored: Stack =
                    serde_json::from_slice(&serde_json::to_vec(&rod).unwrap()).unwrap();
                assert_eq!(restored, rod);
                let mut hand = Some(restored);
                crate::wear_tool(&mut hand, 1);
                if damage == 63 {
                    assert_eq!(hand, None);
                } else {
                    assert_eq!(hand.unwrap().spells(), spells);
                    assert_eq!(hand.unwrap().damage(), damage as u16 + 1);
                }
                rod.enchant(Enchantments::default());
                assert_eq!(rod.meta, work | damage);
            }
        }
    }
    for meta in [64, 5 << 10, 8191] {
        assert!(
            !Stack {
                meta,
                ..Stack::one(346)
            }
            .valid()
        );
    }
}

#[test]
fn fishing_table_offers_and_anvil_cover_all_rod_ranks() {
    use super::{LUCK_OF_THE_SEA, LURE};
    let mut actor = crate::life::Explorer::default();
    actor.gear.offers = [8, 19, 30];
    let mut seen = BTreeSet::new();
    for nonce in 0..512 {
        actor.gear.nonce = nonce;
        for i in 0..3 {
            let rod = actor
                .gear
                .enchant_preview(i, Some(Stack::one(346)))
                .unwrap();
            assert!(actor.gear.enchant_preview(i, Some(rod)).is_none());
            let ranks = rod.spells();
            for (name, level) in ranks.names() {
                assert!(matches!(name, "Lure" | "Luck of the Sea" | "Unbreaking"));
                seen.insert((name, level));
            }
            let (combined, _) = ranks.merge(ranks).unwrap();
            for id in [LURE, LUCK_OF_THE_SEA, 34] {
                let rank = ranks.level(id);
                assert_eq!(
                    combined.level(id),
                    if rank == 0 { 0 } else { (rank + 1).min(3) }
                );
            }
            assert!(ranks.grinding_power() > 0);
        }
    }
    assert_eq!(seen.len(), 9);
}

// Independent of the mask and the weighted tables under test.
fn eligible(item: u16) -> &'static [u8] {
    match item {
        crate::alchemy::SHELL => &[0, 1, 3, 4, 5, 6],
        668 | 725 => &[0, 1, 3, 4, 5, 6],
        669 | 670 | 726 | 727 => &[0, 1, 3, 4],
        346 => &[34],
        671 | 728 => &[0, 1, 2, 3, 4],
        298..=317 => match (item - 298) % 4 {
            0 => &[0, 1, 3, 4, 5, 6],
            3 => &[0, 1, 2, 3, 4],
            _ => &[0, 1, 3, 4],
        },
        267 | 268 | 272 | 276 | 283 | 663 | 761 => &[16, 17, 18, 19, 20, 21],
        // Lunge is checked separately from the 17 original table ranks.
        533..=539 => &[16, 17, 18, 19, 20, 21, 34],
        256..=258
        | 269..=271
        | 273..=275
        | 277..=279
        | 284..=286
        | 290..=294
        | 664..=667
        | 722
        | 762..=764 => &[32, 33, 34, 35],
        _ => &[],
    }
}

#[test]
fn expanded_tables_keep_existing_offers_and_limit_the_new_weapon_ranks() {
    use super::table_roll;
    for item in ITEMS {
        let id = item.id;
        assert_eq!(table_roll(id, 0, 0), None);
        if !matches!(id, 261 | 340 | 531 | 532 | 678) {
            for level in [1, 15, 30, 50] {
                assert_eq!(table_roll(id, level, 49), roll(id, level, 49));
            }
        }
    }
    for id in [261, 340, 531, 532, 678] {
        assert_eq!(roll(id, 30, 0), None);
    }
    for id in [531, 532, 678] {
        let mut ranks = BTreeSet::new();
        for level in 1..=30 {
            for seed in 0..32 {
                if let Some(marks) = table_roll(id, level, seed) {
                    assert!(marks.valid_on(id));
                    assert_eq!(marks.names().count(), 1);
                    ranks.insert(marks.level(34));
                }
            }
        }
        assert_eq!(ranks, BTreeSet::from([1, 2, 3]));
    }
    assert_eq!(table_roll(532, 1, 0), None);
    for seed in 0..256 {
        assert_eq!(table_roll(261, 24, seed), super::spawn_roll(261, 24, seed));
    }
}

#[test]
fn table_offers_cover_each_rank_and_only_fit_eligible_equipment() {
    let mut ranks = [const { BTreeSet::new() }; ENCHANTMENTS.len()];
    let mut items = [const { BTreeSet::new() }; ENCHANTMENTS.len()];
    for def in ITEMS {
        assert!(roll(def.id, 0, 42).is_none());
        let mut seen = BTreeSet::new();
        for levels in 1..=50 {
            for seed in 0..32 {
                let Some(spells) = roll(def.id, levels, seed) else {
                    continue;
                };
                let mut stack = Stack {
                    meta: 1,
                    ..Stack::one(def.id)
                };
                stack.enchant(spells);
                assert!(stack.valid_for_transfer(), "{stack:?}");
                assert_eq!(stack.damage(), 1);
                assert_eq!(stack.spells(), spells);
                for group in [&[0, 1, 3, 4][..], &[16, 17, 18], &[33, 35]] {
                    assert!(
                        group.iter().filter(|&&id| spells.level(id) > 0).count() <= 1,
                        "conflicting ranks on {} at {levels}, seed {seed}",
                        def.name
                    );
                }
                for (i, (id, _)) in ENCHANTMENTS.into_iter().enumerate() {
                    let level = spells.level(id);
                    if level == 0 {
                        continue;
                    }
                    seen.insert(id);
                    items[i].insert(def.id);
                    if ranks[i].insert(level) {
                        let saved: Stack =
                            serde_json::from_slice(&serde_json::to_vec(&stack).unwrap()).unwrap();
                        assert_eq!(saved, stack);
                        assert_eq!(saved.spells().level(id), level);
                    }
                }
            }
        }
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            eligible(def.id),
            "{}",
            def.name
        );
    }
    for (i, (id, name)) in ENCHANTMENTS.into_iter().enumerate() {
        assert!(!ranks[i].is_empty(), "{name}");
        record(
            "enchantment",
            id,
            json!({"name":name, "ranks":ranks[i],"equipment":items[i]}),
        );
    }
}

#[test]
fn fishing_treasure_books_roll_supported_level_thirty_ranks() {
    use super::{FROST_WALKER, LUCK_OF_THE_SEA, LURE, fishing_book};
    let mut counts = [0; 3];
    let mut mixed = 0;
    for seed in 0..4096 {
        let spells = fishing_book(seed);
        assert_eq!(
            super::Enchantments::from_book(spells.book_data().unwrap()),
            Some(spells)
        );
        assert!(matches!(spells.level(FROST_WALKER), 0 | 2));
        assert!(matches!(spells.level(LUCK_OF_THE_SEA), 0 | 2 | 3));
        assert!(matches!(spells.level(LURE), 0 | 2 | 3));
        for (i, id) in [FROST_WALKER, LUCK_OF_THE_SEA, LURE]
            .into_iter()
            .enumerate()
        {
            counts[i] += usize::from(spells.level(id) != 0);
        }
        mixed += usize::from(spells.names().count() > 1);
    }
    assert!(
        counts.into_iter().all(|hits| (2400..2700).contains(&hits)),
        "{counts:?}"
    );
    assert!((2400..2850).contains(&mixed), "{mixed}");
}

#[test]
fn hoes_support_tool_enchantments_at_each_material_quality() {
    for id in [290, 291, 292, 293, 294, 667, 722] {
        let spells = (0..100).find_map(|seed| roll(id, 20, seed));
        assert!(spells.is_some(), "missing hoe {id}");
    }
}

#[test]
fn mixed_books_and_weapons_keep_distinct_ranks() {
    use super::{
        Enchantments, FLAME, FROST_WALKER, INFINITY, LUCK_OF_THE_SEA, LUNGE, LURE, POWER, PUNCH,
    };

    // A food-release book has no weapon tag. Its Luck and Lure ranks
    // occupy the same in-memory positions later used by Lunge and Power.
    let book = Enchantments::from_book(0x12f).unwrap();
    assert_eq!(book.0, (2 << 51) | (3 << 54) | (3 << 57));
    assert_eq!(book.book_data(), Some(0x12f));
    let mut rod = Stack::one(346);
    rod.enchant(book.book_for(rod));
    assert_eq!(rod.spells().level(LUCK_OF_THE_SEA), 3);
    assert_eq!(rod.spells().level(LURE), 3);
    assert_eq!(rod.spells().level(FROST_WALKER), 0);
    assert_eq!(book.grinding_power(), 20 + 33 + 33);

    let mut spear = Enchantments::default();
    spear.add(LUNGE, 3);
    let mut bow = Enchantments::default();
    for (id, level) in [(POWER, 3), (PUNCH, 2), (FLAME, 1), (INFINITY, 1)] {
        bow.add(id, level);
    }
    assert!(spear.merge(bow).is_none() && bow.merge(spear).is_none());
    for (item, ranks, meta) in [(533, spear, 3 << 19), (261, bow, 115 << 19)] {
        for fishing in [book, rod.spells()] {
            assert!(ranks.merge(fishing).is_none() && fishing.merge(ranks).is_none());
            let mut target = Stack::one(item);
            target.enchant(fishing);
            assert_eq!(target, Stack::one(item));
            assert_eq!(book.book_for(target), Enchantments::default());
        }
        for id in [FROST_WALKER, LUCK_OF_THE_SEA, LURE] {
            assert_eq!(ranks.level(id), 0);
        }
        assert_eq!(
            Enchantments::from_book(ranks.book_data().unwrap()),
            Some(ranks)
        );
        let mut weapon = Stack::one(item);
        weapon.enchant(ranks);
        assert_eq!(weapon.meta, meta);
        assert!(weapon.valid_for_transfer());
        let json = serde_json::to_vec(&weapon).unwrap();
        assert_eq!(
            serde_json::from_slice::<Stack>(&json).unwrap().spells(),
            ranks
        );
        let raw = serde_json::to_vec(&ranks).unwrap();
        assert_eq!(serde_json::from_slice::<Enchantments>(&raw).unwrap(), ranks);
    }
    for id in [LUNGE, POWER, PUNCH, FLAME, INFINITY] {
        assert_eq!(book.level(id), 0);
        assert_eq!(rod.spells().level(id), 0);
    }
}
