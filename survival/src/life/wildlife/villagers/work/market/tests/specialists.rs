use super::*;
use crate::enchant::{FROST_WALKER, LUCK_OF_THE_SEA, LURE};
use Profession::{
    Armorer, Cartographer, Cleric, Fletcher, Leatherworker, Librarian, Mason, Shepherd, Toolsmith,
    Weaponsmith,
};

#[test]
fn all_post_identities_and_launch_prices_survive_promotion() {
    use Profession::*;
    let mut world = World::with_generator(15, Generator::Watersheds);
    let mut old = World::with_generator(15, Generator::Launch);
    // Job, dedicated post, basic post and base, payment, purchase price and goods.
    for (job, post, top, base, payment, price, goods) in [
        (Armorer, 4294, 61, 42, stack(263, 15), 5, stack(306, 1)),
        (Butcher, 4295, 61, 17, stack(319, 7), 1, stack(320, 5)),
        (Cartographer, 4291, 58, 20, stack(339, 24), 7, stack(345, 1)),
        (Cleric, 117, 117, 1, stack(367, 32), 1, stack(331, 2)),
        (Farmer, 4289, 58, 86, stack(296, 20), 1, stack(297, 6)),
        (Fisherman, 4250, 54, 5, stack(287, 20), 1, stack(350, 6)),
        (Fletcher, 4292, 58, 13, stack(280, 32), 1, stack(262, 16)),
        (Leatherworker, 118, 118, 1, stack(334, 6), 3, stack(300, 1)),
        (Librarian, 4290, 47, 5, stack(339, 24), 9, stack(47, 1)),
        (Mason, 149, 58, 1, stack(337, 10), 1, stack(336, 10)),
        (Shepherd, 4293, 58, 35, stack(35, 18), 2, stack(359, 1)),
        (Toolsmith, 4300, 58, 42, stack(263, 15), 1, stack(274, 1)),
        (Weaponsmith, 4299, 61, 4, stack(263, 15), 3, stack(258, 1)),
    ] {
        let post = Block::from_launch_id(post).unwrap();
        let (w, mut life) = food_stall(1, 0, post, job);
        let seller = &life.entities[0];
        let mut prior = None;
        for xp in [0, 10, 70, 150, 250] {
            let career = life.careers.get_mut(&1).unwrap();
            career.experience = xp;
            let view = life.village_view(AIM.feet, 0, &life.resident_views());
            assert!(view.valid());
            if let Some(row) = view.farmers.first() {
                assert!(row.valid(&life.resident_views()));
                let choices = row.choices(job);
                assert_eq!(choices & prior.unwrap_or(0), prior.unwrap_or(0));
                prior = Some(choices);
            }
            assert_eq!(workshop(&w, [1, 116, 0]), Some(job));
            for (market, top, currency) in [
                (&mut old, post, GOLD),
                (&mut world, Block::from_launch_id(top).unwrap(), EMERALD),
            ] {
                market.set(1, 115, 0, Block::from_launch_id(base).unwrap());
                market.set(1, 116, 0, top);
                assert_eq!(workshop(market, [1, 116, 0]), Some(job));
                let mut c = Career {
                    site: Some([1, 116, 0]),
                    experience: xp,
                    ..Default::default()
                };
                c.update_market(market, job);
                if currency == EMERALD && matches!(job, Cleric | Leatherworker) {
                    // A brewing stand or cauldron is already a dedicated post.
                    // An existing customer must still get the basic exchange.
                    assert!(c.market_stock(1, job).is_some());
                    c.produce = None;
                    c.traded = true;
                    c.update_market(market, job);
                }
                assert!(c.market_stock(1, job).is_none());
                let deal = seller.villager().unwrap().profession.offer().unwrap();
                let coins = stack(currency, price);
                assert_eq!(
                    deal.exchange(payment, currency == EMERALD),
                    Some((payment, Stack::one(currency)))
                );
                assert_eq!(
                    deal.exchange(coins, currency == EMERALD),
                    Some((coins, goods))
                );
            }
        }
        assert!(prior.is_some(), "{job:?}");
    }
}

#[test]
fn career_draws_never_replace_an_earlier_sale_or_hide_a_tenth_one() {
    let mut spells = std::collections::BTreeSet::new();
    for (job, counts, rows) in [
        (Armorer, [2, 4, 6, 8, 10], 18),
        (Toolsmith, [2, 4, 6, 8, 9], 16),
        (Fletcher, [2, 4, 6, 8, 10], 12),
        (Cleric, [2, 4, 6, 8, 10], 11),
        (Mason, [2, 4, 6, 8, 10], 16),
        (Shepherd, [2, 4, 6, 8, 9], 16),
        (Cartographer, [2, 3, 4, 8, 10], 10),
        (Leatherworker, [2, 4, 6, 8, 10], 12),
        (Librarian, [2, 4, 6, 8, 10], 15),
        (Weaponsmith, [2, 4, 5, 7, 8], 9),
    ] {
        let look = Outfit {
            profession: job,
            ..FARMER
        };
        let mut seen = 0;
        for id in 1..=512 {
            let mut sales = Vec::new();
            let mut previous = 0;
            for (level, target) in counts.into_iter().enumerate() {
                let board = MarketStock {
                    id,
                    level: level as u8 + 1,
                    sold_out: 0,
                    expanded_draw: false,
                    prices: None,
                };
                let choices = board.choices(job);
                assert_eq!(choices.count_ones(), target);
                assert_eq!(choices & previous, previous);
                previous = choices;
                seen |= choices;
                let mut slot = 0;
                let offers = listings::offers(look, id, 0, choices, board.expanded_draw);
                assert_eq!(offers.clone().count(), target as usize);
                for (i, listing) in offers {
                    let sale = listing.cost.id == EMERALD;
                    let (actual, q) = board
                        .quote(look, if sale { slot } else { 0 }, Some(listing.cost))
                        .unwrap();
                    assert_eq!((actual, q), (i, listing));
                    assert!(q.cost.valid() && q.goods.valid());
                    if sale {
                        if slot < sales.len() {
                            assert_eq!(sales[slot], q);
                        } else {
                            sales.push(q);
                        }
                        slot += 1;
                    }
                    if q.goods.id == 403 {
                        assert_eq!(q.ingredient, Some(Stack::one(340)));
                        let marks = q.goods.spells();
                        assert_eq!(marks.names().count(), 1);
                        let spell = [FROST_WALKER, LURE, LUCK_OF_THE_SEA]
                            .into_iter()
                            .find(|&s| marks.level(s) > 0)
                            .unwrap();
                        let rank = marks.level(spell);
                        spells.insert((spell, rank));
                        let multiplier = if spell == FROST_WALKER { 2 } else { 1 };
                        assert!(
                            ((2 + 3 * rank) * multiplier..=(6 + 13 * rank) * multiplier)
                                .contains(&q.cost.count)
                        );
                        assert_eq!(q.cost.count % multiplier, 0);
                    }
                }
            }
        }
        assert_eq!(seen, (1 << rows) - 1);
    }
    assert_eq!(spells.len(), 8);
}

#[test]
fn each_dedicated_offer_spends_only_its_own_stock_across_a_restart() {
    // Each row is the unlock threshold, payment and count, goods and count,
    // stock and the villager's XP. Enchanted gear adds the roll to the price.
    for (job, post, offers) in [
        (
            Cleric,
            Block::BrewingStand,
            &[
                (0, 367, 32, 388, 1, 16, 2u8),
                (0, 388, 1, 331, 2, 12, 1),
                (10, 266, 3, 388, 1, 12, 10),
                (10, 388, 1, 775, 1, 12, 5),
                (70, 586, 2, 388, 1, 12, 20),
                (70, 388, 4, 89, 1, 12, 10),
                (150, 589, 4, 388, 1, 12, 30),
                (150, 374, 9, 388, 1, 12, 30),
                (150, 388, 5, 368, 1, 12, 15),
                (250, 372, 22, 388, 1, 12, 30),
                (250, 388, 3, 841, 1, 12, 30),
            ][..],
        ),
        (
            Toolsmith,
            Block::SmithingTable,
            &[
                (0, 263, 15, 388, 1, 16, 2),
                (0, 388, 1, 275, 1, 12, 1),
                (0, 388, 1, 273, 1, 12, 1),
                (0, 388, 1, 274, 1, 12, 1),
                (0, 388, 1, 291, 1, 12, 1),
                (10, 265, 4, 388, 1, 12, 10),
                (10, 388, 36, 4288, 1, 12, 5),
                (70, 318, 30, 388, 1, 12, 20),
                (70, 388, 1, 258, 1, 3, 10),
                (70, 388, 2, 256, 1, 3, 10),
                (70, 388, 3, 257, 1, 3, 10),
                (70, 388, 4, 293, 1, 3, 10),
                (150, 388, 12, 279, 1, 3, 15),
                (150, 388, 5, 277, 1, 3, 15),
                (150, 264, 1, 388, 1, 12, 30),
                (250, 388, 13, 278, 1, 3, 30),
            ][..],
        ),
        (
            Armorer,
            Block::BlastFurnaceEast,
            &[
                (0, 263, 15, 388, 1, 16, 2),
                (0, 388, 7, 308, 1, 12, 1),
                (0, 388, 4, 309, 1, 12, 1),
                (0, 388, 5, 306, 1, 12, 1),
                (0, 388, 9, 307, 1, 12, 1),
                (10, 265, 4, 388, 1, 12, 10),
                (10, 388, 36, 4288, 1, 12, 5),
                (10, 388, 1, 305, 1, 12, 5),
                (10, 388, 3, 304, 1, 12, 5),
                (70, 327, 1, 388, 1, 12, 20),
                (70, 264, 1, 388, 1, 12, 20),
                (70, 388, 1, 302, 1, 12, 10),
                (70, 388, 4, 303, 1, 12, 10),
                (70, 388, 5, 700, 1, 12, 10),
                (150, 388, 14, 312, 1, 3, 15),
                (150, 388, 8, 313, 1, 3, 15),
                (250, 388, 8, 310, 1, 3, 30),
                (250, 388, 16, 311, 1, 3, 30),
            ][..],
        ),
        (
            Fletcher,
            Block::FletchingTable,
            &[
                (0, 280, 32, 388, 1, 16, 2),
                (0, 388, 1, 262, 16, 12, 1),
                (0, 388, 1, 318, 10, 12, 1),
                (10, 318, 26, 388, 1, 12, 10),
                (10, 388, 2, 261, 1, 12, 5),
                (70, 287, 14, 388, 1, 16, 20),
                (70, 388, 3, 532, 1, 12, 10),
                (150, 288, 24, 388, 1, 16, 30),
                (150, 388, 2, 261, 1, 3, 15),
                (250, 642, 8, 388, 1, 12, 30),
                (250, 388, 3, 532, 1, 3, 15),
                (250, 388, 2, 581, 5, 12, 30),
            ][..],
        ),
        (
            Weaponsmith,
            Block::Grindstone,
            &[
                (0, 263, 15, 388, 1, 16, 2u8),
                (0, 388, 3, 258, 1, 12, 1),
                (0, 388, 2, 267, 1, 3, 1),
                (10, 265, 4, 388, 1, 12, 10),
                (10, 388, 36, 4288, 1, 12, 5),
                (70, 318, 24, 388, 1, 12, 20),
                (150, 388, 12, 279, 1, 3, 15),
                (150, 264, 1, 388, 1, 12, 30),
                (250, 388, 8, 276, 1, 3, 30),
            ][..],
        ),
        (
            Librarian,
            Block::ReadingLectern,
            &[
                (0, 339, 24, 388, 1, 16, 2),
                (0, 388, 0, 403, 1, 12, 1),
                (0, 388, 9, 47, 1, 12, 1),
                (10, 340, 4, 388, 1, 12, 10),
                (10, 388, 0, 403, 1, 12, 5),
                (10, 388, 1, 4174, 1, 12, 5),
                (70, 601, 5, 388, 1, 12, 20),
                (70, 388, 0, 403, 1, 12, 10),
                (70, 388, 1, 20, 4, 12, 10),
                (150, 386, 1, 388, 1, 12, 30),
                (150, 388, 0, 403, 1, 12, 15),
                (150, 388, 5, 347, 1, 12, 15),
                (150, 388, 4, 345, 1, 12, 15),
                (250, 388, 3, 4205, 1, 12, 30),
                (250, 388, 3, 4215, 1, 12, 30),
            ][..],
        ),
    ] {
        let look = Outfit {
            profession: job,
            ..FARMER
        };
        for (index, &(start, pay, price, item, count, limit, xp)) in offers.iter().enumerate() {
            let (id, slot) = (1..=128)
                .find_map(|id| {
                    let board = MarketStock {
                        id,
                        level: 5,
                        sold_out: 0,
                        expanded_draw: false,
                        prices: None,
                    };
                    (0..9)
                        .find(|&s| {
                            board
                                .quote(look, s, Some(Stack::one(pay)))
                                .is_some_and(|(i, _)| i == index)
                        })
                        .map(|s| (id, s))
                })
                .unwrap();
            let (mut w, mut life) = food_stall(id, start, post, job);
            let q = quote(&life, slot, Some(Stack::one(pay)));
            assert_eq!(
                (q.cost.id, q.goods.id, q.goods.count, q.stock),
                (pay, item, count, limit)
            );
            if limit == 3 && item != 293 {
                assert!((price + 5..=price + 19).contains(&q.cost.count));
                assert_ne!(q.goods.spells().0, 0);
            } else if item != 403 {
                assert_eq!(q.cost.count, price);
            }
            match item {
                293 => assert_eq!(q.goods.spells().0, 0),
                318 => assert_eq!(q.ingredient, Some(stack(13, 10))),
                775 => assert_eq!(q.goods.meta, 0),
                532 => assert_eq!(q.goods.loaded_arrow(), None),
                581 => assert_eq!(q.ingredient, Some(stack(262, 5))),
                _ => (),
            }
            let mut a = Explorer::default();
            a.pack.items.belt.fill(Some(stack(4, 64)));
            a.pack.items.bag.fill(Some(stack(4, 64)));
            for n in 1..=limit {
                // Independent first-time customers share the same base price and stock.
                a.owner = u64::from(n);
                a.pack.items.bag[0] = q.ingredient;
                assert_eq!(
                    trade(&mut w, &mut life, &mut a, slot, q.cost),
                    Some(q.goods)
                );
                assert!(a.pack.items.bag[0].is_none());
                let c = &life.careers[&id];
                assert_eq!(
                    c.experience,
                    start.saturating_add(xp.saturating_mul(n)).min(250)
                );
                if n == limit - 1 {
                    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                }
            }
            let sold = quote(&life, slot, Some(q.cost));
            assert_eq!(
                sold,
                MarketOffer {
                    sold_out: true,
                    ..q
                }
            );
            a.pack.items.bag[0] = q.ingredient;
            assert_eq!(trade(&mut w, &mut life, &mut a, slot, q.cost), Some(q.cost));
            assert_eq!(a.pack.items.bag[0], q.ingredient);
            let shelf = life.careers[&id].market_stock(id, job).unwrap();
            let bit = if job == Armorer {
                (0..index)
                    .filter(|&i| shelf.choices(job) & (1 << i) != 0)
                    .count()
            } else {
                index
            };
            assert_eq!(shelf.sold_out, 1 << bit);
        }
    }
}

#[test]
fn previous_customers_keep_their_basic_offers_and_last_shared_order() {
    for (post, job, payment, goods) in [
        (Block::Lectern, Librarian, stack(388, 9), Stack::one(47)),
        (
            Block::CartographyTable,
            Cartographer,
            stack(388, 7),
            Stack::one(345),
        ),
        (
            Block::StonecutterWest,
            Mason,
            Stack::one(388),
            stack(336, 10),
        ),
        (Block::LoomEast, Shepherd, stack(388, 2), Stack::one(359)),
        (
            Block::Cauldron,
            Leatherworker,
            stack(388, 3),
            Stack::one(300),
        ),
        (
            Block::SmithingTable,
            Toolsmith,
            Stack::one(388),
            Stack::one(274),
        ),
        (
            Block::BlastFurnaceEast,
            Armorer,
            stack(388, 5),
            Stack::one(306),
        ),
        (
            Block::FletchingTable,
            Fletcher,
            Stack::one(388),
            stack(262, 16),
        ),
        (Block::BrewingStand, Cleric, Stack::one(388), stack(331, 2)),
        (
            Block::Grindstone,
            Weaponsmith,
            stack(388, 3),
            Stack::one(258),
        ),
    ] {
        let (mut w, mut life) = food_stall(1, 150, post, job);
        let mut old = serde_json::to_value(&life.careers[&1]).unwrap();
        old.as_object_mut().unwrap().remove("produce");
        old["traded"] = true.into();
        old["used"] = 11.into();
        let c = life.careers.get_mut(&1).unwrap();
        *c = serde_json::from_value(old.clone()).unwrap();
        c.update_market(&w, job);
        assert_eq!(serde_json::to_value(&*c).unwrap(), old);
        let mut buyer = Explorer::default();
        assert_eq!(
            trade(&mut w, &mut life, &mut buyer, 0, payment),
            Some(goods)
        );
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        let other = job.offer().unwrap().buys;
        assert_eq!(trade(&mut w, &mut life, &mut buyer, 1, other), Some(other));
        assert!(life.entities[0].sold_out());
        assert!(
            life.village_view(AIM.feet, 0, &life.resident_views())
                .farmers
                .is_empty()
        );

        // The old untagged array still selects a farmer.
        old["produce"] = vec![0; 14].into();
        let c: Career = serde_json::from_value(old.clone()).unwrap();
        assert!(c.market_stock(1, Profession::Farmer).is_some());
        assert!(c.market_stock(1, job).is_none());
        for invalid in [
            serde_json::json!([17, 12]),
            serde_json::json!([16, 13]),
            serde_json::json!({"armorer":vec![4;18]}),
            serde_json::json!({"cartographer":vec![13;6]}),
            serde_json::json!({"mason":vec![13;16]}),
            serde_json::json!({"shepherd":vec![13;16]}),
            serde_json::json!({"leatherworker":vec![13;12]}),
            serde_json::json!({"toolsmith":vec![4;16]}),
            serde_json::json!({"cleric":vec![16;10]}),
            serde_json::json!({"fletcher":vec![4;12]}),
            serde_json::json!({"librarian":vec![0;14]}),
            serde_json::json!({"librarian":vec![13;15]}),
            serde_json::json!({"weaponsmith":vec![4;9]}),
            serde_json::json!({"weaponsmith":vec![0;9],"librarian":vec![0;15]}),
        ] {
            old["produce"] = invalid;
            assert!(serde_json::from_value::<Career>(old.clone()).is_err());
        }
    }
}

#[test]
fn discounts_leave_the_plain_book_intact_and_the_purchase_needs_space() {
    let (_, life) = food_stall(1, 10, Block::Lectern, Librarian);
    let mut view = life.village_view(AIM.feet, 0, &life.resident_views());
    let quote = |v: &recovery::VillageView, slot| {
        v.market_offer(&life.entities[0], slot, Some(Stack::one(388)))
            .unwrap()
    };
    let base = quote(&view, 0);
    view.hero_level = 1;
    view.farmers[0] = life.careers[&1]
        .buyer_stock(1, life.entities[0].villager().unwrap(), 5)
        .unwrap();
    let book = quote(&view, 0);
    assert_eq!(
        book.cost.count,
        base.cost.count - 1 - (base.cost.count * 3 / 10).max(1)
    );
    assert_eq!(book.ingredient, Some(Stack::one(340)));
    assert_eq!(quote(&view, 1).cost, Stack::one(388));
    let mut items = Inventory::default();
    items.belt.fill(Some(stack(4, 64)));
    items.belt[0] = Some(stack(388, book.cost.count + 1));
    items.bag.fill(Some(stack(340, 2)));
    assert!(book.exchange(&items, 0).is_none());
    items.bag[8] = book.ingredient;
    let paid = book.exchange(&items, 0).unwrap();
    assert_eq!(paid.belt[0], Some(Stack::one(388)));
    assert_eq!(paid.bag[0], Some(stack(340, 2)));
    assert_eq!(paid.bag[8], Some(book.goods));
}

#[test]
fn fletcher_coatings_exclude_luck_and_discounts_use_the_first_input() {
    let look = Outfit {
        profession: Fletcher,
        ..FARMER
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut gravel = false;
    for id in 1..=512 {
        let board = MarketStock {
            id,
            level: 5,
            sold_out: 0,
            expanded_draw: false,
            prices: None,
        };
        for slot in 0..9 {
            let Some((_, quote)) =
                board.quote_with_hero(look, slot, Some(Stack::one(388)), 1, false)
            else {
                break;
            };
            match quote.goods.id {
                318 => {
                    assert_eq!(quote.ingredient, Some(stack(13, 7)));
                    assert_eq!(quote.cost, Stack::one(388));
                    gravel = true;
                }
                581 => {
                    assert_eq!(quote.ingredient, Some(stack(262, 5)));
                    assert_eq!(quote.cost, Stack::one(388));
                    seen.insert(quote.goods.meta);
                }
                _ => (),
            }
        }
    }
    assert!(gravel);
    assert_eq!(seen, (5..=48).filter(|&i| i != 37).collect());
}

#[test]
fn old_cleric_stock_adds_a_fresh_bottle_row_without_refilling_other_rows() {
    for old in [
        serde_json::json!([16, 12]),
        serde_json::json!({"cleric":[16,12,1,2,3,4,5,6,7,12]}),
    ] {
        let stock: Supply = serde_json::from_value(old.clone()).unwrap();
        let count = if old.is_array() { 2 } else { 10 };
        assert_eq!(stock.job(), Cleric);
        assert_eq!(stock.used().len(), 11);
        assert_eq!(
            serde_json::json!(&stock.used()[..count]),
            if count == 2 {
                old
            } else {
                old["cleric"].clone()
            }
        );
        assert_eq!(&stock.used()[count..], vec![0; 11 - count]);
        let saved = serde_json::to_vec(&stock).unwrap();
        assert_eq!(
            serde_json::from_slice::<Supply>(&saved).unwrap().used(),
            stock.used()
        );
    }
    for n in [0, 1, 2, 9, 12] {
        assert!(serde_json::from_value::<Supply>(serde_json::json!({"cleric":vec![0;n]})).is_err());
    }
    let bad = serde_json::json!({"cleric":[0,0,0,0,0,0,0,0,0,0,13]});
    assert!(serde_json::from_value::<Supply>(bad).is_err());
}

#[test]
fn existing_lecterns_keep_their_old_book_cost_and_exhaustion_after_reload() {
    let (w, life) = food_stall(1, 0, Block::Lectern, Librarian);
    let look = life.entities[0].villager().unwrap();
    let mut resident = life.careers[&1].clone();
    let stock = resident.market_stock(1, Librarian).unwrap();
    assert!(stock.expanded_draw);
    let (index, quote) = stock.quote(look, 0, Some(Stack::one(EMERALD))).unwrap();
    assert_eq!(index, 1);
    assert_eq!(quote.goods.spells().level(34), 1);
    assert_eq!(quote.cost, stack(EMERALD, 12));
    resident.traded = true;
    let mut old = serde_json::to_value(&resident).unwrap();
    old["produce"] = serde_json::json!({"librarian":vec![0;15]});
    old["produce"]["librarian"][1] = 12.into();
    let mut established: Career = serde_json::from_value(old.clone()).unwrap();
    established.update_market(&w, Librarian);
    assert_eq!(serde_json::to_value(&established).unwrap(), old);
    let before = established.market_stock(1, Librarian).unwrap();
    assert!(!before.expanded_draw);
    let (_, quote) = before.quote(look, 0, Some(Stack::one(EMERALD))).unwrap();
    assert!(quote.sold_out);
    assert_eq!(quote.goods, Stack::one(403));
    assert_eq!(quote.cost, stack(EMERALD, 24));
    established.produce.as_mut().unwrap().restock();
    let (_, ready) = established
        .market_stock(1, Librarian)
        .unwrap()
        .quote(look, 0, Some(Stack::one(EMERALD)))
        .unwrap();
    assert_eq!(
        ready,
        MarketOffer {
            sold_out: false,
            ..quote
        }
    );
}

#[test]
fn new_lecterns_offer_every_tradeable_rank_with_the_quoted_book_price() {
    let outfit = Outfit {
        profession: Librarian,
        ..FARMER
    };
    let mut seen = std::collections::BTreeSet::new();
    for id in 1..=2048 {
        let mut board = MarketStock {
            id,
            level: 5,
            sold_out: 0,
            expanded_draw: false,
            prices: None,
        };
        board.expanded_draw = board.alternative(Librarian);
        assert!(board.fits(Librarian));
        let rows = listings::offers(outfit, id, 0, board.choices(Librarian), board.expanded_draw);
        for (i, q) in rows.filter(|(_, quote)| quote.goods.id == 403) {
            let marks = q.goods.spells();
            assert_eq!(marks.names().count(), 1);
            let grade = crate::enchant::ranks()
                .find(|&(id, rank)| marks.level(id) == rank)
                .unwrap();
            assert_ne!(grade.0, crate::enchant::SOUL_SPEED);
            let multiplier = if grade.0 == FROST_WALKER { 2 } else { 1 };
            let low = (2 + 3 * grade.1) * multiplier;
            let high = ((6 + 13 * grade.1) * multiplier).min(64);
            assert!((low..=high).contains(&q.cost.count));
            assert_eq!(q.ingredient, Some(Stack::one(340)));
            assert!(q.goods.valid_for_transfer());
            assert_eq!(
                listings(Librarian)[i].first_count(id, i, true),
                q.cost.count
            );
            seen.insert(grade);
        }
    }
    let expected: std::collections::BTreeSet<_> = crate::enchant::ranks()
        .filter(|&(id, _)| id != crate::enchant::SOUL_SPEED)
        .collect();
    assert_eq!(seen, expected);
}
