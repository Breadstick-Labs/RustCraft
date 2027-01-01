use super::*;
use crate::alchemy::{Delivery, Formula, Grade, Kind as Potion};

fn chest(s: u64, source: ChestSource) -> Chest {
    let mut life = Life::default();
    life.prepare_chest(s, Generator::Fields, [1, 2, 3], Some(source));
    *life.chest([1, 2, 3]).unwrap()
}

#[test]
fn igloo_basement_combines_apples_flesh_and_wheat_with_one_cure() {
    let mut totals = [0u32; 3];
    for s in 0..4096 {
        let c = chest(s, ChestSource::Landmark(Kind::Igloo));
        let mut draws = 0;
        let mut cures = 0;
        for row in c.into_iter().flatten() {
            match row.id {
                260 => {
                    assert!((1..=3).contains(&row.count));
                    totals[0] += 1;
                }
                367 => {
                    assert_eq!(row.count, 1);
                    totals[1] += 1;
                }
                296 => {
                    assert!((2..=3).contains(&row.count));
                    totals[2] += 1;
                }
                322 => {
                    assert_eq!(row.count, 1);
                    cures += 1;
                    continue;
                }
                297 | 287 => panic!("unexpected basement prize {row:?}"),
                _ => continue,
            }
            draws += 1;
        }
        assert_eq!(cures, 1);
        assert!(draws <= 8);
    }
    for (actual, weight) in totals.into_iter().zip([15, 10, 10]) {
        let expected = 4096 * 5 * weight / 63;
        assert!(
            actual.abs_diff(expected) < expected / 12,
            "{actual} vs {expected}"
        );
    }
}

#[test]
fn buried_treasure_can_hold_up_to_two_water_breathing_bottles_alongside_fish() {
    let bottle = Formula::find(Potion::WaterBreathing, Grade::Base)
        .unwrap()
        .stack(Delivery::Drink);
    let mut counts = [0u32; 3];
    for s in 0..4096 {
        let c = chest(s, ChestSource::Landmark(Kind::BuriedTreasure));
        let all = || c.iter().flatten();
        assert_eq!(
            all()
                .filter(|t| matches!(t.id, 350 | crate::fish::COOKED_SALMON))
                .count(),
            2
        );
        assert_eq!(all().filter(|t| t.id == 690).count(), 1);
        let mut n = 0;
        for t in all().filter(|t| t.id == 373) {
            assert_eq!(t, &bottle);
            n += 1;
        }
        counts[n] += 1;
    }
    assert!(
        counts.iter().all(|n| (1200..=1530).contains(n)),
        "{counts:?}"
    );
}

#[test]
fn new_library_and_coastal_chests_skip_generic_bread_and_apples() {
    use Kind::*;
    for source in [
        ChestSource::Stronghold,
        ChestSource::Landmark(Shipwreck),
        ChestSource::Landmark(BuriedTreasure),
    ] {
        let mut seen = false;
        for s in 0..128 {
            let c = chest(s, source);
            let old = super::super::super::initial_contents(s, [1, 2, 3], source);
            for (before, after) in old.into_iter().zip(c) {
                if before.is_some_and(|t| matches!(t.id, 260 | 297)) {
                    seen = true;
                } else if before.is_some() {
                    assert_eq!(before.map(fields_prize), after);
                }
                assert!(
                    !after.is_some_and(|t| matches!(t.id, 260 | 297)),
                    "{source:?} {s} {after:?}"
                );
            }
        }
        assert!(seen);
    }
}

#[test]
fn map_and_ruin_charts_take_priority_over_empty_store_fallbacks() {
    use Kind::*;
    for (seed, p, kind, id, count) in [
        (-9209079369907180417i64, [425, 60, 204], Shipwreck, 823, 1),
        (-6560977125532209947, [10, 60, 302], Shipwreck, 452, 10),
        (-6631150705520731608, [-226, 60, 151], Shipwreck, 452, 8),
        (
            -7807763416794670390,
            [427, 42, -196],
            ColdOceanRuins,
            823,
            1,
        ),
    ] {
        let source = ChestSource::Landmark(kind);
        let seed = seed as u64;
        let original = super::super::super::initial_contents(seed, p, source);
        assert_eq!(
            original.iter().flatten().map(|s| s.id).collect::<Vec<_>>(),
            [297, 297]
        );
        let mut life = Life::default();
        life.prepare_chest(seed, Generator::Fields, p, Some(source));
        let rows = life
            .chest(p)
            .unwrap()
            .iter()
            .flatten()
            .copied()
            .collect::<Vec<_>>();
        assert_eq!(
            rows,
            [Stack {
                count,
                ..Stack::one(id)
            }],
            "{seed} {p:?}"
        );
        assert!(rows[0].valid());
        life.environment.chests.insert(p, [None; 27]);
        let mut restored: Life =
            serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        restored.prepare_chest(seed, Generator::Fields, p, Some(source));
        assert_eq!(restored.chest(p), Some(&[None; 27]));
    }
}

#[test]
fn library_paper_preserves_independent_quantity_draws() {
    let contents = chest(35, ChestSource::Stronghold);
    let mut paper = contents
        .iter()
        .flatten()
        .filter(|s| s.id == 339)
        .map(|s| s.count)
        .collect::<Vec<_>>();
    paper.sort_unstable();
    assert_eq!(paper, [2, 5]);

    // On this seed the high slot was drawn before the low slot.
    let reversed = chest(36, ChestSource::Stronghold);
    for (slot, count) in [(25, 6), (5, 4)] {
        let paper = reversed[slot].unwrap();
        assert_eq!((paper.id, paper.count), (339, count));
    }
}
