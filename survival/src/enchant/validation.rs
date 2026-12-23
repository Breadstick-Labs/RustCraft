use super::{ENCHANTMENTS, roll};
use crate::{ITEMS, Stack, validation::record};
use serde_json::json;
use std::collections::BTreeSet;

// Independent of the mask and the weighted tables under test.
fn eligible(item: u16) -> &'static [u8] {
    match item {
        crate::alchemy::SHELL => &[0, 1, 3, 4, 5, 6],
        668 => &[0, 1, 3, 4, 5, 6],
        669 | 670 => &[0, 1, 3, 4],
        671 => &[0, 1, 2, 3, 4],
        298..=317 => match (item - 298) % 4 {
            0 => &[0, 1, 3, 4, 5, 6],
            3 => &[0, 1, 2, 3, 4],
            _ => &[0, 1, 3, 4],
        },
        267 | 268 | 272 | 276 | 283 | 663 => &[16, 17, 18, 19, 20, 21],
        256..=258 | 269..=271 | 273..=275 | 277..=279 | 284..=286 | 664..=667 => &[32, 33, 34, 35],
        _ => &[],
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
