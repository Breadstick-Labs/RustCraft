//! Smithing dies in unopened landmark supplies.
//! Roll after all established stock, on independent streams. A crowded
//! container can miss a find but must never surrender an earlier prize.
use super::{Chest, ChestSource, Stack, mix};
use crate::trim;
use rustcraft_voxel::{Generator, structures::Kind};

fn offer(slots: &mut Chest, id: u16, count: u8) {
    if let Some(slot) = slots.iter_mut().find(|s| s.is_none()) {
        *slot = Some(Stack {
            count,
            ..Stack::one(id)
        });
    }
}

pub(super) fn cache(slots: &mut Chest, seed: u64, generator: Generator, source: ChestSource) {
    use ChestSource::{Landmark, Stronghold};
    use Kind::*;
    let (id, odds, count) = match (generator, source) {
        (Generator::Fields, Stronghold) => (trim::EYE, 1, 1),
        (Generator::Fields, Landmark(DesertPyramid)) => (trim::DUNE, 7, 2),
        (Generator::Fields, Landmark(PillagerOutpost)) => (trim::SENTRY, 4, 2),
        (Generator::Fields, Landmark(JunglePyramid)) => (trim::WILD, 3, 2),
        (Generator::Fields, Landmark(Shipwreck)) => (trim::COAST, 6, 2),
        (Generator::RegionalNether, Landmark(BastionRemnant)) => (trim::SNOUT, 12, 1),
        (Generator::RegionalEnd, Landmark(EndCity)) => (trim::SPIRE, 15, 1),
        _ => return,
    };
    if mix(seed ^ u64::from(id)).is_multiple_of(odds) {
        offer(slots, id, count);
    }
}

pub(super) fn mansion(slots: &mut Chest, seed: u64) {
    if mix(seed ^ u64::from(trim::VEX)).is_multiple_of(2) {
        offer(slots, trim::VEX, 1);
    }
}

pub(super) fn city(slots: &mut Chest, seed: u64) {
    match mix(seed ^ 0x7761_7264) % 80 {
        0 => offer(slots, trim::SILENCE, 1),
        1..=4 => offer(slots, trim::WARD, 1),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn only_the_right_unopened_stores_supply_each_find() {
        use ChestSource::{Dungeon, Landmark, Stronghold};
        use Generator::*;
        use Kind::*;
        for (generator, source, ids) in [
            (Fields, Stronghold, &[747][..]),
            (Fields, Landmark(DesertPyramid), &[746]),
            (Fields, Landmark(TrialChambers), &[]),
            (Fields, Landmark(PillagerOutpost), &[752]),
            (Fields, Landmark(JunglePyramid), &[760]),
            (Fields, Landmark(Shipwreck), &[745]),
            (RegionalNether, Landmark(BastionRemnant), &[755]),
            (RegionalEnd, Landmark(EndCity), &[756]),
            (Fields, Dungeon, &[]),
            (Watersheds, Landmark(DesertPyramid), &[]),
            (FurnishedEnd, Landmark(EndCity), &[]),
        ] {
            let mut seen = BTreeSet::new();
            for seed in 0..256 {
                let mut slots = [Some(Stack::one(264)); 27];
                slots[2] = None;
                slots[8] = None;
                let mut again = slots;
                cache(&mut slots, seed, generator, source);
                cache(&mut again, seed, generator, source);
                assert_eq!(slots, again);
                for (i, slot) in slots.into_iter().enumerate() {
                    if !matches!(i, 2 | 8) {
                        assert_eq!(slot, Some(Stack::one(264)));
                    } else if let Some(stack) = slot {
                        assert!(stack.valid());
                        assert_eq!(
                            stack.count,
                            if matches!(stack.id, 745 | 746 | 752 | 760) {
                                2
                            } else {
                                1
                            }
                        );
                        seen.insert(stack.id);
                    }
                }
            }
            assert_eq!(seen, ids.iter().copied().collect(), "{source:?}");
        }
    }

    #[test]
    fn hidden_rooms_have_disjoint_prizes() {
        for (roll, expected) in [
            (mansion as fn(&mut Chest, u64), &[757][..]),
            (city, &[754, 758]),
        ] {
            let mut found = BTreeSet::new();
            for seed in 0..512 {
                let mut slots = [None; 27];
                roll(&mut slots, seed);
                for s in slots.into_iter().flatten() {
                    assert!(s.valid() && s.count == 1);
                    found.insert(s.id);
                }
                let mut full = [Some(Stack::one(264)); 27];
                roll(&mut full, seed);
                assert_eq!(full, [Some(Stack::one(264)); 27]);
            }
            assert_eq!(found, expected.iter().copied().collect());
        }
    }
}
