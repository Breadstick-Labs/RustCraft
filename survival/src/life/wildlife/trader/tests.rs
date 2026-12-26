use super::*;
use Creature::WanderingTrader;

fn aim(slot: usize) -> Aim {
    Aim {
        feet: [0.5, 181., 0.5],
        direction: [0., 0., -1.],
        slot,
        hit: None,
        can_place: false,
    }
}

fn stall(id: u64) -> Life {
    let mut l = Life::default();
    l.entity([0.5, 181., -1.5], Body::Creature(WanderingTrader), 20);
    l.entities[0].id = id;
    l.next_id = id;
    l
}

fn purchase(l: &mut Life, w: &mut World, a: &mut Explorer, slot: usize) {
    l.act(w, a, aim(slot), false, Some(Command::Use));
}

fn amounts(a: &Explorer, goods: Stack) -> usize {
    let pack = &a.pack.items;
    pack.belt
        .iter()
        .chain(&pack.bag)
        .flatten()
        .filter(|s| s.id == goods.id && s.meta == goods.meta)
        .map(|s| usize::from(s.count))
        .sum()
}

#[test]
fn all_shipments_are_distinct_and_stack_safe() {
    let mut w = World::new(7);
    let mut all = BTreeSet::new();
    let mut prices = BTreeSet::new();
    for id in 1..=1024 {
        let mut choices = BTreeSet::new();
        for slot in 0..9 {
            let o = offer(id, slot, 0).unwrap();
            assert!(o.cost.valid() && o.goods.valid(), "{o:?}");
            let advertised = if slot < 2 { o.cost } else { o.goods };
            let key = (
                slot < 2,
                advertised.id,
                if advertised.id == 257 {
                    0
                } else {
                    advertised.meta
                },
            );
            assert!(choices.insert(key));
            if advertised.id == 257 {
                assert!(advertised.spells().names().next().is_some());
                prices.insert(o.cost.count);
            }
            if !all.insert(key) {
                continue;
            }
            let mut l = stall(id);
            for turn in 0..=o.stock {
                let mut buyer = Explorer {
                    owner: 1 + u64::from(turn % 2),
                    ..Default::default()
                };
                buyer.pack.items.belt[slot] = Some(o.cost);
                let view = l.village_view(aim(slot).feet, buyer.owner, &l.entities);
                assert!(view.valid());
                assert_eq!(
                    view.trader_offer(&l.entities[0], slot),
                    Some(TraderOffer {
                        sold_out: turn == o.stock,
                        ..o
                    })
                );
                purchase(&mut l, &mut w, &mut buyer, slot);
                if turn < o.stock {
                    assert_eq!(
                        amounts(&buyer, o.goods),
                        usize::from(o.goods.count),
                        "{turn} {o:?}"
                    );
                    assert_eq!(amounts(&buyer, o.cost), 0);
                } else {
                    assert_eq!(amounts(&buyer, o.goods), 0);
                    assert_eq!(amounts(&buyer, o.cost), usize::from(o.cost.count));
                }
                if turn + 1 == o.stock {
                    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                }
            }
        }
    }
    assert_eq!(prices, (6..=20).collect());
    assert_eq!(all.len(), 102);
    assert!(all.contains(&(false, 721, 0)));
    assert!(!all.contains(&(false, 351, 15)));
}

#[test]
fn pay_and_receive_only_as_one_successful_visible_survival_action() {
    let mut w = World::new(7);
    let slot = 2;
    let (id, o) = (1..)
        .find_map(|id| {
            let o = offer(id, slot, 0)?;
            (o.cost.count >= 3).then_some((id, o))
        })
        .unwrap();
    let mut l = stall(id);
    let mut a = Explorer::default();
    let refused = |l: &mut Life, a: &mut Explorer, payment: Option<Stack>, w: &mut World| {
        a.pack.items.belt[slot] = payment;
        let before = a.pack.items.clone();
        purchase(l, w, a, slot);
        assert!(l.families.markets.is_empty());
        assert_eq!(a.pack.items, before);
    };
    refused(&mut l, &mut a, None, &mut w);
    for bad in [
        Stack::one(264),
        Stack {
            count: o.cost.count - 1,
            ..o.cost
        },
        Stack { meta: 1, ..o.cost },
        Stack {
            count: 65,
            ..o.cost
        },
    ] {
        refused(&mut l, &mut a, Some(bad), &mut w);
    }
    a.mode = Mode::Creative;
    refused(&mut l, &mut a, Some(o.cost), &mut w);
    a.mode = Mode::Survival;
    w.set(0, 182, -1, Block::Stone);
    refused(&mut l, &mut a, Some(o.cost), &mut w);
    w.set(0, 182, -1, Block::Air);
    a.pack.items.belt.fill(Some(Stack::one(1)));
    a.pack.items.bag.fill(Some(Stack::one(1)));
    refused(
        &mut l,
        &mut a,
        Some(Stack {
            count: o.cost.count + 1,
            ..o.cost
        }),
        &mut w,
    );
    a.pack.items.belt[slot] = Some(o.cost);
    purchase(&mut l, &mut w, &mut a, slot);
    assert_eq!(a.pack.items.belt[slot], Some(o.goods));
    assert_eq!(l.families.markets[&id].used[slot], 1);
}

#[test]
fn views_show_only_visible_traders_and_nine_bits_of_shared_availability() {
    use recovery::{TraderStock, VillageView};
    let mut l = stall(2);
    l.entity([0., 181., -4.], Body::Creature(WanderingTrader), 20);
    l.entity([0., 181., -3.], Body::Creature(Creature::TraderLlama), 20);
    let mask = |id| TraderStock { id, sold_out: 0 };
    let feet = aim(0).feet;
    assert_eq!(
        l.village_view(feet, 1, &l.entities[..1]).traders,
        vec![mask(2)]
    );
    l.entities.reverse();
    let mut view = l.village_view(feet, 1, &l.entities);
    assert_eq!(view.traders, vec![mask(2), mask(3)]);
    assert!(view.valid());
    let e = &l.entities[1];
    assert!(view.trader_offer(e, 8).is_some());
    assert!(view.trader_offer(e, 9).is_none());
    let mut fake = l.entities[0].clone();
    fake.id = e.id;
    assert!(view.trader_offer(&fake, 0).is_none());
    fake.body = e.body;
    fake.health = 0;
    assert!(view.trader_offer(&fake, 0).is_none());
    let mut saved = serde_json::to_value(&view).unwrap();
    assert_eq!(
        saved["traders"][0],
        serde_json::json!({"id":2,"sold_out":0})
    );
    saved.as_object_mut().unwrap().remove("traders");
    let old: VillageView = serde_json::from_value(saved).unwrap();
    assert!(old.valid() && old.trader_offer(e, 0).is_none());
    view.traders[0].sold_out = 511;
    assert!(
        view.valid()
            && (0..9).all(|slot| view.trader_offer(&l.entities[2], slot).unwrap().sold_out)
    );
    view.traders[0].sold_out = 512;
    assert!(!view.valid());
    for ids in [
        vec![0],
        vec![2, 2],
        vec![2, 1],
        (1..=Life::VIEW_LIMIT as u64 + 1).collect(),
    ] {
        view.traders = ids.into_iter().map(mask).collect();
        assert!(!view.valid());
    }
}

#[test]
fn old_saves_start_fresh_bad_counts_fail_and_no_market_survives_a_dead_actor() {
    let id = 7;
    let l = stall(id);
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    let mut w = World::new(7);
    let mut a = Explorer::default();
    let o = offer(id, 0, 0).unwrap();
    a.pack.items.belt[0] = Some(o.cost);
    purchase(&mut l, &mut w, &mut a, 0);
    let mut save = serde_json::to_value(&l).unwrap();
    assert_eq!(save["families"]["markets"]["7"]["used"][0], 1);
    for bad in [serde_json::json!(o.stock + 1), serde_json::json!(-1)] {
        save["families"]["markets"]["7"]["used"][0] = bad;
        assert!(serde_json::from_value::<Life>(save.clone()).is_err());
    }
    save["families"]["markets"]["7"]["used"] = serde_json::json!([1, 0, 0]);
    assert!(serde_json::from_value::<Life>(save).is_err());
    l.entities[0].health = 0;
    l.retire_visitors(&w, &[]);
    assert!(l.families.markets.is_empty());
}
