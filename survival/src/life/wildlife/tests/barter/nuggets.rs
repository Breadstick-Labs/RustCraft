use super::*;

fn nuggets(count: u8) -> Stack {
    Stack {
        count,
        ..Stack::one(371)
    }
}

fn stash(l: &Life, id: u64) -> u64 {
    serde_json::to_value(&l.brains[&id]).unwrap()["barter"]["nuggets"]
        .as_u64()
        .unwrap_or_default()
}

fn ready(l: &mut Life, id: u64, stack: Stack) {
    l.drop_stack(mob(l, id).at, stack);
    l.entities.last_mut().unwrap().age = 10;
}

#[test]
fn both_ages_stash_a_whole_pile_without_admiring_or_trading_it() {
    for body in [Body::Creature(Piglin), Body::Young(Piglin)] {
        let (mut l, mut w) = arena();
        l.entity(point(0, 0), body, 16);
        let id = l.next_id;
        let observer = point(-20, 0);
        l.drop_stack(point(0, 0), nuggets(37));
        ticks(&mut l, &mut w, observer, 1);
        assert_eq!(drops(&l), [nuggets(37)]);
        l.rules.mob_griefing = false;
        l.entities.last_mut().unwrap().age = 10;
        ticks(&mut l, &mut w, observer, 1);
        assert_eq!(drops(&l), [nuggets(37)]);
        l.rules.mob_griefing = true;
        ticks(&mut l, &mut w, observer, 1);
        reload(&mut l);
        assert!(drops(&l).is_empty());
        assert_eq!(stash(&l, id), 37);
        assert!(!l.brains[&id].inspecting_gold());
        ticks(&mut l, &mut w, observer, 120);
        let shown = l
            .visible(observer)
            .into_iter()
            .find(|e| e.id == id)
            .unwrap();
        assert!(!shown.kit.keeping_gold() && !shown.kit.inspecting_gold());
        assert!(drops(&l).is_empty());
        assert_eq!(stash(&l, id), 37);
    }
}

#[test]
fn only_the_ingot_after_a_thrown_nugget_pile_earns_the_distraction() {
    use crate::progress::Goal as Award;

    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    let (mut player, mut body) = buyer();
    player.gear.armor.fill(None);
    body.feet = point(-30, 0);
    // Nuggets go straight into storage. The same unarmored player's next
    // throw, a gold ingot, qualifies as soon as the piglin starts looking.
    for item in [nuggets(37), Stack::one(266)] {
        ready(&mut l, id, item);
        l.pickups.toss(l.next_id, [0.; 3], player.owner);
        l.entities.last_mut().unwrap().age = 40;
        reload(&mut l);
        l.tick_players(&mut w, [(&player, &body)]);
        l.record_progress(&mut player, body.feet);
        assert!(drops(&l).is_empty());
        assert_eq!(stash(&l, id), 37);
        assert_eq!(l.brains[&id].inspecting_gold(), item.id == 266);
        assert_eq!(player.journal.has(Award::DistractPiglin), item.id == 266);
    }
}

#[test]
fn gathering_nuggets_does_not_restart_or_interrupt_a_paid_inspection() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    let (mut actor, _) = buyer();
    let observer = point(-20, 0);
    assert!(l.offer_gold(&mut actor, 0, 0));
    ticks(&mut l, &mut w, observer, 60);
    ready(&mut l, id, nuggets(16));
    ticks(&mut l, &mut w, observer, 1);
    reload(&mut l);
    assert_eq!(stash(&l, id), 16);
    ticks(&mut l, &mut w, observer, 58);
    assert!(l.brains[&id].inspecting_gold());
    assert!(drops(&l).is_empty());
    ticks(&mut l, &mut w, observer, 1);
    assert!(!l.brains[&id].inspecting_gold());
    assert_eq!(drops(&l).len(), 1);
    assert!(!matches!(drops(&l)[0].id, 266 | 371));
    assert_eq!(stash(&l, id), 16);
}

#[test]
fn eight_slots_limit_meals_and_nuggets_but_leave_the_barter_hand_free() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    let observer = point(-20, 0);
    for _ in 0..7 {
        ready(&mut l, id, nuggets(64));
        ticks(&mut l, &mut w, observer, 1);
    }
    assert_eq!(stash(&l, id), 448);
    let mut last_slot = l.clone();
    ready(&mut last_slot, id, Stack::one(319));
    ticks(&mut last_slot, &mut w, observer, 1);
    assert!(drops(&last_slot).is_empty());
    assert_eq!(stash(&last_slot, id), 448);

    ready(&mut l, id, nuggets(1));
    ticks(&mut l, &mut w, observer, 1);
    ready(&mut l, id, Stack::one(319));
    ticks(&mut l, &mut w, observer, 1);
    assert_eq!(drops(&l), [Stack::one(319)]);

    ready(&mut l, id, nuggets(64));
    ticks(&mut l, &mut w, observer, 1);
    reload(&mut l);
    assert_eq!(stash(&l, id), 512);
    let spill = l
        .entities
        .iter()
        .find(|e| matches!(e.body, Body::Drop(s) if s == nuggets(1)))
        .unwrap();
    assert!(!l.pickups.available(spill));
    let (drop_id, origin) = (spill.id, spill.at);
    ticks(&mut l, &mut w, observer, 1);
    let moved = mob(&l, drop_id).at;
    assert!(moved[0] != origin[0] || moved[2] != origin[2]);

    // A full inventory leaves another eligible pile alone, even for one turn.
    ready(&mut l, id, nuggets(64));
    let untouched = l.next_id;
    ticks(&mut l, &mut w, observer, 1);
    assert!(l.pickups.available(mob(&l, untouched)));
    ready(&mut l, id, Stack::one(266));
    ticks(&mut l, &mut w, observer, 1);
    assert!(l.brains[&id].inspecting_gold());
    assert_eq!(stash(&l, id), 512);
    let left = drops(&l);
    assert_eq!(left.len(), 3);
    assert!(left.contains(&nuggets(1)) && left.contains(&nuggets(64)));
    assert!(left.contains(&Stack::one(319)));
}

#[test]
fn a_nearby_nugget_pile_is_gathered_before_walking_to_an_ingot() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    ready(&mut l, id, nuggets(9));
    l.drop_stack(point(4, 0), Stack::one(266));
    l.entities.last_mut().unwrap().age = 10;
    ticks(&mut l, &mut w, point(-20, 0), 1);
    assert_eq!(stash(&l, id), 9);
    assert_eq!(drops(&l), [Stack::one(266)]);
    assert!(!l.brains[&id].inspecting_gold());
}
