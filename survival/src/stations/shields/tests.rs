use super::*;
use crate::{
    Components, CraftGrid, Inventory, Pack, Slot,
    enchant::Enchantments,
    life::{Explorer, Station},
    workshop::Kind,
};

fn flag(id: u16, dyes: &[u8]) -> Stack {
    let mut banner = Stack::one(id);
    for (i, &dye) in dyes.iter().enumerate() {
        let pattern = [1u8, 32, 35, 44, 2, 43][i];
        banner.meta |= ((u64::from(pattern) << 4) | u64::from(dye)) << (i * 10);
    }
    assert!(banner.valid());
    banner
}

fn check(banner: Stack) -> Stack {
    let shield = Stack::one(SHIELD).decorate_shield(banner).unwrap();
    assert!(shield.valid_for_transfer());
    assert_eq!(shield.shield_banner(), Some(banner));
    let Some(Components::Equipment(gear)) = shield.components() else {
        panic!("decorated shield must remain equipment")
    };
    assert_eq!(gear.shield_banner, Some(banner));
    assert_eq!(shield.public_cargo(), shield);
    assert!(shield.valid_public_cargo());
    shield
}

#[test]
fn every_motif_dye_base_and_outpost_prefix_retains_its_ordered_layers() {
    assert_eq!((palettes(2).len(), palettes(3).len()), (120, 560));
    let mut unique = std::collections::BTreeSet::new();
    for id in 4257..=4272 {
        for pattern in 1..=44u64 {
            for dye in 0..16 {
                let banner = Stack {
                    id,
                    meta: (pattern << 4) | dye,
                    count: 1,
                };
                if matches!(pattern, 33 | 34) {
                    assert!(Stack::one(SHIELD).decorate_shield(banner).is_none());
                } else {
                    assert!(unique.insert(check(banner).meta));
                }
            }
        }
        for dyes in [
            &[][..],
            &[15, 0],
            &[0, 1, 2],
            &[15, 11, 2, 7],
            &[0, 5, 0, 15, 5],
            &[8, 8, 8, 8, 8],
            &[0, 15, 15, 0, 0, 15],
            &[15; 6],
        ] {
            check(flag(id, dyes));
        }
    }
    assert_eq!(unique.len(), 16 * 42 * 16);
    for n in 0..=8 {
        check(outpost(n));
    }
    for n in [2, 3] {
        for &mask in palettes(n) {
            let dyes = (0..16u8)
                .filter(|&d| mask & (1 << d) != 0)
                .cycle()
                .take(if n == 2 { 6 } else { 5 })
                .collect::<Vec<_>>();
            check(flag(4272, &dyes));
        }
    }
}

#[test]
fn every_legacy_wear_unbreaking_and_work_state_survives_decoration() {
    let banner = flag(4260, &[3, 5, 5, 3, 5, 3]);
    let visible = check(banner);
    let mut unique = std::collections::BTreeSet::new();
    for rank in 0..=3 {
        for work in 0..=7 {
            let tag = if work > 0 { (7 | work << 3) << 13 } else { 0 };
            for damage in 0..336 {
                let meta = (rank << 58) | tag | damage;
                let old = Stack::checked(SHIELD, meta, 1).unwrap();
                assert_eq!(old.shield_banner(), None);
                let painted = old.decorate_shield(banner).unwrap();
                assert!(unique.insert(painted.meta));
                assert!(painted.valid_for_transfer());
                assert_eq!(painted.damage(), damage as u16);
                assert_eq!(painted.spells().level(34), rank as u8);
                assert_eq!(painted.previous_work(), work as u8);
                assert_eq!(painted.work_tag(), old.work_tag());
                assert_eq!(painted.shield_banner(), Some(banner));
                assert_eq!(painted.public_cargo(), visible);
                if matches!(damage, 0 | 335) {
                    for item in [old, painted] {
                        let bytes = serde_json::to_vec(&item).unwrap();
                        assert_eq!(serde_json::from_slice::<Stack>(&bytes).unwrap(), item);
                    }
                }
            }
        }
    }
    assert_eq!(unique.len(), 336 * 4 * 8);
}

#[test]
fn spent_invalid_and_redundant_design_words_are_rejected() {
    // The first six-layer palette is {0, 1}. A monochrome zero design
    // spelled with the second palette {0, 2} must fail canonical decoding.
    let alias = FIRST + (START[6] + 84u64.pow(6)) * BASES;
    for meta in [
        336,
        4 << 58,
        7 << 58,
        (FIRST << GEAR_BITS) | 336,
        alias << GEAR_BITS,
        (OUTPOST + 9) << GEAR_BITS,
        u64::MAX,
    ] {
        let item = Stack {
            meta,
            ..Stack::one(SHIELD)
        };
        assert!(!item.valid_for_transfer());
        assert!(serde_json::from_slice::<Stack>(&serde_json::to_vec(&item).unwrap()).is_err());
    }
}

#[test]
fn decoration_consumes_one_real_banner_only_when_the_result_fits() {
    let banner = flag(4267, &[4, 9, 12]);
    let shield = Stack::one(SHIELD);
    let painted = check(banner);
    for table in [false, true] {
        for swap in [false, true] {
            let mut pack = Pack::default();
            let end = if table { 8 } else { 4 };
            let (a, b) = if swap { (0, end) } else { (end, 0) };
            pack.grid.slots[a] = Some(shield);
            pack.grid.slots[b] = Some(Stack { count: 2, ..banner });
            let before = pack.grid.slots;
            pack.cursor = Some(Stack::one(1));
            assert!(pack.take_result(table, None).is_none());
            assert_eq!(pack.grid.slots, before);
            assert_eq!(pack.take_result(table, Some(Slot::Bag(0))), Some(painted));
            assert_eq!(pack.items.bag[0], Some(painted));
            assert_eq!(pack.grid.slots[a], None);
            assert_eq!(pack.grid.slots[b], Some(banner));
            assert_eq!(pack.grid.slots.iter().flatten().count(), 1);
            pack.grid.slots[a] = Some(painted);
            assert!(pack.grid.result(table).is_none());
            assert!(pack.grid.shield_hint().unwrap().contains("without"));
        }
    }
    for too_many in [
        flag(4258, &[1, 2, 3, 4, 1]),
        flag(4257, &[0, 0, 1, 2, 2, 0]),
    ] {
        let mut grid = CraftGrid::default();
        grid.slots[0] = Some(shield);
        grid.slots[1] = Some(too_many);
        let before = grid.slots;
        assert!(grid.collect(false, &mut Inventory::default()).is_none());
        assert!(grid.shield_hint().unwrap().contains("colors"));
        assert_eq!(grid.slots, before);
        grid.slots[1] = too_many.wash_banner();
        assert!(grid.result(false).is_some());
    }
}

#[test]
fn repairs_books_and_grinding_keep_the_only_design_and_reject_competing_ones() {
    let banner = Stack::ominous_banner();
    let mut painted = check(banner);
    painted.set_damage(317);
    let mut actor = Explorer::default();
    actor.station = Station::Workshop([0; 3], Kind::Anvil);
    actor.pack.grid.slots[0] = Some(painted);
    let mut rank = Enchantments::default();
    rank.add(34, 3);
    actor.pack.grid.slots[1] = Stack::checked(403, rank.book_data().unwrap(), 1);
    let enchanted = actor.workshop().unwrap().result;
    assert_eq!(enchanted.spells(), rank);
    assert_eq!(enchanted.previous_work(), 1);
    assert_eq!(enchanted.shield_banner(), Some(banner));
    actor.pack.grid.slots[0] = Some(enchanted);
    for plank in crate::creative::variants().filter(|s| s.id == 5) {
        actor.pack.grid.slots[1] = Some(Stack { count: 2, ..plank });
        let offer = actor.workshop().unwrap();
        assert_eq!(offer.used, [1, 2, 0]);
        assert_eq!(offer.levels, 3);
        assert_eq!(offer.result.damage(), 317 - 2 * 84);
        assert_eq!(offer.result.spells(), rank);
        assert_eq!(offer.result.previous_work(), 2);
        assert_eq!(offer.result.shield_banner(), Some(banner));
    }
    actor.station = Station::Workshop([0; 3], Kind::Grindstone);
    actor.pack.grid.slots[1] = None;
    assert_eq!(actor.workshop().unwrap().result, painted);
    let plain = Stack::checked(SHIELD, 310, 1).unwrap();
    let other = check(flag(4258, &[0, 2]));
    for [a, b] in [[plain, enchanted], [enchanted, plain]] {
        let cells = &mut actor.pack.grid.slots;
        cells[..2].copy_from_slice(&[Some(a), Some(b)]);
        let fixed = actor.pack.grid.result(false).unwrap();
        assert_eq!(fixed.damage(), 317 + 310 - 336 - 336 / 20);
        assert_eq!(fixed.shield_banner(), Some(banner));
        assert_eq!(fixed.previous_work(), 0);
        assert_eq!(fixed.spells(), Enchantments::default());
        for kind in [Kind::Grindstone, Kind::Anvil] {
            actor.station = Station::Workshop([0; 3], kind);
            let result = actor.workshop().unwrap().result;
            assert_eq!(result.shield_banner(), Some(banner));
            if kind == Kind::Anvil {
                assert_eq!(result.spells(), rank);
                assert_eq!(result.previous_work(), 2);
            } else {
                assert_eq!(result, fixed);
            }
        }
    }
    actor.pack.grid.slots[..2].copy_from_slice(&[Some(painted), Some(other)]);
    assert!(actor.pack.grid.result(false).is_none());
    for kind in [Kind::Grindstone, Kind::Anvil] {
        actor.station = Station::Workshop([0; 3], kind);
        assert!(actor.workshop().is_none());
    }
}
