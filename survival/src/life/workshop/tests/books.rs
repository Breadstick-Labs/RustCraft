use super::*;
use crate::enchant::{Enchantments, FROST_WALKER, LUCK_OF_THE_SEA, LURE};

fn book(frost: u8, luck: u8, lure: u8) -> Stack {
    let mut spells = Enchantments::default();
    spells.add(FROST_WALKER, frost);
    spells.add(LUCK_OF_THE_SEA, luck);
    spells.add(LURE, lure);
    let mut stack = Stack::one(403);
    stack.enchant(spells);
    assert_eq!(stack.spells(), spells);
    stack
}

#[test]
fn book_ranks_preserve_frost_walker_saves_and_prior_work() {
    let mut seen = std::collections::BTreeSet::new();
    for frost in 0..=2 {
        for luck in 0..=3 {
            for lure in 0..=3 {
                if frost | luck | lure == 0 {
                    continue;
                }
                let plain = book(frost, luck, lure);
                if luck | lure == 0 {
                    assert_eq!(plain.meta, u64::from(frost - 1));
                }
                for prior in 0u64..8 {
                    let work = if prior == 0 {
                        0
                    } else {
                        (7 | prior << 3) << 13
                    };
                    let saved = Stack {
                        meta: plain.meta | work,
                        ..plain
                    };
                    assert!(seen.insert(saved.meta));
                    assert!(saved.valid() && saved.valid_for_transfer());
                    assert_eq!(saved.damage(), 0);
                    assert_eq!(saved.work_tag(), work);
                    assert_eq!(saved.spells(), plain.spells());
                    let raw = serde_json::to_value(saved).unwrap();
                    assert_eq!(raw["meta"]["material"], saved.meta);
                    assert_eq!(serde_json::from_value::<Stack>(raw).unwrap(), saved);
                }
            }
        }
    }
    for meta in [
        2,
        0x100,
        0x110,
        0x131,
        0x171, // Frost Walker III, even alongside two legal ranks.
        0x201,
        5 << 10,
        7 << 13,
        1 << 53,
    ] {
        let invalid = Stack {
            meta,
            ..Stack::one(403)
        };
        assert!(!invalid.valid() && !invalid.valid_for_transfer());
        assert!(serde_json::from_value::<Stack>(serde_json::to_value(invalid).unwrap()).is_err());
    }
}

#[test]
fn mixed_books_charge_only_for_enchantments_the_target_can_use() {
    let luck = book(0, 2, 0);
    let lure = book(0, 0, 2);
    let (_, _, a) = open(Block::Anvil, &[luck, lure]);
    let first = a.workshop().unwrap();
    assert_eq!(first.levels, 4);
    assert_eq!(first.result.spells(), book(0, 2, 2).spells());
    let (_, _, a) = open(Block::Anvil, &[first.result, book(2, 0, 2)]);
    let second = a.workshop().unwrap();
    assert_eq!(second.levels, 1 + 4 + 6);
    assert_eq!(second.result.spells(), book(2, 2, 3).spells());
    assert_eq!(
        crate::labels::tooltip::describe(second.result, Default::default()).plain(),
        "Enchanted Book\nFrost Walker II\nLuck of the Sea II\nLure III"
    );
    let (_, _, a) = open(Block::Grindstone, &[second.result]);
    let grind = a.workshop().unwrap();
    assert_eq!(grind.result, Stack::one(340));
    assert_eq!(grind.power, 20 + 24 + 33);

    for (id, donor) in [
        (313, luck),
        (346, Stack::one(403)),
        (261, second.result),
        (310, second.result),
    ] {
        let (_, _, a) = open(Block::Anvil, &[Stack::one(id), donor]);
        assert!(a.workshop().is_none());
    }
    let (_, _, a) = open(Block::Anvil, &[Stack::one(313), second.result]);
    let boots = a.workshop().unwrap();
    assert_eq!(boots.levels, 3 + 4);
    assert_eq!(boots.result.spells(), book(2, 0, 0).spells());

    let mut rod = Stack {
        meta: 63,
        ..Stack::one(346)
    };
    let mut magic = Enchantments::default();
    magic.add(34, 3);
    magic.add(LUCK_OF_THE_SEA, 2);
    rod.enchant(magic);
    let (mut life, mut world, mut a) = open(Block::Anvil, &[rod, second.result]);
    a.gear.levels = 20;
    let offer = a.workshop().unwrap();
    assert_eq!(offer.levels, 3 + 6 + 6);
    let mut expected = book(0, 3, 3).spells();
    expected.add(34, 3);
    assert_eq!(offer.result.spells(), expected);
    assert_eq!(offer.result.damage(), 63);
    let take = offer.command(Target::Cursor);
    a.pack.grid.slots[1] = Some(lure);
    life.act(&mut world, &mut a, AIM, false, Some(take));
    assert_eq!(a.gear.levels, 20);
    assert!(a.pack.cursor.is_none());
    assert_eq!(a.pack.grid.slots[0], Some(rod));
    a.pack.grid.slots[1] = Some(second.result);
    for _ in 0..2 {
        life.act(&mut world, &mut a, AIM, false, Some(take));
    }
    assert_eq!(a.gear.levels, 5);
    assert!(a.pack.grid.slots.iter().all(Option::is_none));
    assert_eq!(a.pack.cursor, Some(offer.result));
    let (_, _, a) = open(Block::Anvil, &[offer.result, second.result]);
    assert!(a.workshop().is_none());
}

#[test]
fn fishing_books_charge_two_levels_per_rank_and_reject_unrelated_gear() {
    for rank in 1..=3 {
        for (donor, meta) in [
            (book(0, rank, 0), 256 + u64::from(rank)),
            (book(0, 0, rank), 256 + 4 * u64::from(rank)),
        ] {
            assert_eq!(donor.meta, meta);
            let (_, _, a) = open(Block::Anvil, &[Stack::one(346), donor]);
            let offer = a.workshop().unwrap();
            assert_eq!(offer.levels, 2 * rank);
            assert_eq!(offer.result.spells(), donor.spells());
            for target in [261, 278, 313] {
                let (_, _, a) = open(Block::Anvil, &[Stack::one(target), donor]);
                assert!(a.workshop().is_none(), "{target} {donor:?}");
            }
        }
    }
}

#[test]
fn mixed_book_prior_work_survives_separate_boot_and_rod_quotes() {
    let saved = |data: u64| Stack {
        meta: data | (15 << 13),
        ..Stack::one(403)
    };
    let mixed = saved(0x141); // Soul Speed I and Luck of the Sea I.
    assert!(mixed.valid() && mixed.valid_for_transfer());
    let raw = serde_json::to_vec(&mixed).unwrap();
    let read: Stack = serde_json::from_slice(&raw).unwrap();
    assert_eq!(read, mixed);
    for (id, eligible) in [(313, saved(0x140)), (346, saved(0x101))] {
        let target = Stack::one(id);
        let (_, _, solo) = open(Block::Anvil, &[target, eligible]);
        let expected = solo.workshop().unwrap();
        let (mut life, mut world, mut actor) = open(Block::Anvil, &[target, read]);
        actor.gear.levels = 20;
        let offer = actor.workshop().unwrap();
        assert_eq!(offer.levels, expected.levels);
        assert_eq!(offer.result, expected.result);
        assert_eq!(offer.result.spells(), eligible.spells());
        let take = offer.command(Target::Cursor);
        for _ in 0..2 {
            life.act(&mut world, &mut actor, AIM, false, Some(take));
        }
        assert_eq!(actor.pack.cursor, Some(offer.result));
        assert!(actor.pack.grid.slots.iter().all(Option::is_none));
        assert_eq!(actor.gear.levels, 20 - u32::from(offer.levels));
    }
}

fn graded(spell: u8, rank: u8) -> Stack {
    let mut marks = Enchantments::default();
    marks.add(spell, rank);
    let mut book = Stack::one(403);
    book.enchant(marks);
    assert_eq!(book.spells(), marks);
    book
}

#[test]
fn every_book_grade_applies_to_compatible_equipment_and_grinds_to_a_plain_book() {
    use crate::enchant::{FLAME, INFINITY, LUNGE, POWER, PUNCH, SOUL_SPEED};
    let (_, _, mut smith) = open(Block::Anvil, &[]);
    let (_, _, mut grind) = open(Block::Grindstone, &[]);
    for (id, rank) in crate::enchant::ranks() {
        let target = match id {
            0 | 1 | 3 | 4 => 311,
            2 | FROST_WALKER | SOUL_SPEED => 313,
            5 | 6 => 310,
            16..=21 => 276,
            32..=35 => 278,
            LUNGE => 538,
            POWER | PUNCH | FLAME | INFINITY => 261,
            LUCK_OF_THE_SEA | LURE => 346,
            _ => panic!("missing destination for spell {id}"),
        };
        let donor = graded(id, rank);
        let mut item = Stack::one(target);
        item.set_damage(4);
        smith.pack.grid.slots[0] = Some(item);
        smith.pack.grid.slots[1] = Some(donor);
        let quote = smith
            .workshop()
            .unwrap_or_else(|| panic!("{target} {id} {rank}"));
        assert!(quote.levels >= rank && !quote.affordable);
        assert_eq!(quote.result.damage(), 4);
        assert_eq!(quote.result.previous_work(), 1);
        assert_eq!(donor.active_spells(), Enchantments::default());
        assert_eq!(quote.result.active_spells(), donor.spells());
        assert!(quote.result.valid_for_transfer());
        grind.pack.grid.slots[0] = Some(donor);
        let clean = grind.workshop().unwrap();
        assert_eq!(clean.result, Stack::one(340));
        assert!(clean.power > 0);
    }
}

#[test]
fn book_merges_preserve_every_rank_and_stale_or_incompatible_orders_pay_nothing() {
    use crate::enchant::POWER;
    let sharp = graded(16, 1);
    let (mut life, mut world, mut actor) = open(Block::Anvil, &[sharp, sharp]);
    actor.gear.levels = 1;
    let quote = actor.workshop().unwrap();
    assert_eq!(quote.levels, 2);
    assert_eq!(quote.result.spells().level(16), 2);
    let take = quote.command(Target::Cursor);
    life.act(&mut world, &mut actor, AIM, false, Some(take));
    assert_eq!(actor.workshop(), Some(quote));
    assert_eq!(actor.gear.levels, 1);
    actor.gear.levels = 30;
    for (a, b) in [
        (sharp, graded(17, 1)),
        (graded(POWER, 2), book(1, 0, 0)),
        (Stack::one(261), sharp),
    ] {
        actor.pack.grid.slots[0] = Some(a);
        actor.pack.grid.slots[1] = Some(b);
        assert!(actor.workshop().is_none());
        life.act(
            &mut world,
            &mut actor,
            AIM,
            false,
            Some(quote.command(Target::Cursor)),
        );
        assert_eq!(actor.gear.levels, 30);
        assert_eq!(&actor.pack.grid.slots[..2], &[Some(a), Some(b)]);
        assert_eq!(actor.pack.cursor, None);
    }
    actor.pack.grid.slots[0] = Some(sharp);
    actor.pack.grid.slots[1] = Some(graded(34, 2));
    let bundle = actor.workshop().unwrap();
    assert_eq!(bundle.levels, 2);
    assert_eq!(bundle.result.spells().level(16), 1);
    assert_eq!(bundle.result.spells().level(34), 2);
    assert_eq!(bundle.result.previous_work(), 1);
    let encoded = serde_json::to_vec(&bundle.result).unwrap();
    let restored: Stack = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(restored, bundle.result);
    actor.pack.grid.slots[0] = Some(Stack::one(276));
    actor.pack.grid.slots[1] = Some(restored);
    let apply = actor.workshop().unwrap();
    assert_eq!(apply.levels, 4);
    life.act(
        &mut world,
        &mut actor,
        AIM,
        false,
        Some(apply.command(Target::Cursor)),
    );
    assert_eq!(actor.gear.levels, 26);
    assert_eq!(actor.pack.cursor, Some(apply.result));
    assert_eq!(apply.result.spells(), bundle.result.spells());
    assert!(actor.pack.grid.slots.iter().all(Option::is_none));
}
