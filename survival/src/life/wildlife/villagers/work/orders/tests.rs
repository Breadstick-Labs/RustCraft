use super::*;

fn payment(i: usize) -> Stack {
    if i == 3 {
        stack(560, 12)
    } else {
        Stack {
            id: 161,
            meta: i as u64,
            count: 16,
        }
    }
}

fn order_id(i: usize) -> u64 {
    (1..1000).find(|&id| choices(id) & (1 << i) != 0).unwrap()
}

#[test]
fn prices_require_the_right_career_material_and_market() {
    let mason = Profession::Mason;
    for i in 0..4 {
        let id = order_id(i);
        let hand = payment(i);
        let mut c = Career {
            experience: if i == 3 { 149 } else { 69 },
            ..Default::default()
        };
        let quoted = |c: &Career, held: Stack, emeralds: bool| {
            mason.offer_with_orders(Some(held), c.orders(id), emeralds, true)
        };
        assert!(quoted(&c, hand, true).is_none());
        c.experience += 1;
        let offer = quoted(&c, hand, true).unwrap();
        assert_eq!(
            offer.exchange(hand, true),
            Some((hand, Stack::one(EMERALD)))
        );
        let short = Stack {
            count: hand.count - 1,
            ..hand
        };
        assert_eq!(offer.exchange(short, true), None);
        assert_eq!(
            offer.quote(true).exchange(short, true),
            Some((short, Stack::one(EMERALD)))
        );
        assert!(quoted(&c, hand, false).is_none());
        assert!(quoted(&c, Stack { meta: 3, ..hand }, true).is_none());
        assert!(
            Profession::Farmer
                .offer_with_orders(Some(hand), c.orders(id), true, true)
                .is_none()
        );
        assert_eq!(
            mason
                .offer_with_orders(Some(Stack::one(EMERALD)), c.orders(id), true, false)
                .unwrap()
                .exchange(Stack::one(EMERALD), true),
            Some((Stack::one(EMERALD), stack(336, 10)))
        );
        assert_eq!(
            mason
                .offer_with_orders(None, c.orders(id), true, false)
                .unwrap()
                .buys,
            stack(337, 10)
        );
        assert!(
            mason
                .offer()
                .unwrap()
                .exchange(
                    Stack {
                        meta: 1,
                        ..stack(337, 10)
                    },
                    true
                )
                .is_none()
        );
    }
}

#[test]
fn orders_survive_reloads_and_restock_independently_at_the_post() {
    let mut w = World::with_generator(15, Generator::MasonVillages);
    for (i, limit) in SUPPLIES.into_iter().enumerate() {
        let id = order_id(i);
        let hand = payment(i);
        let mut l = Life {
            next_id: id - 1,
            ..Default::default()
        };
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.set_world_time(2500);
        let visitor = [131.5, 72., 90.5];
        l.entity([131.5, 72., 92.5], Body::Creature(Creature::Villager), 20);
        l.tick(&mut w, &[visitor]);
        let c = l.careers.get_mut(&id).unwrap();
        c.experience = if i == 3 { 150 } else { 70 };
        c.used = STOCK;
        c.traded = true;
        l.entities[0].fleece |= EXHAUSTED;
        let aim = Aim {
            feet: visitor,
            direction: [0., 0., 1.],
            hit: None,
            slot: 0,
            can_place: false,
        };
        let mut customer = Explorer::default();
        let before = l.village_view(visitor, 0, &l.entities);
        assert!(before.orders_for(id).unwrap().valid(&l.entities));
        let mut legacy = serde_json::to_value(&before).unwrap();
        assert!(legacy.get("orders").is_none());
        let mut view = before.clone();
        view.orders.clear();
        assert_eq!(legacy.take(), serde_json::to_value(view).unwrap());
        let transact = |l: &mut Life, w: &mut World, a: &mut Explorer| {
            assert!(l.villager_use(w, a, aim, 0, None));
            a.pack.items.belt[0]
        };
        customer.pack.items.belt.fill(Some(stack(4, 64)));
        customer.pack.items.bag.fill(Some(stack(4, 64)));
        let excess = Stack {
            count: hand.count + 1,
            ..hand
        };
        customer.pack.items.belt[0] = Some(excess);
        assert_eq!(transact(&mut l, &mut w, &mut customer), Some(excess));
        customer.pack.items.belt[0] = Some(hand);
        customer.item_set = crate::ItemSet::Walls;
        assert_eq!(transact(&mut l, &mut w, &mut customer), Some(hand));
        customer.item_set = crate::ItemSet::Current;
        assert_eq!(l.careers[&id].filled[i], 0);
        for j in 0..limit {
            customer.pack.items.belt[0] = Some(hand);
            assert_eq!(
                transact(&mut l, &mut w, &mut customer),
                Some(Stack::one(EMERALD))
            );
            if j == 0 {
                assert_eq!(l.careers[&id].experience, if i == 3 { 180 } else { 90 });
            }
            if j == limit / 2 {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                assert_eq!(l.careers[&id].filled[i], j + 1);
            }
        }
        customer.pack.items.belt[0] = Some(hand);
        assert_eq!(transact(&mut l, &mut w, &mut customer), Some(hand));
        assert_eq!(l.careers[&id].used, STOCK);
        let after = l.village_view(visitor, 0, &l.entities);
        assert!(after.orders_for(id).and_then(|o| o.request(hand)).is_none());
        l.set_world_time(5600);
        for _ in 0..21 {
            l.entities[0].at = [131.5, 72., 92.5];
            l.tick(&mut w, &[visitor]);
        }
        assert_eq!(l.careers[&id].filled, [0; 4]);
        assert_eq!(l.careers[&id].used, 0);
        assert_eq!(
            transact(&mut l, &mut w, &mut customer),
            Some(Stack::one(EMERALD))
        );
    }
}

#[test]
fn experienced_residents_keep_distinct_orders_on_old_saves() {
    let old =
        serde_json::json!({"site":null,"traded":true,"last_supply":null,"used":2,"experience":150});
    let c: Career = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(c.filled, [0; 4]);
    assert_eq!(serde_json::to_value(&c).unwrap(), old);
    let mut counts = [0; 4];
    for id in 1..=100_000 {
        let chosen = choices(id);
        assert!((chosen & 7).count_ones() <= 2);
        for (i, count) in counts.iter_mut().enumerate() {
            *count += u32::from(chosen & (1 << i) != 0);
        }
    }
    assert!(
        counts[..3].iter().all(|n| (28000..=29200).contains(n)),
        "{counts:?}"
    );
    assert!((5700..=6400).contains(&counts[3]), "{counts:?}");
}
