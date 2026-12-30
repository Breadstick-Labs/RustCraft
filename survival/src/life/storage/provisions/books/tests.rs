use super::*;
use crate::{enchant::SOUL_SPEED, life::Life};
use rustcraft_voxel::Generator;
use std::collections::BTreeSet;

#[test]
fn ordinary_books_fill_only_empty_slots_on_the_original_ticket_streams() {
    type Fill = fn(&mut Chest, u64);
    use ChestSource::{Dungeon, Landmark, Mine};
    // Frequencies over 4096 sites include misses and repeated hits. A mine
    // uses 10 tickets of 71 and a large ruin uses 5 of 23, each drawn once.
    let sources: [(Fill, usize, usize); 7] = [
        (|c, s| add(c, s, Mine), 570, 0),
        (|c, s| add(c, s, Dungeon), 580, 27),
        (|c, s| add(c, s, Landmark(Kind::DesertPyramid)), 984, 73),
        (|c, s| add(c, s, Landmark(Kind::PillagerOutpost)), 437, 11),
        (|c, s| city(c, mix(s ^ 0x73_6375_6c6b)), 1749, 267),
        (mansion, 786, 48),
        (|c, s| large_ruin(c, mix(s ^ 346)), 891, 0),
    ];
    let mut grades = BTreeSet::new();
    let full = [Some(Stack::one(264)); 27];
    for (fill, expected, repeats) in sources {
        let mut total = 0;
        let mut multi = 0;
        for i in 0..4096 {
            let site = mix(i);
            let mut slots = [None; 27];
            fill(&mut slots, site);
            multi += usize::from(slots[1].is_some());
            for item in slots.into_iter().flatten() {
                assert!(item.valid_for_transfer());
                assert_eq!((item.id, item.count, item.previous_work()), (403, 1, 0));
                assert_eq!(item.spells().names().count(), 1);
                assert_eq!(item.spells().level(SOUL_SPEED), 0);
                grades.insert(item.meta);
                total += 1;
            }
            let mut occupied = full;
            fill(&mut occupied, site);
            assert_eq!(occupied, full);
            occupied[19] = None;
            fill(&mut occupied, site);
            assert_eq!(occupied[19], slots[0]);
            occupied[19] = full[19];
            assert_eq!(occupied, full);
        }
        assert_eq!((total, multi), (expected, repeats));
    }
    assert_eq!(grades.len(), 78);
}

#[test]
fn first_open_keeps_the_exact_grade_and_never_refills_a_saved_inventory() {
    use ChestSource::{Dungeon, Landmark, Mine};
    let p = [1, 2, 3];
    for (seed, source, meta) in [
        (17, Mine, 1283),                           // ticket 56
        (17, Dungeon, 1050),                        // 88, 138
        (0, Landmark(Kind::DesertPyramid), 1073),   // 178, 202, 188
        (2, Landmark(Kind::PillagerOutpost), 1299), // 21, 17
    ] {
        let mut life = Life::default();
        let source = Some(source);
        life.prepare_chest(seed, Generator::Watersheds, p, source);
        let old = *life.chest(p).unwrap();
        assert!(old.iter().flatten().all(|s| s.id != 403));
        let mut fresh = Life::default();
        fresh.prepare_chest(seed, Generator::Fields, p, source);
        let stock = *fresh.chest(p).unwrap();
        let book = Stack::checked(403, meta, 1).unwrap();
        let index = stock.iter().position(|&s| s == Some(book)).unwrap();
        let mut spent = stock;
        spent[index] = None;
        for saved in [old, stock, spent, [None; 27]] {
            life.environment.chests.insert(p, saved);
            let mut loaded: Life =
                serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            loaded.prepare_chest(seed, Generator::Fields, p, source);
            assert_eq!(loaded.chest(p), Some(&saved));
        }
    }
}

#[test]
fn large_ruin_books_never_duplicate_a_rod_apple_or_chart() {
    for ticket in 0..23 {
        let mut chest = [None; 27];
        super::super::ruin(&mut chest, ticket, true);
        large_ruin(&mut chest, ticket);
        let expected = match ticket {
            0 => Some(322),
            1..=5 => Some(403),
            8..=12 => Some(346),
            13..=22 => Some(823),
            _ => None,
        };
        assert_eq!(chest[0].map(|s| s.id), expected);
        assert!(chest[1..].iter().all(Option::is_none));
    }
}

#[test]
fn level_thirty_pools_preserve_multiple_hits_and_every_supported_stack() {
    use ChestSource::{Landmark, Stronghold};
    let mut ranks = BTreeSet::new();
    let full = [Some(Stack::one(340)); 27];
    for (source, expected) in [
        // Jungle: 2 to 6 draws, one ticket of 89. Library: 2 to 10
        // draws with ten book tickets of 52.
        (Landmark(Kind::JunglePyramid), (189, 2, 128)),
        (Stronghold, (4676, 1287, 3007)),
    ] {
        let (mut total, mut repeated, mut mixed) = (0, 0, 0);
        for i in 0..4096 {
            let mut slots = [None; 27];
            add(&mut slots, mix(i), source);
            repeated += usize::from(slots[1].is_some());
            for item in slots.into_iter().flatten() {
                assert!(item.valid_for_transfer());
                assert_eq!((item.id, item.count, item.previous_work()), (403, 1, 0));
                let spells = item.spells();
                assert_eq!(spells.level(SOUL_SPEED), 0);
                assert_eq!(spells.book_data(), Some(item.meta));
                ranks.extend(spells.names());
                mixed += usize::from(spells.names().count() > 1);
                total += 1;
            }
            let mut occupied = full;
            add(&mut occupied, mix(i), source);
            assert_eq!(occupied, full);
            occupied[24] = None;
            add(&mut occupied, mix(i), source);
            assert_eq!(occupied[24], slots[0]);
            occupied[24] = full[24];
            assert_eq!(occupied, full);
        }
        assert_eq!((total, repeated, mixed), expected);
    }
    assert_eq!(ranks.len(), 40);
    assert!(ranks.contains(&("Frost Walker", 2)));
    assert!(ranks.contains(&("Lunge", 3)));
    assert!(ranks.contains(&("Power", 4)));
}

#[test]
fn a_library_book_keeps_its_ranks_on_reload_and_applies_only_matching_marks() {
    use crate::{
        enchant::{FROST_WALKER, POWER},
        life::{Explorer, Station},
        workshop::Kind as StationKind,
    };
    let p = [1, 2, 3];
    let source = Some(ChestSource::Stronghold);
    let mut life = Life::default();
    life.prepare_chest(0, Generator::Fields, p, source);
    let stock = *life.chest(p).unwrap();
    let mut restored: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    restored.prepare_chest(0, Generator::Fields, p, source);
    assert_eq!(restored.chest(p), Some(&stock));
    let books: Vec<_> = stock
        .into_iter()
        .flatten()
        .filter(|s| s.id == 403)
        .collect();
    assert_eq!(books.len(), 2);
    let marks = books[0].spells();
    assert_eq!(marks.names().count(), 3);
    assert_eq!(
        (marks.level(0), marks.level(19), marks.level(POWER)),
        (2, 2, 3)
    );
    assert_eq!(books[1].spells().level(1), 3);

    let mut smith = Explorer {
        station: Station::Workshop(p, StationKind::Anvil),
        ..Explorer::default()
    };
    smith.pack.grid.slots[1] = Some(books[0]);
    for (item, spell, rank) in [(276, 19, 2), (261, POWER, 3)] {
        smith.pack.grid.slots[0] = Some(Stack::one(item));
        let quote = smith.workshop().unwrap();
        assert_eq!(quote.levels, rank);
        assert_eq!(quote.result.spells().names().count(), 1);
        assert_eq!(quote.result.spells().level(spell), rank);
    }

    let mut boots = Stack::one(301).with_trim(760, Stack::one(775)).unwrap();
    boots.set_damage(56);
    boots.record_work(1);
    let mut worn = Enchantments::default();
    worn.add(34, 3);
    worn.add(FROST_WALKER, 2);
    boots.enchant(worn);
    let tinted = boots.with_armor_tint([13, 234, 85]).unwrap();
    smith.pack.grid.slots[0] = Some(tinted);
    let quote = smith.workshop().unwrap();
    let result = quote.result;
    assert_eq!(quote.levels, 3 + 2);
    assert_eq!(result.leather_tint(), tinted.leather_tint());
    assert_eq!(result.trim(), tinted.trim());
    assert_eq!((result.damage(), result.previous_work()), (56, 3));
    worn.add(0, 2);
    assert_eq!(result.spells(), worn);
    assert!(result.valid_for_transfer());
    restored.environment.chests.insert(p, [None; 27]);
    restored.prepare_chest(0, Generator::Fields, p, source);
    assert_eq!(restored.chest(p), Some(&[None; 27]));
}
