use super::*;

fn pile(l: &mut Life, food: u16, count: u8, x: i32) {
    l.drop_stack(
        point(x, 0),
        Stack {
            count,
            ..Stack::one(food)
        },
    );
    l.entities.last_mut().unwrap().age = 10;
}

fn remaining(l: &Life, id: u64) -> Option<u64> {
    serde_json::to_value(&l.brains[&id]).unwrap()["barter"]["fed"].as_u64()
}

#[test]
fn a_hungry_piglin_eating_thrown_pork_is_not_a_gold_distraction() {
    use crate::progress::Goal as Award;
    for item in [319, 320, 266] {
        let (mut l, mut w) = arena();
        let adult = add(&mut l, Piglin, 0, 0);
        let (mut a, mut p) = buyer();
        a.gear.armor.fill(None);
        p.feet = point(-30, 0);
        pile(&mut l, item, 1, 0);
        l.pickups.toss(l.next_id, [0.; 3], a.owner);
        l.entities.last_mut().unwrap().age = 40;
        reload(&mut l);
        l.tick_players(&mut w, [(&a, &p)]);
        l.record_progress(&mut a, p.feet);
        assert!(drops(&l).is_empty(), "the piglin must accept {item}");
        if item != 266 {
            assert_eq!(remaining(&l, adult), Some(200));
        }
        assert_eq!(a.journal.has(Award::DistractPiglin), item == 266);
    }
}

#[test]
fn disabling_ground_pickup_still_allows_a_direct_exchange_and_its_reward() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    l.rules.mob_griefing = false;
    pile(&mut l, 266, 1, 0);
    pile(&mut l, 319, 1, 0);
    let observer = point(-30, 0);
    ticks(&mut l, &mut w, observer, 1);
    assert_eq!(drops(&l).len(), 2);
    assert!(!l.brains[&id].inspecting_gold());
    let (mut actor, _) = buyer();
    assert!(l.offer_gold(&mut actor, 0, 0));
    assert_eq!(actor.pack.items.belt[0], None);
    ticks(&mut l, &mut w, observer, 119);
    reload(&mut l);
    assert!(l.brains[&id].inspecting_gold());
    ticks(&mut l, &mut w, observer, 1);
    assert!(!l.brains[&id].inspecting_gold());
    let items = drops(&l);
    assert_eq!(items.len(), 3);
    assert!(items.contains(&Stack::one(266)) && items.contains(&Stack::one(319)));
}

#[test]
fn sharing_one_chop_never_duplicates_a_meal_or_creates_an_ingot_on_death() {
    for food in [319, 320] {
        let (mut l, mut w) = arena();
        let adult = add(&mut l, Piglin, 0, 0);
        let young = l.next_id + 1;
        l.entity(point(1, 0), Body::Young(Piglin), 16);
        pile(&mut l, food, 1, 0);
        ticks(&mut l, &mut w, point(-30, 0), 1);
        reload(&mut l);
        assert!(drops(&l).is_empty());
        assert_eq!(
            [adult, young]
                .into_iter()
                .filter(|&id| remaining(&l, id) == Some(200))
                .count(),
            1
        );
        for id in [adult, young] {
            assert!(!l.brains[&id].inspecting_gold());
            let mut dead = mob(&l, id).clone();
            dead.health = 0;
            l.return_unspent_gold(&dead);
        }
        assert!(drops(&l).is_empty());
    }
}

#[test]
fn the_meal_pause_survives_a_trade_and_expires_after_two_hundred_active_turns() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    let observer = point(-30, 0);
    pile(&mut l, 320, 2, 0);
    ticks(&mut l, &mut w, observer, 1);
    assert_eq!(drops(&l), [Stack::one(320)]);
    assert_eq!(remaining(&l, id), Some(200));
    let (mut actor, _) = buyer();
    assert!(l.offer_gold(&mut actor, 0, 0));
    ticks(&mut l, &mut w, observer, 120);
    assert_eq!(remaining(&l, id), Some(80));
    reload(&mut l);
    l.tick(&mut w, &[]);
    assert_eq!(remaining(&l, id), Some(80));
    l.rules.mob_griefing = false;
    ticks(&mut l, &mut w, observer, 78);
    assert_eq!(remaining(&l, id), Some(2));
    l.rules.mob_griefing = true;
    let at = mob(&l, id).at;
    l.entities
        .iter_mut()
        .find(|e| matches!(e.body,Body::Drop(s) if s.id == 320))
        .unwrap()
        .at = at;
    ticks(&mut l, &mut w, observer, 1);
    assert!(drops(&l).contains(&Stack::one(320)));
    assert_eq!(remaining(&l, id), Some(1));
    ticks(&mut l, &mut w, observer, 1);
    assert!(!drops(&l).contains(&Stack::one(320)));
    assert_eq!(remaining(&l, id), Some(200));
}

#[test]
fn an_ingot_takes_priority_and_only_visible_pork_attracts_an_idle_piglin() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    let observer = point(-30, 0);
    pile(&mut l, 319, 1, 0);
    pile(&mut l, 266, 1, 1);
    ticks(&mut l, &mut w, observer, 1);
    assert!(l.brains[&id].inspecting_gold());
    assert_eq!(drops(&l), [Stack::one(319)]);

    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    pile(&mut l, 319, 1, 4);
    pile(&mut l, 363, 1, 0);
    for y in Y..=Y + 2 {
        w.set(2, y, 0, Block::Stone);
    }
    ticks(&mut l, &mut w, observer, 1);
    assert_ne!(l.brains[&id].plan.goal, Goal::Gather);
    assert_eq!(drops(&l).len(), 2);
    for y in Y..=Y + 2 {
        w.set(2, y, 0, Block::Air);
    }
    ticks(&mut l, &mut w, observer, 30);
    assert_eq!(drops(&l), [Stack::one(363)]);
    assert!(remaining(&l, id).is_some());
}

#[test]
fn legacy_and_out_of_range_meal_timers_have_distinct_save_behavior() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    pile(&mut l, 320, 1, 0);
    ticks(&mut l, &mut w, point(-30, 0), 1);
    let mut state = serde_json::to_value(&l.brains[&id]).unwrap();
    for n in [0, 201, 255] {
        state["barter"]["fed"] = serde_json::json!(n);
        assert!(serde_json::from_value::<Brain>(state.clone()).is_err());
    }
    state["barter"].as_object_mut().unwrap().remove("fed");
    l.brains.insert(id, serde_json::from_value(state).unwrap());
    assert!(l.valid_barters());
    assert_eq!(remaining(&l, id), None);
}
