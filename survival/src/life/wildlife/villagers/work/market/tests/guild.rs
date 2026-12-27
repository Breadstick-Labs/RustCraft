use super::*;
use Profession::{Armorer, Cartographer, Leatherworker, Mason, Shepherd};
use std::collections::BTreeSet;

fn master(id: u64) -> MarketStock {
    MarketStock {
        id,
        level: 5,
        sold_out: 0,
        expanded_armorer: false,
        prices: None,
    }
}

#[test]
fn all_ten_armorer_offers_remain_reachable_on_legacy_boards() {
    // Of 10 * 6 * 10 combinations, 6 * 3 * 3 would put ten sales on a
    // nine-slot belt. Exercise all remaining sets, including nine sales.
    let look = Outfit {
        profession: Armorer,
        ..FARMER
    };
    let mut draws = BTreeSet::new();
    for id in 1..=10_000 {
        let board = master(id);
        let chosen = board.choices(Armorer);
        if !draws.insert(chosen) {
            continue;
        }
        let mut reached = 0;
        for slot in 0..9 {
            for hand in [None, Some(Stack::one(EMERALD))] {
                if let Some((i, q)) = board.quote(look, slot, hand) {
                    assert_eq!(board.quote(look, slot, Some(q.cost)), Some((i, q)));
                    reached |= 1 << i;
                }
            }
        }
        assert_eq!(reached, chosen);
        assert_eq!(reached.count_ones(), 10);
    }
    assert_eq!(draws.len(), 546);
}

#[test]
fn cartographers_offer_two_separate_local_banner_colours() {
    use Origin::*;
    for (origin, palette) in [
        (Plains, &[0, 4, 6, 12][..]),
        (Desert, &[1, 5, 7, 9, 13]),
        (Jungle, &[4, 12, 13]),
        (Savanna, &[1, 2, 13, 14]),
        (Snowy, &[0, 3, 9, 11, 14]),
        (Swamp, &[3, 10, 15]),
        (Taiga, &[5, 6, 10, 11]),
    ] {
        let outfit = Outfit {
            origin,
            profession: Cartographer,
        };
        let mut colors = BTreeSet::new();
        for id in 1..=128 {
            let [a, b] = [1, 2].map(|slot| {
                let (_, q) = master(id)
                    .quote(outfit, slot, Some(Stack::one(EMERALD)))
                    .unwrap();
                assert_eq!((q.cost, q.stock), (stack(EMERALD, 2), 12));
                colors.insert(q.goods.id - 4257);
                q.goods
            });
            assert_ne!(a, b);
        }
        assert_eq!(colors.into_iter().collect::<Vec<_>>(), palette);
    }
}

#[test]
fn the_loom_carries_each_tint_and_the_saw_retains_its_original_draw() {
    let mut dyes = BTreeSet::new();
    let mut materials = BTreeSet::new();
    let mut colours = BTreeSet::new();
    for id in 1..=512 {
        for profession in [Mason, Shepherd] {
            let outfit = Outfit {
                profession,
                ..FARMER
            };
            let choices = master(id).choices(profession);
            let mut requests = BTreeSet::new();
            let mut sales = BTreeSet::new();
            for (_, q) in listings::offers(outfit, id, 0, choices) {
                if q.cost.id == EMERALD {
                    assert!(sales.insert((q.goods.id, q.goods.meta)));
                    match q.goods.id {
                        35 | 171 | 355 | 159 | 235 => {
                            colours.insert((q.goods.id, q.goods.meta));
                        }
                        4257..=4272 => {
                            colours.insert((4257, q.goods.id as u64 - 4257));
                        }
                        _ => {}
                    }
                } else {
                    assert!(requests.insert((q.cost.id, q.cost.meta)));
                    if let Some(dye) = q.cost.dye_color() {
                        assert_eq!(q.cost.count, 12);
                        dyes.insert(dye);
                    }
                    if q.cost.id == 35 {
                        materials.insert(q.cost.meta);
                    }
                }
            }
            if profession == Mason {
                let legacy = Career {
                    experience: 250,
                    ..Default::default()
                }
                .orders(id);
                for (item, meta) in [(161, 0), (161, 1), (161, 2), (560, 0)] {
                    let hand = Stack {
                        meta,
                        ..Stack::one(item)
                    };
                    let prior = Mason
                        .offer_with_orders(Some(hand), legacy, true, false)
                        .unwrap();
                    assert_eq!(requests.contains(&(item, meta)), prior.buys.matches(hand));
                }
            }
        }
    }
    assert_eq!(dyes, (0..16).collect());
    assert_eq!(materials, BTreeSet::from([0, 7, 12, 15]));
    for item in [35, 171, 355, 159, 235, 4257] {
        for tint in 0..16 {
            assert!(colours.contains(&(item, tint)));
        }
    }
}

#[test]
fn bone_meal_cannot_pay_for_white_dye_and_wrong_stone_cannot_replace_raw_stone() {
    let mut buyer = Explorer::default();
    for (job, post, need, wrong) in [
        (
            Shepherd,
            Block::Loom,
            stack(721, 12),
            Stack {
                meta: 15,
                ..stack(351, 12)
            },
        ),
        (
            Mason,
            Block::Stonecutter,
            stack(161, 16),
            Stack {
                meta: 3,
                ..stack(161, 16)
            },
        ),
    ] {
        let id = (1..=512)
            .find(|&id| {
                let outfit = Outfit {
                    profession: job,
                    ..FARMER
                };
                master(id).quote(outfit, 0, Some(need)).unwrap().1.cost == need
            })
            .unwrap();
        let (mut w, mut life) = food_stall(id, 250, post, job);
        assert!(wrong.valid());
        assert_eq!(trade(&mut w, &mut life, &mut buyer, 0, wrong), Some(wrong));
        assert!(!life.careers[&id].traded);
        assert_eq!(
            trade(&mut w, &mut life, &mut buyer, 0, need),
            Some(Stack::one(EMERALD))
        );
    }
}

#[test]
fn guild_orders_deplete_separately_across_promotion_and_reload() {
    for (job, post, limits, xp) in [
        (
            Cartographer,
            Block::CartographyTable,
            &[12; 6][..],
            &[2u8, 1, 10, 20, 15, 15][..],
        ),
        (
            Mason,
            Block::StonecutterWest,
            &[
                16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 12, 12, 12, 12, 12,
            ],
            &[2, 1, 10, 5, 20, 20, 20, 10, 10, 10, 10, 30, 15, 15, 30, 30],
        ),
        (
            Shepherd,
            Block::LoomEast,
            &[
                16, 16, 12, 16, 16, 16, 16, 16, 16, 12, 12, 16, 16, 12, 12, 12,
            ],
            &[2, 2, 1, 10, 10, 5, 5, 20, 20, 10, 10, 30, 30, 15, 15, 30],
        ),
        (
            Leatherworker,
            Block::Cauldron,
            &[16, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12],
            &[2, 1, 1, 10, 5, 5, 20, 1, 30, 15, 30, 5],
        ),
    ] {
        for (index, &limit) in limits.iter().enumerate() {
            let id = (1..=512)
                .find(|&id| master(id).choices(job) & (1 << index) != 0)
                .unwrap();
            let mut board = master(id);
            board.level = (1..=5)
                .find(|&level| MarketStock { level, ..board }.choices(job) & (1 << index) != 0)
                .unwrap();
            let start = [0, 10, 70, 150, 250][usize::from(board.level - 1)];
            let (mut w, mut life) = food_stall(id, start, post, job);
            let look = life.entities[0].villager().unwrap();
            let (slot, q) = [None, Some(Stack::one(EMERALD))]
                .into_iter()
                .find_map(|hand| {
                    (0..9).find_map(|slot| {
                        let (i, q) = board.quote(look, slot, hand)?;
                        (i == index).then_some((slot, q))
                    })
                })
                .unwrap();
            assert_eq!(q.stock, limit);
            if q.goods.id == 512 {
                assert!(crate::life::horses::Armor::tint(q.goods).is_some());
            }
            let mut customer = Explorer::default();
            // Force the proceeds back into the selected belt slot.
            customer.pack.items.belt.fill(Some(stack(4, 64)));
            customer.pack.items.bag.fill(Some(stack(4, 64)));
            for n in 1..=limit {
                // Independent first-time customers share the same base price and stock.
                customer.owner = u64::from(n);
                assert_eq!(
                    trade(&mut w, &mut life, &mut customer, slot, q.cost),
                    Some(q.goods)
                );
                let expected = start.saturating_add(xp[index].saturating_mul(n)).min(250);
                assert_eq!(life.careers[&id].experience, expected);
                if n == limit - 1 {
                    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                }
            }
            assert_eq!(
                trade(&mut w, &mut life, &mut customer, slot, q.cost),
                Some(q.cost)
            );
            let stock = life.careers[&id].market_stock(id, job).unwrap();
            assert_eq!(stock.sold_out, 1 << index);
            assert!(quote(&life, slot, Some(q.cost)).sold_out);
            assert!(life.careers[&id].orders(id).is_none());
        }
    }
}

#[test]
fn master_armorers_keep_all_six_hundred_draws_in_reach() {
    let look = Outfit {
        profession: Armorer,
        ..FARMER
    };
    let mut draws = BTreeSet::new();
    let mut overflow = 0;
    let mut career = Career {
        produce: Some(Supply(Counters::Armorer {
            armorer: [0; 18],
            expanded: true,
        })),
        ..Default::default()
    };
    let emerald = Some(Stack::one(EMERALD));
    for id in 1..=10_000 {
        let mut prior = 0;
        for xp in [0, 10, 70, 150, 250] {
            career.experience = xp;
            let board = career.market_stock(id, Armorer).unwrap();
            assert!(board.fits(Armorer));
            let chosen = board.choices(Armorer);
            assert_eq!(prior & chosen, prior);
            prior = chosen;
        }
        let board = career.market_stock(id, Armorer).unwrap();
        if !draws.insert(prior) {
            continue;
        }
        let mut reached = 0;
        for slot in 0..9 {
            for hand in [None, emerald] {
                let plain = board.quote(look, slot, hand);
                let alternate = board.quote_with_hero(look, slot, hand, 0, true);
                if alternate != plain {
                    assert_eq!(slot, 8);
                    assert_eq!(plain.unwrap().1.goods.id, 310);
                    assert_eq!(alternate.unwrap().1.goods.id, 311);
                    overflow += usize::from(hand == emerald);
                }
                for (sneaking, q) in [(false, plain), (true, alternate)] {
                    if let Some((i, q)) = q {
                        assert_eq!(
                            board.quote_with_hero(look, slot, Some(q.cost), 0, sneaking),
                            Some((i, q))
                        );
                        reached |= 1 << i;
                    }
                }
            }
        }
        assert_eq!(reached, prior);
        assert_eq!(reached.count_ones(), 10);
        for slot in [9, usize::MAX] {
            assert!(
                board
                    .quote_with_hero(look, slot, emerald, 0, true)
                    .is_none()
            );
        }
    }
    assert_eq!((draws.len(), overflow), (600, 54));
}

#[test]
fn legacy_armorer_does_not_reroll_an_old_request_or_refill_the_last_piece() {
    let (w, life) = food_stall(19, 250, Block::BlastFurnaceEast, Armorer);
    let mut old = serde_json::to_value(&life.careers[&19]).unwrap();
    let used = &mut old["produce"];
    assert!(used.as_object_mut().unwrap().remove("expanded").is_some());
    let mut resident: Career = serde_json::from_value(old.clone()).unwrap();
    resident.update_market(&w, Armorer);
    assert_eq!(serde_json::to_value(&resident).unwrap(), old);

    old["traded"] = true.into();
    old["produce"]["armorer"][9] = 12.into();
    old["produce"]["armorer"][12] = 12.into();
    old["produce"]["armorer"][17] = 3.into();
    let mut resident: Career = serde_json::from_value(old.clone()).unwrap();
    resident.update_market(&w, Armorer);
    assert_eq!(serde_json::to_value(&resident).unwrap(), old);
    let board = resident.market_stock(19, Armorer).unwrap();
    assert_eq!(board.sold_out, (1 << 4) | (1 << 5) | (1 << 9));
    let look = Outfit {
        profession: Armorer,
        ..FARMER
    };
    for (slot, pay, goods) in [(0, 327, 388), (4, 388, 303), (8, 388, 311)] {
        let quote = board.quote(look, slot, Some(Stack::one(pay))).unwrap();
        assert!(quote.1.sold_out);
        assert_eq!(quote.1.goods.id, goods);
        assert_eq!(
            board.quote_with_hero(look, slot, Some(Stack::one(pay)), 0, true),
            Some(quote)
        );
    }
    resident.produce.as_mut().unwrap().restock();
    assert_eq!(resident.market_stock(19, Armorer), Some(master(19)));
}

#[test]
fn only_distinct_armorer_rows_can_signal_an_alternative_draw() {
    let expanded = MarketStock {
        expanded_armorer: true,
        ..master(19)
    };
    assert!(expanded.fits(Armorer));
    assert!(!expanded.fits(Mason));
    assert!(
        !MarketStock {
            level: 2,
            ..expanded
        }
        .well_formed()
    );
    assert!(!MarketStock { id: 1, ..expanded }.well_formed());
    assert!(
        !MarketStock {
            sold_out: 1024,
            ..expanded
        }
        .well_formed()
    );
    assert!(
        MarketStock {
            sold_out: 1023,
            ..expanded
        }
        .fits(Armorer)
    );
}
