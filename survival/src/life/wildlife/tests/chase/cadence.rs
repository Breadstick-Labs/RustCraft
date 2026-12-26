use super::*;

#[test]
fn reaching_the_end_of_the_route_depends_on_both_axes_and_body_size() {
    for (young, gap, completed) in [
        (false, 0.449, true),
        (false, 0.451, false),
        (true, 0.50, true),
        (true, 0.51, false),
        (false, 1., false),
    ] {
        for diagonal in [false, true] {
            let (mut l, mut w) = arena();
            let loaded = w.loaded_count();
            let id = equip(&mut l, Zombie, Weapon::Bare, 10);
            if young {
                l.entities[0].body = Body::Young(Zombie);
            }
            let (mut a, p) = player(11, 0);
            let (b, q) = player(22, -18);
            let mut strikes = Vec::new();
            for t in 1..=150 {
                if !strikes.is_empty() {
                    let dx = if diagonal { gap } else { 0. };
                    l.entities[0].at = [p.feet[0] + dx, p.feet[1], p.feet[2] + gap];
                }
                if strikes.first() == Some(&(t - 2)) {
                    reload(&mut l);
                }
                if t % 2 == 1 {
                    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
                } else {
                    l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
                }
                l.tick_actor(&mut w, &mut a, p.feet, false);
                if view(&l, id).mob_signal() == MobSignal::Strike(0) {
                    strikes.push(t);
                    if strikes.len() == 3 {
                        break;
                    }
                }
            }
            assert_eq!(w.loaded_count(), loaded);
            assert_eq!(strikes.len(), 3);
            let delay = strikes[1] - strikes[0];
            if completed {
                assert!((2..=3).contains(&delay), "{gap} {strikes:?}");
            } else {
                assert_eq!(delay, 20, "{gap} {strikes:?}");
            }
            assert_eq!(strikes[2] - strikes[1], 20);
        }
    }
}

#[test]
fn an_interrupted_pursuit_cannot_spend_a_saved_arrival() {
    let (mut l, mut w) = arena();
    let id = equip(&mut l, Zombie, Weapon::Bare, 10);
    let (mut a, p) = player(11, 0);
    for _ in 0..120 {
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        if view(&l, id).mob_signal() == MobSignal::Strike(0) {
            break;
        }
    }
    assert!(a.vitals.health < 20);
    l.entities[0].at = p.feet;
    l.tick_players(&mut w, [(&a, &p)]);
    l.tick_actor(&mut w, &mut a, p.feet, false);
    let mut saved = serde_json::to_value(&l).unwrap();
    let pursuit = &mut saved["brains"][id.to_string()]["pursuit"];
    assert_eq!(pursuit["zombie_arrived"], true);
    pursuit.as_object_mut().unwrap().remove("zombie_arrived");
    let mut old: Life = serde_json::from_value(saved).unwrap();
    old.tick_players(&mut w, [(&a, &p)]);
    old.tick_actor(&mut w, &mut a, p.feet, false);
    assert_ne!(view(&old, id).mob_signal(), MobSignal::Strike(0));

    reload(&mut l);
    let loaded = w.loaded_count();
    let before = mob(&l, id).at;
    let (other, spectator) = player(23, 200);
    l.tick_players(&mut w, [(&other, &spectator)]);
    assert_eq!(mob(&l, id).at, before);
    reload(&mut l);
    let (mut b, q) = player(22, 0);
    for _ in 0..5 {
        l.tick_players(&mut w, [(&b, &q)]);
        l.tick_actor(&mut w, &mut b, q.feet, false);
        assert_ne!(view(&l, id).mob_signal(), MobSignal::Strike(0));
    }
    assert_eq!(b.vitals.health, 20);
    assert_eq!(w.loaded_count(), loaded);
}

#[test]
fn a_juvenile_must_already_be_in_reach_before_stepping_in() {
    for (gap, hit) in [(1.37328, true), (1.37329, false)] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = Difficulty::Normal;
        let (mut a, p) = player(11, 0);
        let id = add(&mut l, Zombie, -1, 0);
        l.entities[0].body = Body::Young(Zombie);
        l.entities[0].at[0] = p.feet[0] - gap;
        l.alarm(id, a.owner, p.feet);
        for step in 1..=2 {
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            assert_eq!(
                view(&l, id).mob_signal() == MobSignal::Strike(0),
                hit == (step == 1),
                "gap={gap} step={step}"
            );
            assert_eq!(a.vitals.health, if hit || step == 2 { 17 } else { 20 });
            if step == 1 {
                assert!((p.feet[0] - mob(&l, id).at[0] - (gap - 0.11902)).abs() < 0.0001);
                reload(&mut l);
            }
        }
    }
}

#[test]
fn a_juvenile_brakes_at_the_short_endpoint_before_starting_its_first_attack() {
    let (mut l, mut w) = arena();
    l.rules.difficulty = Difficulty::Normal;
    let loaded = w.loaded_count();
    let (mut a, p) = player(11, 17);
    let id = add(&mut l, Zombie, -18, 0);
    l.entities[0].body = Body::Young(Zombie);
    l.alarm(id, a.owner, p.feet);
    let mut checked = false;
    for _ in 0..180 {
        let gap = p.feet[0] - mob(&l, id).at[0];
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        if gap < 1.5 {
            assert!((gap - 1.4954).abs() < 0.0002, "gap {gap}");
            assert!((p.feet[0] - mob(&l, id).at[0] - 1.3522).abs() < 0.0002);
            assert_eq!(a.vitals.health, 20);
            reload(&mut l);
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_actor(&mut w, &mut a, p.feet, false);
            assert_eq!(a.vitals.health, 17);
            assert!((p.feet[0] - mob(&l, id).at[0] - 1.1550).abs() < 0.0002);
            checked = true;
            break;
        }
    }
    assert!(checked);
    assert_eq!(w.loaded_count(), loaded);
}

#[test]
fn a_juvenile_waits_for_the_players_whole_footprint_at_the_loaded_edge() {
    let (mut l, mut w) = arena();
    let (a, mut p) = player(11, 31);
    p.feet[0] = 31.9;
    for x in 29..=31 {
        w.set(x, Y - 1, 0, Block::Stone);
    }
    let id = add(&mut l, Zombie, 30, 0);
    l.entities[0].body = Body::Young(Zombie);
    l.entities[0].at[0] = 30.6;
    let before = mob(&l, id).at;
    let loaded = w.loaded_count();
    l.alarm(id, a.owner, p.feet);
    for _ in 0..5 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert_eq!(w.loaded_count(), loaded);
    assert_eq!(mob(&l, id).at, before);
    reload(&mut l);
    w.set(32, Y - 1, 0, Block::Stone);
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(mob(&l, id).at[0] > before[0]);
}
