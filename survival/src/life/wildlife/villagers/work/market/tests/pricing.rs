use super::*;

#[test]
fn old_counter_has_no_markup_until_a_restock_and_unopened_rows_have_no_history() {
    let (_, life) = food_stall(7, 0, Block::BrewingStand, Profession::Cleric);
    let look = life.entities[0].villager().unwrap();
    let mut c = life.careers[&7].clone();
    c.traded = true;
    c.produce.as_mut().unwrap().used_mut()[0] = 16;
    let old = serde_json::to_value(&c).unwrap();
    assert!(old.get("demand").is_none());
    let mut c: Career = serde_json::from_value(old).unwrap();
    let board = c.buyer_stock(7, look, 0).unwrap();
    assert!(board.prices.is_none());
    let first = board.quote(look, 0, Some(Stack::one(367))).unwrap().1;
    assert!(first.sold_out);
    assert_eq!(first.cost, stack(367, 32));

    // A glut can offset an entire subsequent busy shift.
    for (used, demand, price) in [
        (16, 16, 57),
        (8, 16, 57),
        (4, 8, 44),
        (4, 0, 32),
        (0, -16, 32),
        (16, 0, 32),
    ] {
        c.produce.as_mut().unwrap().used_mut()[0] = used;
        c.refill(7, look.profession);
        assert_eq!(c.demand.as_ref().unwrap()[0], demand);
        assert!(c.demand.as_ref().unwrap()[2..].iter().all(|&n| n == 0));
        let board = c.buyer_stock(7, look, 0).unwrap();
        let q = board.quote(look, 0, Some(Stack::one(367))).unwrap().1;
        assert_eq!(q.cost, stack(367, price));
        assert!(!q.sold_out);
        c = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    }
    assert_eq!(c.demand.unwrap()[1], -72);
}

#[test]
fn hero_gratitude_and_reputation_adjust_the_original_lot_before_clamping() {
    let (_, life) = food_stall(7, 0, Block::BrewingStand, Profession::Cleric);
    let look = life.entities[0].villager().unwrap();
    let mut c = life.careers[&7].clone();
    let mut price = |demand, rep, thanks, hero| {
        c.demand.get_or_insert_with(Default::default)[0] = demand;
        c.buyer_stock(7, look, rep + if thanks { 100 } else { 0 })
            .unwrap()
            .quote_with_hero(look, 0, Some(Stack::one(367)), hero, false)
            .unwrap()
            .1
            .cost
            .count
    };
    assert_eq!(price(16, 25, false, 0), 56);
    assert_eq!(price(16, 25, true, 1), 42);
    assert_eq!(price(21, 25, true, 1), 50);
    assert_eq!(price(0, -25, false, 0), 34);
    assert_eq!(price(i32::MAX, 25, true, 5), 64);
    assert_eq!(price(i32::MIN, 0, false, 0), 32);
}

#[test]
fn tenth_price_tracks_its_own_listing_during_cursor_changes() {
    let (_, life) = food_stall(19, 250, Block::BlastFurnaceEast, Profession::Armorer);
    let look = life.entities[0].villager().unwrap();
    let mut c = life.careers[&19].clone();
    c.demand.get_or_insert_with(Default::default)[16..].copy_from_slice(&[1, 2]);
    let board = c.buyer_stock(19, look, 0).unwrap();
    for (sneak, goods, price) in [(false, 310, 15), (true, 311, 42), (false, 310, 15)] {
        let q = board
            .quote_with_hero(look, 8, Some(Stack::one(EMERALD)), 0, sneak)
            .unwrap()
            .1;
        assert_eq!((q.goods.id, q.cost), (goods, stack(EMERALD, price)));
    }
}

#[test]
fn variable_listings_price_only_the_first_item_and_leave_the_other_exact() {
    use Profession::{Armorer, Fisherman, Fletcher, Librarian};
    for profession in [Armorer, Fletcher, Librarian, Fisherman] {
        let look = Outfit {
            profession,
            ..FARMER
        };
        for id in 1..=32 {
            let board = MarketStock {
                id,
                level: 5,
                expanded_draw: false,
                sold_out: 0,
                prices: None,
            };
            for (i, q) in
                listings::offers(look, id, 0, board.choices(profession), board.expanded_draw)
            {
                let adjusted = q.priced(3, 0);
                let base = listings(profession)[i].first_count(id, i, board.expanded_draw);
                if matches!(q.goods.id, 350 | 517 | 318)
                    && let Some(raw) = q.ingredient
                {
                    assert_eq!(raw.count, base);
                    assert_eq!(adjusted.ingredient.unwrap().count, base + 3);
                    assert_eq!(q.cost, adjusted.cost);
                } else {
                    assert_eq!(q.cost.count, base);
                    let cap = crate::item(q.cost.id).unwrap().limit;
                    assert_eq!(adjusted.cost.count, (base + 3).min(cap));
                    assert_eq!(q.ingredient, adjusted.ingredient);
                }
                assert_eq!(q.goods, adjusted.goods);
            }
        }
    }
}
