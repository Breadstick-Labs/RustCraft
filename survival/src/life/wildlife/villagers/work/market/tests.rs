use super::listings::stew;
use super::*;
use crate::alchemy::Effect;
const FARMER: Outfit = Outfit {
    origin: Origin::Plains,
    profession: Profession::Farmer,
};

const AIM: Aim = Aim {
    feet: [0.5, 116., 2.5],
    direction: [0., 0., -1.],
    hit: None,
    slot: 0,
    can_place: false,
};

fn stall(id: u64, xp: u8) -> (World, Life) {
    food_stall(id, xp, Block::Composter, Profession::Farmer)
}

fn food_stall(id: u64, xp: u8, block: Block, job: Profession) -> (World, Life) {
    stall_in(Generator::Watersheds, id, xp, block, job)
}

fn stall_in(generator: Generator, id: u64, xp: u8, block: Block, job: Profession) -> (World, Life) {
    let mut w = World::with_generator(15, generator);
    for x in -2..=2 {
        for z in -2..=3 {
            w.set(x, 115, z, Block::Stone);
            for y in 116..=119 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    w.set(1, 116, 0, block);
    let mut life = Life {
        next_id: id - 1,
        ..Default::default()
    };
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.set_world_time(2500);
    life.entity([0.5, 116., 0.5], Body::Creature(Creature::Villager), 20);
    life.tick(&mut w, &[AIM.feet]);
    assert_eq!(life.entities[0].villager().unwrap().profession, job);
    life.careers.get_mut(&id).unwrap().experience = xp;
    (w, life)
}

fn trade(
    w: &mut World,
    life: &mut Life,
    a: &mut Explorer,
    slot: usize,
    hand: Stack,
) -> Option<Stack> {
    a.pack.items.belt[slot] = Some(hand);
    assert!(life.villager_use(w, a, Aim { slot, ..AIM }, 0, None));
    a.pack.items.belt[slot]
}

#[test]
fn expert_composter_farmer_sells_cake_and_one_fixed_stew_for_an_emerald() {
    let (mut w, life) = stall(7, 150);
    let mut goods = std::collections::BTreeSet::new();
    for slot in 0..9 {
        let mut a = Explorer::default();
        a.pack.items.belt.fill(Some(Stack::one(1)));
        let mut l = life.clone();
        let result = trade(&mut w, &mut l, &mut a, slot, Stack::one(EMERALD)).unwrap();
        if matches!(result.id, 354 | 682) {
            assert_eq!(l.careers[&7].experience, 165);
            assert_eq!(result.count, 1);
            goods.insert(result.id);
        }
    }
    assert_eq!(goods, [354, 682].into_iter().collect());
}

#[test]
fn two_distinct_per_level_all_listings_and_six_fixed_doses() {
    let mut appearances = [0; 14];
    let mut doses = std::collections::BTreeSet::new();
    for id in 1..=10_000 {
        let mut career = Career {
            produce: Some(Supply(Counters::Farmer([0; 14]))),
            ..Default::default()
        };
        let mut prior = 0;
        for (xp, level) in [
            (0, 1),
            (9, 1),
            (10, 2),
            (69, 2),
            (70, 3),
            (149, 3),
            (150, 4),
            (249, 4),
            (250, 5),
        ] {
            career.experience = xp;
            let board = career.market_stock(id, Profession::Farmer).unwrap();
            assert_eq!(board.level, level);
            let open = board.choices(Profession::Farmer);
            assert_eq!(open.count_ones(), 2 * u32::from(level));
            assert_eq!(open & prior, prior);
            prior = open;
        }
        for (i, n) in appearances.iter_mut().enumerate() {
            *n += usize::from(prior & (1 << i) != 0);
        }
        doses.insert(stew(id).meta);
    }
    assert!(appearances[..5].iter().all(|n| (3800..4200).contains(n)));
    assert!(appearances[5..8].iter().all(|n| (6450..6900).contains(n)));
    assert_eq!(appearances[8..], [10_000; 6]);
    use Effect::*;
    let expected = [
        (NightVision, 100),
        (JumpBoost, 160),
        (Weakness, 140),
        (Blindness, 120),
        (Poison, 280),
        (Saturation, 7),
    ]
    .map(|(e, t)| Stack::stew_with(e, t).unwrap().meta);
    assert_eq!(doses, expected.into_iter().collect());
}

fn quote(life: &Life, slot: usize, hand: Option<Stack>) -> MarketOffer {
    life.village_view(AIM.feet, 0, &life.resident_views())
        .market_offer(&life.entities[0], slot, hand)
        .unwrap()
}

fn seller_id(index: usize) -> u64 {
    (1..1000)
        .find(|&id| {
            let board = MarketStock {
                id,
                level: 5,
                sold_out: 0,
                expanded_draw: false,
                prices: None,
            };
            board.choices(Profession::Farmer) & (1 << index) != 0
        })
        .unwrap()
}

#[test]
fn all_fourteen_offers_match_the_actual_cost_goods_and_experience() {
    let expected = [
        (296, 20, 388, 1, 16, 2),
        (659, 26, 388, 1, 16, 2),
        (585, 22, 388, 1, 16, 2),
        (685, 15, 388, 1, 16, 2),
        (388, 1, 297, 6, 16, 1),
        (86, 6, 388, 1, 12, 10),
        (388, 1, 720, 4, 12, 5),
        (388, 1, 260, 4, 16, 5),
        (388, 3, 357, 18, 12, 10),
        (103, 4, 388, 1, 12, 20),
        (388, 1, 354, 1, 12, 15),
        (388, 1, 682, 1, 12, 15),
        (388, 3, 584, 3, 12, 30),
        (388, 4, 382, 3, 12, 30),
    ];
    for (i, (payment, cost, goods, count, limit, xp)) in expected.into_iter().enumerate() {
        let start: u8 = match i {
            0..=4 => 0,
            5..=7 => 10,
            8..=9 => 70,
            10..=11 => 150,
            _ => 250,
        };
        let id = seller_id(i);
        let (mut w, mut life) = stall(id, start);
        let hand = stack(payment, cost);
        let browse = (payment == EMERALD).then_some(hand);
        let slot = (0..9)
            .find(|&slot| {
                let q = quote(&life, slot, browse);
                q.cost == hand && q.goods.id == goods
            })
            .unwrap();
        let q = quote(&life, slot, Some(hand));
        assert_eq!((q.goods.count, q.stock, q.sold_out), (count, limit, false));
        assert!(q.goods.valid());
        assert_eq!(q.cost, hand);
        let stock = life.careers[&id].buyer_stock(id, FARMER, 20).unwrap();
        let (_, discounted) = stock.quote(FARMER, slot, Some(hand)).unwrap();
        assert_eq!(discounted.cost.count, (cost - 1).max(1));
        let mut a = Explorer::default();
        a.pack.items.belt.fill(Some(stack(4, 64)));
        a.pack.items.bag.fill(Some(stack(4, 64)));
        for invalid in [
            stack(payment, cost + 1),
            stack(payment, cost - 1),
            Stack { meta: 1, ..hand },
        ] {
            assert_eq!(
                trade(&mut w, &mut life, &mut a, slot, invalid),
                Some(invalid)
            );
            assert_eq!(life.careers[&id].experience, start);
            assert!(!life.careers[&id].traded);
        }
        assert_eq!(trade(&mut w, &mut life, &mut a, slot, hand), Some(q.goods));
        let career = &life.careers[&id];
        assert_eq!(career.experience, start.saturating_add(xp).min(250));
        assert_eq!(career.produce.as_ref().unwrap().used()[i], 1);
        assert!(career.traded);
    }
}

#[test]
fn stock_is_shared_across_customers_and_reload_until_next_shift() {
    let id = 7;
    let (mut w, mut life) = stall(id, 250);
    let pay = Stack::one(EMERALD);
    let slot = (0..9)
        .find(|&s| quote(&life, s, Some(pay)).goods.id == 682)
        .unwrap();
    for n in 0..=12 {
        let q = quote(&life, slot, Some(pay));
        assert_eq!(q.goods, stew(id));
        assert_eq!(q.sold_out, n == 12);
        let mut a = Explorer {
            owner: n + 1,
            ..Explorer::default()
        };
        a.pack.items.belt.fill(Some(Stack::one(1)));
        assert_eq!(
            trade(&mut w, &mut life, &mut a, slot, pay),
            Some(if n < 12 { q.goods } else { pay })
        );
        if n == 5 {
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        }
    }
    assert!((0..9).any(|s| {
        let q = quote(&life, s, Some(pay));
        q.goods.id == 354 && !q.sold_out
    }));
    for (time, post, closed) in [
        (3300, Block::Composter, true),
        (5600, Block::Air, true),
        (5800, Block::composter(3), false),
    ] {
        w.set(1, 116, 0, post);
        life.set_world_time(time);
        for _ in 0..21 {
            life.entities[0].at = [0.5, 116., 0.5];
            life.tick(&mut w, &[AIM.feet]);
        }
        let q = quote(&life, slot, Some(pay));
        assert_eq!(q.goods, stew(id));
        assert_eq!(q.sold_out, closed);
    }
}

#[test]
fn legacy_and_invalid_stock_do_not_create_usable_offers() {
    let (w, life) = stall(7, 0);
    let mut old = serde_json::to_value(&life.careers[&7]).unwrap();
    old.as_object_mut().unwrap().remove("produce");
    old["traded"] = true.into();
    let mut c: Career = serde_json::from_value(old.clone()).unwrap();
    c.update_market(&w, Profession::Farmer);
    assert!(c.market_stock(7, Profession::Farmer).is_none());
    assert_eq!(serde_json::to_value(&c).unwrap(), old);
    old["produce"] = vec![17u8; 14].into();
    assert!(serde_json::from_value::<Career>(old).is_err());

    let mut view = life.village_view(AIM.feet, 0, &life.resident_views());
    let decoded: recovery::VillageView =
        serde_json::from_slice(&serde_json::to_vec(&view).unwrap()).unwrap();
    assert_eq!(view, decoded);
    assert!(view.valid());
    let row = view.farmers[0];
    assert!(row.valid(&life.resident_views()));
    let mut peer = life.entities[0].as_view();
    peer.body = Body::Young(Creature::Villager);
    assert!(!row.valid(&[peer]));
    for invalid in [
        MarketStock { level: 6, ..row },
        MarketStock { id: 0, ..row },
        MarketStock {
            sold_out: 1 << 11,
            ..row
        },
    ] {
        view.farmers[0] = invalid;
        assert!(!view.valid());
        assert!(view.market_offer(&life.entities[0], 0, None).is_none());
    }
    view.farmers = vec![row, row];
    assert!(!view.valid());
}

#[test]
fn promotion_cannot_replace_another_customers_pending_sale() {
    let (mut w, life) = stall(7, 65);
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    let pay = stack(EMERALD, 3);
    let view = life.village_view(AIM.feet, 0, &life.resident_views());
    let sale = |slot| view.market_offer(&life.entities[0], slot, Some(pay));
    let pie = sale(0).unwrap();
    assert_eq!((pie.goods.id, pie.cost), (720, Stack::one(EMERALD)));
    let pending: [_; 9] = std::array::from_fn(sale);
    let mut a = Explorer {
        owner: 42,
        ..Explorer::default()
    };
    assert_eq!(
        trade(&mut w, &mut life, &mut a, 0, pie.cost),
        Some(pie.goods)
    );
    assert_eq!(life.careers[&7].experience, 70);
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    for (slot, before) in pending.into_iter().enumerate() {
        let Some(order) = before else { continue };
        assert_eq!(quote(&life, slot, Some(pay)), order, "slot {slot}");
        let mut b = Explorer {
            owner: 43,
            ..Explorer::default()
        };
        b.pack.items.belt.fill(Some(Stack::one(1)));
        let mut second = life.clone();
        assert_eq!(
            trade(&mut w, &mut second, &mut b, slot, order.cost),
            Some(order.goods)
        );
    }
}

#[test]
fn crops_unlock_a_path_to_pie_stew_and_master_goods() {
    // Choose a farmer who will offer pie. All progression is earned.
    let id = seller_id(6);
    let (mut w, mut life) = stall(id, 0);
    let mut a = Explorer::default();
    let crop = quote(&life, 0, None).cost;
    life.environment.love.insert(id, life.time + 600);
    for (hand, goods, reps, target) in [
        (crop, 388, 5, 10),
        (Stack::one(EMERALD), 720, 12, 70),
        (stack(103, 3), 388, 4, 150),
        (Stack::one(EMERALD), 682, 7, 250),
        (stack(EMERALD, 2), 584, 1, 250),
    ] {
        let slot = (0..9)
            .find(|&s| quote(&life, s, Some(hand)).goods.id == goods)
            .unwrap();
        let q = quote(&life, slot, Some(hand));
        assert_eq!(q.cost, hand);
        for n in 1..=reps {
            a.pack.items.belt.fill(Some(Stack::one(1)));
            a.pack.items.belt[slot] = Some(hand);
            life.act(
                &mut w,
                &mut a,
                Aim { slot, ..AIM },
                false,
                Some(crate::life::Command::Use),
            );
            assert_eq!(a.pack.items.belt[slot], Some(q.goods));
            let rewards = serde_json::to_value(&life.encounter).unwrap();
            let xp = rewards["rewards"].as_array().unwrap().last().unwrap()["xp"]
                .as_u64()
                .unwrap();
            let promoted = n == reps && goods != 584;
            assert!(if promoted {
                (8..=11).contains(&xp)
            } else {
                (3..=6).contains(&xp)
            });
        }
        assert_eq!(life.careers[&id].experience, target);
    }
}

#[test]
fn a_barrel_fisherman_cannot_turn_an_emerald_alone_into_six_cooked_fish() {
    let (mut w, life) = food_stall(7, 10, Block::BarrelDown, Profession::Fisherman);
    for slot in 0..9 {
        let mut actor = Explorer::default();
        actor.pack.items.belt.fill(Some(Stack::one(1)));
        let mut session = life.clone();
        let result = trade(&mut w, &mut session, &mut actor, slot, Stack::one(EMERALD)).unwrap();
        assert!(
            !matches!(result.id, 350 | 517),
            "received {result:?} without fish"
        );
    }
}

#[test]
fn every_journeyman_smoker_buys_beef_and_mutton() {
    let (mut w, mut life) = food_stall(7, 70, Block::SmokerWest, Profession::Butcher);
    for lot in [stack(363, 10), stack(423, 7)] {
        let mut actor = Explorer::default();
        assert_eq!(
            trade(&mut w, &mut life, &mut actor, 0, lot),
            Some(Stack::one(EMERALD))
        );
    }
}

mod food_posts;
mod guild;
mod pricing;
mod specialists;

#[test]
fn offhand_transactions_follow_the_visible_row_and_preserve_change() {
    let (mut w, life) = food_stall(19, 250, Block::BlastFurnaceEast, Profession::Armorer);
    let aim = Aim { slot: 8, ..AIM };
    let mut p = Player::new(15);
    p.feet = aim.feet;
    p.slot = aim.slot;
    p.yaw = 0.;
    p.pitch = 0.;
    for (sneak, piece) in [(false, 310), (true, 311)] {
        p.sneaking = sneak;
        let mut life = life.clone();
        let mut a = Explorer::default();
        a.pack.items.bag.fill(Some(stack(4, 64)));
        a.pack.items.belt.fill(Some(stack(4, 64)));
        a.pack.items.belt[8] = None;
        a.gear.offhand = Some(stack(EMERALD, 64));
        let view = life.village_view(aim.feet, a.owner, &life.resident_views());
        let offer = view
            .market_offer_with_stance(&life.entities[0], 8, a.gear.offhand, sneak)
            .unwrap();
        assert_eq!(offer.goods.id, piece);
        assert!(offer.payable(&a.pack.items, 8, a.gear.offhand));
        life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
        assert_eq!(a.interaction.hand, Hand::Off);
        assert_eq!(a.gear.offhand, Some(stack(EMERALD, 64 - offer.cost.count)));
        assert_eq!(a.pack.items.belt[8], Some(offer.goods));
        assert!(life.careers[&19].traded);
    }
}

#[test]
fn a_secondary_purchase_needs_a_clear_reachable_resident_and_an_empty_selection() {
    let (mut w, mut life) = stall(7, 150);
    let amount = stack(EMERALD, 64);
    let q = quote(&life, 0, Some(amount));
    let mut a = Explorer::default();
    a.gear.offhand = Some(amount);
    let at = life.entities[0].at;
    for obstruction in ["main", "wall", "distance"] {
        match obstruction {
            "main" => a.pack.items.belt[0] = Some(Stack::one(4)),
            "wall" => {
                w.set(0, 117, 1, Block::Stone);
            }
            _ => life.entities[0].at[2] = -4.,
        }
        let before = a.pack.items.clone();
        life.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert_eq!(a.gear.offhand, Some(amount), "{obstruction}");
        assert_eq!(a.pack.items, before);
        assert!(!life.careers[&7].traded);
        w.set(0, 117, 1, Block::Air);
        a.pack.items.belt[0] = None;
        life.entities[0].at = at;
    }
    // A real foreground purchase takes priority over the table behind it.
    w.set(0, 117, -1, Block::CraftingTable);
    let aim = Aim {
        hit: Some(([0, 117, -1], [0, 117, 0])),
        ..AIM
    };
    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(a.station, Station::Closed);
    assert_eq!(a.gear.offhand, Some(stack(EMERALD, 64 - q.cost.count)));
    assert_eq!(a.pack.items.belt[0], Some(q.goods));
    assert!(life.careers[&7].traded);
}

#[test]
fn an_offhand_quill_or_emerald_pays_a_librarian_only_for_the_quoted_offer() {
    let (mut w, mut life) = food_stall(1, 150, Block::Lectern, Profession::Librarian);
    let mut a = Explorer::default();
    let blank = Stack::one(386);
    let offer = quote(&life, 0, Some(blank));
    assert_eq!((offer.cost, offer.goods), (blank, Stack::one(EMERALD)));
    a.gear.offhand = Some(blank);
    life.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert_eq!(a.interaction.hand, Hand::Off);
    assert_eq!(a.pack.items.belt[0], Some(offer.goods));
    assert_eq!(a.gear.offhand, None);
    let deal = quote(&life, 0, Some(Stack::one(EMERALD)));
    assert_eq!(deal.ingredient, Some(Stack::one(340)));
    assert_eq!(deal.goods.id, 403);
    a.pack.items.belt[0] = None;
    a.gear.offhand = Some(deal.cost);
    for supplied in [false, true] {
        a.pack.items.bag[0] = supplied.then_some(Stack::one(340));
        assert_eq!(deal.payable(&a.pack.items, 0, a.gear.offhand), supplied);
        life.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert_eq!(a.pack.items.bag[0], None);
        assert_eq!(a.gear.offhand, (!supplied).then_some(deal.cost));
        assert_eq!(a.pack.items.belt[0], supplied.then_some(deal.goods));
    }
}
