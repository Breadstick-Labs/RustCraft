use super::*;
use crate::{Stack, creative, labels};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn every_single_grade_has_a_distinct_creative_key_and_an_exact_save() {
    let expected: BTreeSet<_> = super::super::ranks().collect();
    assert_eq!(expected.len(), 81);
    let mut by_grade = BTreeMap::new();
    let mut titles = BTreeSet::new();
    for (slot, s, label) in creative::search("enchanted book") {
        assert_eq!(s.id, 403);
        assert_eq!(creative::stack(slot.into()), Some(s));
        assert!(s.valid_for_transfer() && s.grantable());
        assert!(s.meta < 1 << 11);
        let key = creative::key(slot.into()).unwrap();
        assert_eq!(s.variant_key().unwrap().as_str(), key);
        assert_eq!(labels::name(Some(s)), label);
        assert_eq!(labels::tooltip::trade_label(s), label);
        assert!(titles.insert(label));
        let grade = expected
            .iter()
            .copied()
            .find(|&(id, rank)| s.spells().level(id) == rank)
            .unwrap();
        assert_eq!(s.spells().names().count(), 1);
        assert!(by_grade.insert(grade, s).is_none());
        for prior in 0..8 {
            let mut saved = s;
            if prior != 0 {
                saved.record_work(prior - 1);
            }
            assert_eq!(saved.previous_work(), prior);
            assert!(saved.valid_for_transfer());
            assert_eq!(saved.spells(), s.spells());
            let encoded = serde_json::to_vec(&saved).unwrap();
            assert_eq!(serde_json::from_slice::<Stack>(&encoded).unwrap(), saved);
        }
    }
    assert_eq!(by_grade.keys().copied().collect::<BTreeSet<_>>(), expected);
    assert_eq!(by_grade[&(FROST_WALKER, 1)], Stack::one(403));
    assert_eq!(
        creative::search("enchanted_book_sharpness_5")
            .next()
            .unwrap()
            .1,
        by_grade[&(16, 5)]
    );
    assert_eq!(creative::search("bane of arthropods").count(), 5);
}

#[test]
fn every_pair_preserves_each_accepted_rank_and_the_full_work_field() {
    let supported: Vec<_> = super::super::ranks().collect();
    let digits: Vec<_> = GRADES
        .into_iter()
        .flat_map(|(id, cap)| (1..=cap).map(move |rank| (id, rank)))
        .collect();
    assert_eq!(digits, supported);
    let variants = GRADES
        .iter()
        .map(|&(_, cap)| u64::from(cap) + 1)
        .product::<u64>();
    assert!(variants <= 1 << 51);
    let books: Vec<_> = Enchantments::books().collect();
    assert_eq!(books.len(), 191 + 70);
    let selectable: Vec<_> = books
        .iter()
        .filter_map(|&(_, marks)| (marks.names().count() == 1).then_some(marks))
        .collect();
    let mut codes = BTreeMap::new();
    for &left in &selectable {
        for &right in &selectable {
            let Some((combined, cost)) = left.merge_book(right) else {
                continue;
            };
            assert!(cost > 0);
            let code = combined.book_data().unwrap();
            if let Some(other) = codes.insert(code, combined) {
                assert_eq!(combined, other);
            }
            assert_eq!(Enchantments::from_book(code), Some(combined));
            let mut s = Stack::one(403);
            s.enchant(combined);
            for previous in [0, 3, 6] {
                s.record_work(previous);
                assert_eq!(s.previous_work(), previous + 1);
                assert_eq!(s.spells(), combined);
                assert!(s.valid_for_transfer());
            }
        }
    }
    assert!(codes.len() > 2000);
    for invalid in [
        SINGLE,
        direct(16, 6),
        direct(28, 1),
        direct(FROST_WALKER, 1),
        direct(SOUL_SPEED, 3),
        MIXED,
        MIXED | 1,
        MIXED | 6,
        MIXED | (1 << 58),
        u64::MAX,
    ] {
        assert!(Enchantments::from_book(invalid).is_none(), "{invalid:#x}");
        assert!(Stack::checked(403, invalid, 1).is_none());
    }
}
