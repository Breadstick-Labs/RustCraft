use super::*;
use Profession::{Butcher, Fisherman};

const MEAT: [(u16, u8, u16, u8, u8, u8); 11] = [
    (365, 14, 388, 1, 16, 2),
    (319, 7, 388, 1, 16, 2),
    (411, 4, 388, 1, 16, 2),
    (388, 1, 413, 1, 12, 1),
    (263, 15, 388, 1, 16, 2),
    (388, 1, 320, 5, 16, 5),
    (388, 1, 366, 8, 16, 5),
    (423, 7, 388, 1, 16, 20),
    (363, 10, 388, 1, 16, 20),
    (4098, 10, 388, 1, 12, 30),
    (657, 10, 388, 1, 12, 30),
];
const CATCH: [(u16, u8, u16, u8, u8, u8); 12] = [
    (287, 20, 388, 1, 16, 2),
    (263, 10, 388, 1, 16, 2),
    (349, 6, 350, 6, 16, 1),
    (388, 3, 520, 1, 16, 1),
    (349, 15, 388, 1, 16, 10),
    (516, 6, 517, 6, 16, 5),
    (388, 2, 4246, 1, 12, 5),
    (516, 13, 388, 1, 16, 20),
    (388, 3, 346, 1, 3, 10),
    (515, 6, 388, 1, 12, 30),
    (518, 4, 388, 1, 12, 30),
    (333, 1, 388, 1, 12, 30),
];

fn merchant(job: Profession, index: usize) -> u64 {
    (1..1000)
        .find(|&id| {
            MarketStock {
                id,
                level: 5,
                sold_out: 0,
                expanded_draw: false,
                prices: None,
            }
            .choices(job)
                & (1 << index)
                != 0
        })
        .unwrap()
}

fn offer_slot(life: &Life, hand: Stack, goods: u16) -> usize {
    (0..9)
        .find(|&s| {
            let q = quote(life, s, Some(hand));
            q.cost.id == hand.id && q.goods.id == goods
        })
        .unwrap()
}

#[test]
fn all_smoker_and_barrel_orders_charge_the_quoted_cost_and_advance_the_right_stock() {
    for (job, post, rows) in [
        (Butcher, Block::SmokerWest, &MEAT[..]),
        (Fisherman, Block::BarrelDown, &CATCH[..]),
    ] {
        for (i, &(item, count, goods, quantity, stock, xp)) in rows.iter().enumerate() {
            let start: u8 = match i {
                0..=3 => 0,
                4..=6 => 10,
                7..=8 => 70,
                9 => 150,
                _ => 250,
            };
            let id = merchant(job, i);
            let (mut world, mut life) = food_stall(id, start, post, job);
            life.entities[0].form = Form::Villager {
                outfit: Outfit {
                    profession: job,
                    origin: Origin::Plains,
                },
                exhausted: false,
            };
            let fish = matches!(goods, 350 | 517).then_some(stack(item, count));
            let held = if fish.is_some() {
                Stack::one(EMERALD)
            } else {
                stack(item, count)
            };
            let slot = offer_slot(&life, held, goods);
            let q = quote(&life, slot, Some(held));
            assert_eq!(q.ingredient, fish);
            if goods == 346 {
                assert!((8..=22).contains(&q.cost.count));
                assert!(q.goods.spells().names().next().is_some());
                assert_eq!(q.goods.damage(), 0);
            } else {
                assert_eq!(held, q.cost);
            }
            assert!(q.cost.valid() && q.goods.valid() && !q.sold_out);
            assert_eq!(
                (q.goods.id, q.goods.count, q.stock),
                (goods, quantity, stock)
            );
            let mut actor = Explorer::default();
            actor.pack.items.belt.fill(Some(stack(4, 64)));
            actor.pack.items.bag.fill(Some(stack(4, 64)));
            if let Some(raw) = fish {
                actor.pack.items.bag[1] = Some(raw);
            }
            actor.pack.items.belt[slot] = Some(q.cost);
            life.act(
                &mut world,
                &mut actor,
                Aim { slot, ..AIM },
                false,
                Some(crate::life::Command::Use),
            );
            assert_eq!(actor.pack.items.belt[slot], Some(q.goods), "{job:?} {i}");
            assert!(actor.journal.has(crate::progress::Goal::Trade));
            assert!(!actor.journal.has(crate::progress::Goal::HighTrade));
            if fish.is_some() {
                assert_eq!(actor.pack.items.bag[1], None);
            }
            let career = &life.careers[&id];
            assert_eq!(career.experience, start.saturating_add(xp).min(250));
            let used = career.produce.as_ref().unwrap().used();
            assert_eq!(used[i], 1);
            assert_eq!(used.iter().sum::<u8>(), 1);
            let saved: Career =
                serde_json::from_slice(&serde_json::to_vec(career).unwrap()).unwrap();
            assert_eq!(saved.produce.unwrap().used(), used);
            let mut invalid = serde_json::to_value(career).unwrap();
            invalid["produce"][i] = (stock + 1).into();
            assert!(serde_json::from_value::<Career>(invalid).is_err());
        }
    }
}

#[test]
fn both_cooking_orders_require_the_customers_fish_and_room_for_the_entire_result() {
    for (index, raw, cooked) in [(2, 349, 350), (5, 516, 517)] {
        let id = merchant(Fisherman, index);
        let (mut w, mut life) = food_stall(id, 250, Block::BarrelDown, Fisherman);
        let payment = stack(EMERALD, 2);
        let slot = offer_slot(&life, payment, cooked);
        let other = (slot + 1) % 9;
        let q = quote(&life, slot, Some(payment));
        let mut a = Explorer {
            owner: 51,
            ..Default::default()
        };
        a.pack.items.belt.fill(Some(stack(4, 64)));
        a.pack.items.bag.fill(Some(stack(4, 64)));
        a.pack.items.belt[slot] = Some(payment);
        let mut b = Explorer {
            owner: 52,
            ..Default::default()
        };
        b.pack.items.belt[0] = Some(stack(raw, 6));
        let initial = b.pack.items.clone();
        trade(&mut w, &mut life, &mut b, 0, stack(raw, 6));
        for held in [
            stack(raw, 5),
            stack(raw, 7),
            stack(cooked, 6),
            Stack {
                meta: 1,
                ..stack(raw, 6)
            },
            stack(raw, 65),
        ] {
            a.pack.items.bag[1] = Some(held);
            let before = a.pack.items.clone();
            assert_eq!(q.exchange(&before, slot), None);
            trade(&mut w, &mut life, &mut a, slot, payment);
            assert_eq!(a.pack.items, before);
            assert_eq!(b.pack.items, initial);
            assert!(!life.careers[&id].traded);
        }
        // Emptying a later stack can make room even with a full pack.
        a.pack.items.belt[other] = Some(stack(raw, 7));
        a.pack.items.bag[1] = Some(stack(raw, 6));
        let filled = q.exchange(&a.pack.items, slot).unwrap();
        assert_eq!(filled.belt[other], Some(stack(raw, 7)));
        assert_eq!(filled.bag[1], Some(stack(cooked, 6)));
        assert_eq!(filled.belt[slot], Some(Stack::one(EMERALD)));

        a.pack.items.belt[other] = Some(stack(raw, 2));
        a.pack.items.bag[1] = Some(stack(raw, 7));
        a.mode = Mode::Creative;
        let before = a.pack.items.clone();
        trade(&mut w, &mut life, &mut a, slot, payment);
        assert_eq!(a.pack.items, before);
        a.mode = Mode::Survival;
        trade(&mut w, &mut life, &mut a, slot, payment);
        assert_eq!(a.pack.items.belt[slot], Some(Stack::one(EMERALD)));
        assert_eq!(a.pack.items.belt[other], Some(stack(cooked, 6)));
        assert_eq!(a.pack.items.bag[1], Some(stack(raw, 3)));
        assert_eq!(life.careers[&id].produce.as_ref().unwrap().used()[index], 1);
        assert_eq!(b.pack.items, initial);
    }
}

#[test]
fn customers_share_cooking_stock_across_save_and_need_a_working_barrel_to_resupply() {
    let id = merchant(Fisherman, 2);
    let (mut w, mut life) = food_stall(id, 250, Block::BarrelDown, Fisherman);
    let pay = Stack::one(EMERALD);
    let slot = offer_slot(&life, pay, 350);
    for n in 0..=16 {
        let mut actor = Explorer {
            owner: 1 + n % 2,
            ..Default::default()
        };
        actor.pack.items.belt.fill(Some(Stack::one(1)));
        actor.pack.items.bag[0] = Some(stack(349, 6));
        assert_eq!(quote(&life, slot, Some(pay)).sold_out, n == 16);
        let result = trade(&mut w, &mut life, &mut actor, slot, pay);
        assert_eq!(result, Some(if n == 16 { pay } else { stack(350, 6) }));
        assert_eq!(actor.pack.items.bag[0].is_some(), n == 16);
        if n == 8 || n == 15 {
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        }
    }
    for (time, post, closed) in [
        (3300, Block::BarrelDown, true),
        (5600, Block::Air, true),
        (5800, Block::BarrelDown, false),
    ] {
        w.set(1, 116, 0, post);
        life.set_world_time(time);
        for _ in 0..21 {
            life.entities[0].at = [0.5, 116., 0.5];
            life.tick(&mut w, &[AIM.feet]);
        }
        let q = quote(&life, slot, Some(pay));
        assert_eq!((q.goods.id, q.sold_out), (350, closed));
    }
}

#[test]
fn legacy_posts_and_traded_basic_careers_keep_the_original_prices() {
    for (job, post, pair) in [
        (Butcher, Block::SmokerWest, Block::Furnace),
        (Fisherman, Block::BarrelDown, Block::Chest),
        (Profession::Cleric, Block::BrewingStand, Block::Air),
    ] {
        let (mut world, mut life) = food_stall(7, 70, post, job);
        let c = life.careers.get_mut(&7).unwrap();
        let basic = job.offer().unwrap();
        for (w, b) in [
            (&mut world, pair),
            (&mut World::with_generator(15, Generator::Launch), post),
        ] {
            w.set(1, 116, 0, b);
            c.update_market(w, job);
            assert!(c.market_stock(7, job).is_none());
        }
        world.set(1, 116, 0, post);
        c.traded = true;
        c.update_market(&world, job);
        let mut actor = Explorer::default();
        assert_eq!(
            trade(&mut world, &mut life, &mut actor, 0, Stack::one(EMERALD)),
            Some(basic.sells)
        );
    }
}

#[test]
fn order_selection_uses_two_random_listings_then_the_correct_late_tiers() {
    for (job, tiers) in [(Butcher, [2, 4, 6, 7, 8]), (Fisherman, [2, 4, 6, 7, 9])] {
        let mut histogram = [0; 7];
        for id in 1..=5000 {
            let mut previous = 0;
            for (i, count) in tiers.iter().enumerate() {
                let stock = MarketStock {
                    id,
                    level: 1 + i as u8,
                    sold_out: 0,
                    expanded_draw: false,
                    prices: None,
                };
                let open = stock.choices(job);
                assert_eq!(open.count_ones(), *count);
                assert_eq!(open & previous, previous);
                previous = open;
            }
            for (i, n) in histogram.iter_mut().enumerate() {
                *n += usize::from(previous & (1 << i) != 0);
            }
        }
        assert!(histogram[..4].iter().all(|n| (2300..2700).contains(n)));
        assert!(histogram[4..].iter().all(|n| (3100..3550).contains(n)));
    }
}

#[test]
fn boat_variants_and_cooking_discounts_keep_their_own_costs() {
    let stock = MarketStock {
        id: merchant(Fisherman, 2),
        level: 5,
        sold_out: 0,
        expanded_draw: false,
        prices: None,
    };
    for (origin, boat) in [
        (Origin::Plains, 333),
        (Origin::Desert, 634),
        (Origin::Jungle, 634),
        (Origin::Snowy, 632),
        (Origin::Taiga, 632),
        (Origin::Swamp, 636),
        (Origin::Savanna, 635),
    ] {
        let look = Outfit {
            origin,
            profession: Fisherman,
        };
        let hand = Stack::one(boat);
        let (i, order) = stock.quote(look, 0, Some(hand)).unwrap();
        assert_eq!((i, order.cost), (11, hand));
        let discounted = (0..9)
            .filter_map(|slot| {
                stock.quote_with_hero(look, slot, Some(Stack::one(EMERALD)), 1, false)
            })
            .find(|(_, q)| q.goods.id == 350)
            .unwrap()
            .1;
        assert_eq!(discounted.cost, Stack::one(EMERALD));
        assert_eq!(discounted.ingredient, Some(stack(349, 5)));
    }
}

#[test]
fn each_unlocked_sale_keeps_its_slot_at_every_level() {
    let hand = Some(Stack::one(EMERALD));
    for profession in [Profession::Farmer, Butcher, Fisherman] {
        let look = Outfit {
            profession,
            ..FARMER
        };
        for id in 1..=128 {
            for level in 1..5 {
                let before = MarketStock {
                    id,
                    level,
                    sold_out: 0,
                    expanded_draw: false,
                    prices: None,
                };
                let after = MarketStock {
                    level: level + 1,
                    ..before
                };
                for slot in 0..9 {
                    if let Some((index, offer)) = before.quote(look, slot, hand)
                        && offer.cost.id == EMERALD
                    {
                        assert_eq!(after.quote(look, slot, hand), Some((index, offer)));
                    }
                }
            }
        }
    }
}

#[test]
fn brewing_stand_quotes_keep_two_shared_limits_across_reload() {
    let (mut w, mut life) = food_stall(7, 0, Block::BrewingStand, Profession::Cleric);
    let pay = Stack::one(EMERALD);
    let meat = stack(367, 32);
    for slot in 0..9 {
        let q = quote(&life, slot, Some(pay));
        assert_eq!((q.cost, q.goods, q.stock), (pay, stack(331, 2), 12));
        let q = quote(&life, slot, Some(meat));
        assert_eq!((q.cost, q.goods, q.stock), (meat, pay, 16));
    }
    for n in 0..=16 {
        let mut a = Explorer {
            owner: n + 1,
            ..Explorer::default()
        };
        assert_eq!(quote(&life, 8, Some(meat)).sold_out, n == 16);
        assert_eq!(
            trade(&mut w, &mut life, &mut a, 0, meat),
            Some(if n < 16 { pay } else { meat })
        );
    }
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert_eq!(life.careers[&7].experience, 32);
    assert!(quote(&life, 0, Some(meat)).sold_out);
    let mut a = Explorer::default();
    a.pack.items.belt.fill(Some(Stack::one(1)));
    assert_eq!(
        trade(&mut w, &mut life, &mut a, 8, pay),
        Some(stack(331, 2))
    );
    life.set_world_time(5600);
    for _ in 0..21 {
        life.entities[0].at = [0.5, 116., 0.5];
        life.tick(&mut w, &[AIM.feet]);
    }
    assert!(!quote(&life, 0, Some(meat)).sold_out);
}
