use super::*;
use Creature::{Camel, CamelHusk};

fn use_item(l: &mut Life, w: &mut World, a: &mut Explorer, item: u16) -> Option<Point> {
    a.pack.items.belt[0] = (item != 0).then(|| Stack::one(item));
    l.act(w, a, aim(FEET, PLACE), false, Some(Command::Use))
        .teleport
}

fn pair() -> (Explorer, Explorer) {
    let mut a = Explorer::default();
    let mut b = Explorer::default();
    a.owner = 61;
    b.owner = 67;
    (a, b)
}

#[test]
fn two_tame_seats_before_and_after_saddling_with_only_one_driver() {
    for k in [Camel, CamelHusk] {
        for saddle in [false, true] {
            let (mut l, mut w, mut c) = yard();
            let (mut a, mut b) = pair();
            l.entity(PLACE, Body::Creature(k), 32);
            let id = l.entities[0].id;
            let look = l.horse_view(FEET, &l.resident_views(), &a, [&b]);
            assert!(
                look.animal(id)
                    .is_some_and(|m| m.tame && m.max_health == 32)
            );
            if saddle {
                assert_eq!(use_item(&mut l, &mut w, &mut a, 329), None);
                assert!(a.pack.items.belt[0].is_none());
            }
            assert_eq!(use_item(&mut l, &mut w, &mut a, 0), Some([0.5, 110.4, 0.]));
            assert_eq!(
                use_item(&mut l, &mut w, &mut b, 0),
                Some([0.5, 110.4, -1.2])
            );
            assert_eq!(use_item(&mut l, &mut w, &mut c, 0), None);
            assert_eq!(c.mount, None);
            assert!(l.valid_horses());
            let (mut l, mut a) = checkpoint(&l, &a);
            assert!(l.valid_horses());
            let mut p = Player::new(25);
            p.yaw = 0.;
            let mut q = Player::new(25);
            q.yaw = std::f32::consts::PI;
            // A bareback mount can still wander. Its path must be the same
            // with contradictory inputs and without any steering samples.
            let (mut idle, _) = checkpoint(&l, &a);
            let (_, mut quiet, _) = yard();
            for _ in 0..10 {
                l.control_horse(&a, &p, Some(([0., 1.], false)));
                l.control_horse(&b, &q, Some(([0., 1.], true)));
                l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
                idle.tick_players(&mut quiet, [(&b, &q), (&a, &p)]);
                idle.follow_horse(id, b.owner).unwrap();
                idle.follow_horse(id, a.owner).unwrap();
                l.follow_horse(id, b.owner).unwrap();
                l.follow_horse(id, a.owner).unwrap();
            }
            let at = entity(&l, id).at;
            if saddle {
                assert!(at[2] < PLACE[2] - 1.);
            } else {
                assert_eq!(at, entity(&idle, id).at);
            }
            assert_eq!(l.horses[&id].charged(), 0);
            let front = l.follow_horse(id, a.owner).unwrap();
            assert!(
                l.act(
                    &mut w,
                    &mut a,
                    aim(front, at),
                    false,
                    Some(Command::Dismount)
                )
                .teleport
                .is_some()
            );
            assert_eq!(a.mount, None);
            assert_eq!(l.follow_horse(id, b.owner).unwrap(), front);
            assert!(l.valid_horses());
        }
    }
}

#[test]
fn saddle_does_not_steal_the_cactus_or_foot_or_equip_a_calf() {
    for (k, meal) in [(Camel, 81), (CamelHusk, 586)] {
        let (mut l, mut w, mut a) = yard();
        l.entity(PLACE, Body::Creature(k), 28);
        use_item(&mut l, &mut w, &mut a, meal);
        assert_eq!(l.entities[0].health, 30);
        assert!(a.pack.items.belt[0].is_none());
        assert!(a.mount.is_none());
        use_item(&mut l, &mut w, &mut a, if meal == 81 { 586 } else { 81 });
        assert_eq!(l.entities[0].health, 30);
        assert!(a.pack.items.belt[0].is_some());
    }
    let (mut l, mut w, mut a) = yard();
    l.entity(PLACE, Body::Young(Camel), 32);
    use_item(&mut l, &mut w, &mut a, 329);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(329)));
    use_item(&mut l, &mut w, &mut a, 0);
    assert_eq!(a.mount, None);
    assert!(l.horses.is_empty());
}

#[test]
fn full_charge_distance_arc_and_cooldown_match_for_both_camels() {
    for k in [Camel, CamelHusk] {
        let (mut l, mut w, mut a) = yard();
        l.entity(PLACE, Body::Creature(k), 32);
        let id = l.entities[0].id;
        use_item(&mut l, &mut w, &mut a, 329);
        let mut p = Player::new(25);
        p.yaw = 0.;
        p.relocate(use_item(&mut l, &mut w, &mut a, 0).unwrap());
        let mut peak = 0f32;
        for t in -10..55 {
            l.control_horse(&a, &p, Some(([0.; 2], t < 0 || (32..45).contains(&t))));
            l.tick_players(&mut w, [(&a, &p)]);
            p.relocate(l.follow_horse(id, a.owner).unwrap());
            let at = entity(&l, id).at;
            peak = peak.max(at[1] - PLACE[1]);
            if t == 0 {
                assert!((at[2] + 2.5).abs() < 0.0001);
            }
            if t == 4 {
                (l, a) = checkpoint(&l, &a);
                assert!(l.valid_horses());
            }
        }
        let at = entity(&l, id).at;
        assert!((PLACE[2] - at[2] - 11.76892).abs() < 0.002, "{k:?} {at:?}");
        assert_eq!(PLACE[1], at[1]);
        assert!((peak - 2.36733).abs() < 0.001, "{k:?} {peak}");
    }
}

#[test]
fn a_blocked_rear_never_boards_and_two_riders_cannot_dash_through_stone() {
    let (mut l, mut w, _) = yard();
    let (mut a, mut b) = pair();
    l.entity(PLACE, Body::Creature(Camel), 32);
    let id = l.entities[0].id;
    use_item(&mut l, &mut w, &mut a, 329);
    w.set(0, 112, -2, Block::Stone);
    use_item(&mut l, &mut w, &mut a, 0).unwrap();
    assert_eq!(use_item(&mut l, &mut w, &mut b, 0), None);
    assert_eq!(b.mount, None);
    w.set(0, 112, -2, Block::Air);
    use_item(&mut l, &mut w, &mut b, 0).unwrap();
    for y in 109..117 {
        w.set(0, y, -4, Block::Stone);
    }
    let mut p = Player::new(25);
    p.yaw = 0.;
    for t in 0..25 {
        l.control_horse(&a, &p, Some(([0.; 2], t < 10)));
        l.tick_players(&mut w, [(&a, &p), (&b, &p)]);
        for owner in [a.owner, b.owner] {
            let seat = l.follow_horse(id, owner).unwrap();
            assert!(seat[2] >= -2.7);
        }
        let at = entity(&l, id).at;
        assert!(
            at[2] >= -3. + Camel.species().adult[0] / 2. - 0.0001,
            "{at:?}"
        );
    }
    assert!(entity(&l, id).at[2] < -2.);
}

#[test]
fn the_fifty_fifth_tick_can_charge_again_and_sprint_follows_recovery() {
    for sprint in [false, true] {
        let (mut l, mut w, mut a) = yard();
        l.entity(PLACE, Body::Creature(Camel), 32);
        let id = l.entities[0].id;
        use_item(&mut l, &mut w, &mut a, 329);
        use_item(&mut l, &mut w, &mut a, 0).unwrap();
        let mut at = PLACE;
        let mut p = Player::new(25);
        p.yaw = 0.;
        for t in 0..30 {
            l.time = t;
            l.control_mount(&a, &p, Some(([0., 1.], false)), sprint);
            let before = at[2];
            l.horses
                .get_mut(&id)
                .unwrap()
                .drive(Camel, &mut w, &mut at, t, 0, 1.);
            if t > 20 {
                let speed = (before - at[2]) * 20.;
                assert!(
                    (speed - if sprint { 8.203 } else { 3.885 }).abs() < 0.002,
                    "{speed}"
                );
            }
        }
        at = PLACE;
        let h = l.horses.get_mut(&id).unwrap();
        for t in 30..=96 {
            h.control(
                a.owner,
                t,
                0.,
                Some(([0.; 2], t < 40 || (86..94).contains(&t) || t == 95)),
            );
            assert_eq!(
                h.drive(Camel, &mut w, &mut at, t, 0, 1.),
                RideStep::Moving {
                    jumped: t == 40 || t == 96,
                    fall: 0
                },
                "at {t}"
            );
        }
    }
}

#[test]
fn both_archers_spare_each_other_and_their_mount_but_strangers_can_hit() {
    for k in [Camel, CamelHusk] {
        let (mut l, mut w, _) = yard();
        let (mut a, mut b) = pair();
        l.rules.pvp = true;
        l.entity(PLACE, Body::Creature(k), 32);
        let id = l.entities[0].id;
        use_item(&mut l, &mut w, &mut a, 329);
        let front = use_item(&mut l, &mut w, &mut a, 0).unwrap();
        let back = use_item(&mut l, &mut w, &mut b, 0).unwrap();
        for owner in [a.owner, b.owner, 73] {
            l.launch_projectile([0.5, 111.7, 0.7], [0., 0., -2.9], 262, Some(owner));
            let hits = l.hit_arrows(
                &mut w,
                &[(a.owner, front), (b.owner, back), (77, [0.5, 110.4, -2.])],
            );
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].0, if owner == 73 { a.owner } else { 77 });
            l.launch_projectile([0.5, 110., 1.5], [0., 0., -1.6], 262, Some(owner));
            for _ in 0..5 {
                l.time += 1;
                l.step_machines(&mut w, &[FEET]);
            }
            assert_eq!(entity(&l, id).health == 32, owner != 73);
        }
        l.entities.iter_mut().find(|e| e.id == id).unwrap().health = 0;
        let p = Player::new(25);
        l.tick_players(&mut w, [(&a, &p), (&b, &p)]);
        assert_eq!(drops(&l, Stack::one(329)), 1);
        for owner in [a.owner, b.owner] {
            assert_eq!(l.follow_horse(id, owner), None);
        }
    }
}

#[test]
fn malformed_passenger_records_never_claim_two_seats() {
    let (mut l, mut w, _) = yard();
    let (mut a, mut b) = pair();
    l.entity(PLACE, Body::Creature(Camel), 32);
    let id = l.entities[0].id;
    use_item(&mut l, &mut w, &mut a, 0).unwrap();
    use_item(&mut l, &mut w, &mut b, 0).unwrap();
    let mut saved = serde_json::to_value(&l).unwrap();
    let n = id.to_string();
    saved["horses"][&n]["rear"]["owner"] = a.owner.into();
    assert!(serde_json::from_value::<Life>(saved).is_err());
    l.horses.get_mut(&id).unwrap().rear.as_mut().unwrap().last += 1;
    assert!(!l.valid_horses());
    l.horses.get_mut(&id).unwrap().rear.as_mut().unwrap().last -= 1;
    l.entity([0.5, 109., -6.], Body::Creature(CamelHusk), 32);
    let second = l.entities.last().unwrap().id;
    let mut extra = Horse::stock(CamelHusk, second);
    assert!(extra.board(CamelHusk, b.owner, l.time, false, 1));
    l.horses.insert(second, extra);
    assert!(!l.valid_horses());
    assert!(serde_json::from_slice::<Life>(&serde_json::to_vec(&l).unwrap()).is_err());
}

#[test]
fn a_rough_landing_reaches_each_seat_once_in_either_order() {
    for reverse in [false, true] {
        let (mut l, mut w, _) = yard();
        let (mut a, mut b) = pair();
        l.entity(PLACE, Body::Creature(Camel), 32);
        let id = l.entities[0].id;
        use_item(&mut l, &mut w, &mut a, 329);
        use_item(&mut l, &mut w, &mut a, 0).unwrap();
        use_item(&mut l, &mut w, &mut b, 0).unwrap();
        l.entities[0].at[1] += 12.;
        let mut p = Player::new(25);
        p.relocate(l.follow_horse(id, a.owner).unwrap());
        let mut q = Player::new(25);
        q.relocate(l.follow_horse(id, b.owner).unwrap());
        for _ in 0..32 {
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            p.relocate(l.follow_horse(id, a.owner).unwrap());
            q.relocate(l.follow_horse(id, b.owner).unwrap());
            let order = if reverse {
                [&mut b, &mut a]
            } else {
                [&mut a, &mut b]
            };
            for rider in order {
                l.rider_landing(rider);
            }
            if entity(&l, id).at[1] == PLACE[1] {
                break;
            }
        }
        for rider in [&mut a, &mut b] {
            assert_eq!(rider.pending_fall, 9);
            assert_eq!(rider.journal.jumps, 0);
            rider.pending_fall = 0;
            l.rider_landing(rider);
            assert_eq!(rider.pending_fall, 0);
        }
    }
}
