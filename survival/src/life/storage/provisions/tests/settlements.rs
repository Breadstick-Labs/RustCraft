use super::*;

// Read the original site, including hidden storage whose lid is blocked.
// Assert exact slots so a displaced rod or unrelated tool is visible.
fn store(seed: &str, kind: Kind, p: Cell, items: &[(usize, u16, u8, u64)]) {
    let seed = seed_from_text(seed);
    let source = Some(ChestSource::Landmark(kind));
    let mut w = World::with_generator(seed, Generator::Fields);
    assert_eq!(w.chest_source(p), source);
    let mut expected = [None; 27];
    for &(slot, id, count, meta) in items {
        let stack = Stack { id, count, meta };
        assert!(stack.valid());
        assert!(expected[slot].replace(stack).is_none());
    }
    let mut life = Life::default();
    life.prepare_chest(seed, Generator::Fields, p, source);
    assert_eq!(life.chest(p), Some(&expected), "{kind:?} at {p:?}");
}

#[test]
fn homes_follow_the_local_style_and_exclude_the_mason() {
    store(
        "3905553",
        Kind::DesertVillage,
        [-1345, 68, 23],
        &[
            (0, 296, 4, 0),
            (1, 297, 3, 0),
            (2, 296, 6, 0),
            (3, 296, 2, 0),
            (23, 257, 1, 0),
        ],
    );
    let seed = "-8068238411832648494";
    // The workshop rolled yellow dye and stone. Only the dye is needed
    // to avoid an empty store. Its neighbouring home rolled a bucket.
    store(
        seed,
        Kind::SavannaVillage,
        [-345, 68, -162],
        &[(0, 351, 1, 11)],
    );
    store(
        seed,
        Kind::SavannaVillage,
        [-311, 68, -163],
        &[
            (0, 325, 1, 0),
            (1, 780, 1, 0),
            (18, 265, 1, 0),
            (19, 257, 1, 0),
        ],
    );
    store(
        "-6893613774500141334",
        Kind::SavannaVillage,
        [121, 67, 354],
        &[(0, 98, 1, 0)],
    );
    store(
        "-5325822244320539601",
        Kind::AbandonedVillage,
        [23, 72, -365],
        &[
            (0, 295, 5, 0),
            (1, 325, 1, 0),
            (2, 297, 1, 0),
            (3, 780, 1, 0),
            (8, 257, 1, 0),
        ],
    );
}

#[test]
fn camps_separate_barrel_supplies_from_equipment_and_hidden_drinks() {
    // A rod, a bowl, a bottle, two string and bread. Coal and iron stay put.
    store(
        "-5771932671365520335",
        Kind::AbandonedCamp,
        [-165, 95, 218],
        &[
            (0, 346, 1, 0),
            (1, 281, 2, 0),
            (2, 374, 1, 0),
            (3, 287, 2, 0),
            (4, 297, 1, 0),
            (5, 263, 3, 0),
            (23, 265, 2, 0),
        ],
    );
    store(
        "-5325822244320539601",
        Kind::AbandonedCamp,
        [-131, 72, 152],
        &[
            (0, 346, 1, 0),
            (1, 352, 2, 0),
            (2, 374, 3, 0),
            (3, 325, 1, 0),
            (4, 820, 1, 0),
            (5, 265, 1, 0),
        ],
    );
    store(
        "-5303133225717603728",
        Kind::AbandonedCamp,
        [182, 67, -179],
        &[
            (0, 346, 1, 0),
            (1, 30, 1, 0),
            (2, 30, 1, 0),
            (3, 352, 2, 0),
            (4, 352, 3, 0),
            (5, 820, 1, 0),
        ],
    );
    // This barrel's old generic bread occupied slot zero ahead of the rod.
    store(
        "-7155078535123692997",
        Kind::AbandonedCamp,
        [102, 65, 399],
        &[
            (0, 297, 1, 0),
            (1, 346, 1, 0),
            (2, 281, 1, 0),
            (21, 265, 2, 0),
            (24, 265, 2, 0),
            (26, 265, 1, 0),
        ],
    );
    store(
        "-7407465778742464271",
        Kind::AbandonedCamp,
        [389, 91, 84],
        &[(0, 373, 1, 4101), (1, 373, 1, 8194), (2, 822, 1, 0)],
    );
    // Neither of these stores selected any supplies. Keep one actual prize.
    store(
        "-6563081899685826520",
        Kind::AbandonedCamp,
        [29, 69, -454],
        &[(0, 334, 2, 0), (1, 780, 1, 0)],
    );
    store(
        "-7745323188164827483",
        Kind::AbandonedCamp,
        [420, 89, -218],
        &[(0, 345, 1, 0), (1, 840, 1, 0), (2, 820, 1, 0)],
    );
}

#[test]
fn secret_drinks_are_two_separate_draws_including_misses_and_duplicates() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind as Potion};
    let mut pairs = std::collections::BTreeSet::new();
    for roll in 0..512 {
        let mut actual = [None; 27];
        actual[8] = Some(Stack::one(297));
        camp(&mut actual, roll, Block::CopperChest);
        let first = mix(roll + 1);
        let second = mix(first.wrapping_add(1));
        let draws = [first % 5, second % 5];
        pairs.insert(draws);
        let mut expected = Vec::new();
        for t in draws {
            let kind = match t {
                1 => Potion::Healing,
                2 => Potion::Leaping,
                3 => Potion::NightVision,
                4 => Potion::Swiftness,
                _ => continue,
            };
            expected.push(
                Formula::find(kind, Grade::Base)
                    .unwrap()
                    .stack(Delivery::Drink),
            );
        }
        if expected.is_empty() {
            expected.push(Stack::one(264));
        }
        assert_eq!(actual.into_iter().flatten().collect::<Vec<_>>(), expected);
    }
    assert_eq!(pairs.len(), 25);
}

#[test]
fn old_new_and_emptied_stores_are_final_on_reload() {
    for (seed, kind, p) in [
        (
            "-8068238411832648494",
            Kind::SavannaVillage,
            [-345, 68, -162],
        ),
        ("-7407465778742464271", Kind::AbandonedCamp, [389, 91, 84]),
    ] {
        let seed = seed_from_text(seed);
        let source = ChestSource::Landmark(kind);
        let generic = super::super::super::initial_contents(seed, p, source);
        let mut old = Life::default();
        old.prepare_chest(seed, Generator::Watersheds, p, Some(source));
        assert_eq!(old.chest(p), Some(&generic));
        let mut current = Life::default();
        current.prepare_chest(seed, Generator::Fields, p, Some(source));
        let new = *current.chest(p).unwrap();
        assert_ne!(new, generic);
        for inventory in [generic, new, [None; 27]] {
            current.environment.chests.insert(p, inventory);
            current = serde_json::from_slice(&serde_json::to_vec(&current).unwrap()).unwrap();
            current.prepare_chest(seed, Generator::Fields, p, Some(source));
            assert_eq!(current.chest(p), Some(&inventory));
        }
        // A source without an original container must never be reclassified.
        let p = [p[0], p[1] + 10, p[2]];
        current.prepare_chest(seed, Generator::Fields, p, Some(source));
        assert_eq!(
            current.chest(p),
            Some(&super::super::super::initial_contents(seed, p, source))
        );
    }
}
