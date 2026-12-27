use super::*;

fn reload(l: Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap()
}

#[test]
fn a_real_sleep_records_its_start_once_across_reload() {
    let (l, mut w, ids) = sleepers(1, 1);
    let mut l = reload(l);
    ticks(&mut l, &mut w, point(-10, 0), 100);
    assert_eq!(l.brains[&ids[0]].last_sleep, Some(100));
    assert_eq!(
        l.entities.iter().find(|m| m.id == ids[0]).unwrap().at,
        [0.5, Y as f32 + 0.6875, 1.5]
    );
}

#[test]
fn first_guard_scan_waits_for_tick_200() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Creature::Villager, 0, 0);
    add(&mut l, IronGolem, 4, 0);
    l.time = 99;
    ticks(&mut l, &mut w, point(-10, 0), 100);
    assert_eq!(l.brains[&id].guard_seen, None);
    let mut l = reload(l);
    ticks(&mut l, &mut w, point(-10, 0), 1);
    assert_eq!(l.brains[&id].guard_seen, Some(200));
}

#[test]
fn conversation_can_start_on_the_first_visible_tick_between_clock_boundaries() {
    let (mut l, mut w, _) = sleepers(5, 5);
    l.time = 1200;
    l.set_world_time(5000);
    ticks(&mut l, &mut w, point(-10, 0), 1);
    assert_eq!(guards(&l), 1);
}

#[test]
fn the_pillow_must_be_in_reach_clear_and_accessible_for_both_ages() {
    use Creature::Villager;
    for body in [Body::Creature(Villager), Body::Young(Villager)] {
        for (dx, barrier, occupied, expected) in [
            (1.9, false, false, true),
            (1.94, false, false, false),
            (1.9, true, false, false),
            (1.9, false, true, false),
        ] {
            let (mut l, mut w) = arena();
            w.set(0, Y, 0, Block::BedHeadNorth);
            w.set(0, Y, 1, Block::BedFootNorth);
            if barrier {
                w.set(1, Y, 0, Block::Stone);
            }
            l.entity([0.5 + dx, Y as f32, 0.5], body, 20);
            let id = l.entities[0].id;
            let observer = if occupied { point(0, 0) } else { point(-10, 0) };
            l.time = 99;
            ticks(&mut l, &mut w, observer, 1);
            let b = &l.brains[&id];
            assert_eq!(
                b.last_sleep,
                expected.then_some(100),
                "{body:?} {dx} {barrier} {occupied}"
            );
            assert_eq!(b.sleeping_at, expected.then_some([0, Y, 0]));
        }
    }
}

#[test]
fn wake_does_not_erase_last_nights_sleep_or_release_the_player_claim() {
    let (mut l, mut w, ids) = sleepers(1, 1);
    ticks(&mut l, &mut w, point(-10, 0), 1);
    let head = [0, Y, 1];
    assert!(l.wake_resident(head));
    assert!(!l.wake_resident(head));
    let mut l = reload(l);
    l.time = 199;
    ticks(&mut l, &mut w, point(-10, 0), 1);
    assert_eq!(l.brains[&ids[0]].sleeping_at, None);
    l.occupied = Some([head].into());
    l.time = 299;
    ticks(&mut l, &mut w, point(-10, 0), 1);
    let b = &l.brains[&ids[0]];
    assert_eq!(b.last_wake, Some(101));
    assert_eq!(b.sleeping_at, None);
    assert_eq!(b.last_sleep, Some(100));
}

#[test]
fn conversation_cooldown_belongs_to_both_residents_even_when_too_few_can_call() {
    let (mut l, mut w, ids) = sleepers(2, 2);
    for x in 0..=1 {
        w.set(x, Y, 1, Block::Air);
    }
    let first = point(0, 0);
    let other = point(2, 1);
    for z in 0..=1 {
        w.set(1, Y + 1, z, Block::Stone);
    }
    l.entities[0].at = first;
    l.entities[1].at = other;
    l.time = 1199;
    l.set_world_time(5000);
    ticks(&mut l, &mut w, point(-10, 0), 1);
    for id in &ids {
        assert_eq!(l.brains[id].last_gossip, None);
    }
    for z in 0..=1 {
        w.set(1, Y + 1, z, Block::Air);
    }
    l.entities[0].at = first;
    l.entities[1].at = other;
    ticks(&mut l, &mut w, point(-10, 0), 1);
    for id in &ids {
        assert_eq!(l.brains[id].last_gossip, Some(1201));
    }
    let mut l = reload(l);
    let third = add(&mut l, Creature::Villager, 0, 1);
    for t in [2400, 2401] {
        l.entities[0].at = first;
        l.entities[1].at = point(8, 0);
        l.entities[2].at = point(0, 1);
        l.time = t - 1;
        ticks(&mut l, &mut w, point(-10, 0), 1);
        assert_eq!(l.brains[&third].last_gossip, (t == 2401).then_some(t));
        assert_eq!(l.brains[&ids[1]].last_gossip, Some(1201));
    }
    assert_eq!(guards(&l), 0);
}

#[test]
fn a_sleeping_resident_cannot_accept_bread_until_woken() {
    let (mut l, mut w, _) = sleepers(1, 1);
    let mut a = Explorer::default();
    let bread = Stack {
        count: 3,
        ..Stack::one(297)
    };
    a.pack.items.belt[0] = Some(bread);
    let aim = Aim {
        feet: point(0, 4),
        ..aim(0.)
    };
    assert!(!l.villager_use(&mut w, &mut a, aim, 0, None));
    assert_eq!(a.pack.items.belt[0], Some(bread));
    assert!(l.wake_resident([0, Y, 1]));
    assert!(l.villager_use(&mut w, &mut a, aim, 0, None));
    assert_eq!(a.pack.items.belt[0], None);
}
