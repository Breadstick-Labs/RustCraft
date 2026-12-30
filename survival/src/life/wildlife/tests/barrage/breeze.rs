use super::*;

#[test]
fn breeze_reverses_player_and_dispenser_throws_before_spending_the_payload() {
    let slow = Formula::find(Kind::Slowness, Grade::Base).unwrap();
    for (item, payload) in [
        (332, None),
        (344, None),
        (368, None),
        (332, Some(Stack::one(crate::alchemy::ICE_BALL))),
        (373, Some(slow.stack(Delivery::Splash))),
        (373, Some(slow.stack(Delivery::Lingering))),
        (262, Some(slow.stack(Delivery::Tipped))),
    ] {
        for owner in [Some(17), None] {
            let (mut l, mut w) = arena();
            let breeze = add(&mut l, Breeze, 4, 0);
            let (a, p) = player(17, -1);
            let shot = l.launch_projectile(above(point(0, 0), 1.2), [5., 0., 0.], item, owner);
            if let Some(s) = payload {
                l.alchemy.payloads.insert(shot, s);
            }
            l.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(mob(&l, breeze).health, 20);
            assert!(l.impacts.is_empty(), "{item} {payload:?}");
            reload(&mut l);
            assert_eq!(
                l.arrow_flights.get(&shot).and_then(|f| f.bounced),
                Some(breeze),
                "{item} {payload:?} {owner:?}"
            );
            assert_eq!(l.throwers.get(&shot).copied(), owner);
            assert_eq!(l.alchemy.payloads.get(&shot).copied(), payload);
            let Body::Thrown { velocity, .. } = mob(&l, shot).body else {
                panic!()
            };
            let expected = if payload.is_some() { -2.475 } else { -2.5 };
            assert!((velocity[0] - expected).abs() < 1e-4, "{item} {velocity:?}");
            assert!((3.5..4.5).contains(&mob(&l, shot).at[0]));
            w.set(2, Y + 1, 0, Block::Stone);
            l.tick_players(&mut w, [(&a, &p)]);
            let hit = l.impacts.iter().find(|i| i.projectile == shot).unwrap();
            assert_eq!(hit.owner, owner);
            assert!(hit.at[0] >= 3. && hit.at[0] < 3.1, "{item} {hit:?}");
            assert!(!l.entities.iter().any(|e| e.id == shot));
            l.tick_players(&mut w, [(&a, &p)]);
            assert!(l.impacts.is_empty());
        }
    }
}

#[test]
fn a_breeze_cannot_return_a_ball_through_cover_or_an_intervening_body() {
    for cover in [true, false] {
        let (mut l, mut w) = arena();
        let breeze = add(&mut l, Breeze, 4, 0);
        let (a, p) = player(17, 0);
        if cover {
            w.set(2, Y + 1, 0, Block::Stone);
        } else {
            add(&mut l, Cow, 2, 0);
        }
        let shot = l.cast_ice(
            above(point(0, 0), 1.2),
            [1., 0., 0.],
            [0.; 3],
            Some(a.owner),
        );
        l.entities.iter_mut().find(|e| e.id == shot).unwrap().body = Body::Thrown {
            velocity: [5., 0., 0.],
            item: 332,
        };
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(mob(&l, breeze).health, 20);
        assert!(
            l.impacts
                .iter()
                .any(|i| i.projectile == shot && i.at[0] < 3.)
        );
        assert!(!l.arrow_flights.contains_key(&shot));
    }
}

#[test]
fn breeze_returns_the_golems_snowball_but_takes_a_direct_wind_hit() {
    for wind in [true, false] {
        let (mut l, mut w) = arena();
        let kind = if wind { Breeze } else { SnowGolem };
        let source = caster(&mut l, kind);
        let target = add(&mut l, Breeze, 4, 0);
        let at = above(point(0, 0), 1.2);
        let v = [5., 0., 0.];
        let action = if wind {
            Action::Shot(at, v, ShotKind::WindCharge, source)
        } else {
            Action::Missile(at, v, false, source)
        };
        l.resolve_actions(&mut w, vec![action]);
        let shot = l.next_id;
        ticks(&mut l, &mut w, point(-6, 0), 1);
        assert_eq!(mob(&l, target).health, 20 - u16::from(wind));
        if wind {
            assert!(!l.arrow_flights.contains_key(&shot));
            assert!(!l.entities.iter().any(|e| e.id == shot));
        } else {
            reload(&mut l);
            let f = l.arrow_flights[&shot];
            assert_eq!(f.source, Some((source, kind)));
            assert_eq!(f.bounced, Some(target));
            assert!((mob(&l, shot).projectile_sample().unwrap().0[0] + 2.475).abs() < 1e-4);
            ticks(&mut l, &mut w, point(-6, 0), 2);
            assert!(!l.arrow_flights.contains_key(&shot));
            assert_eq!(mob(&l, source).health, kind.max_hp());
        }
    }
}

#[test]
fn expired_throws_cannot_touch_a_breeze_on_the_first_active_tick_after_reload() {
    let slow = Formula::find(Kind::Slowness, Grade::Base).unwrap();
    for (item, payload) in [
        (332, Some(Stack::one(crate::alchemy::ICE_BALL))),
        (332, None),
        (344, None),
        (368, None),
        (373, Some(slow.stack(Delivery::Splash))),
        (262, Some(slow.stack(Delivery::Tipped))),
    ] {
        for age in [119, 120, 133] {
            let (mut l, mut w) = arena();
            let breeze = add(&mut l, Breeze, 4, 0);
            let (a, p) = player(17, -1);
            let shot =
                l.launch_projectile(above(point(0, 0), 1.2), [5., 0., 0.], item, Some(a.owner));
            if let Some(s) = payload {
                l.alchemy.payloads.insert(shot, s);
            }
            ticks(&mut l, &mut w, point(205, 0), age);
            assert_eq!(mob(&l, shot).age, age as u32);
            reload(&mut l);
            l.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(mob(&l, breeze).health, 20, "{item} {age}");
            assert!(l.impacts.is_empty(), "{item} {age}");
            if age == 119 {
                assert_eq!(l.arrow_flights[&shot].bounced, Some(breeze));
                assert_eq!(l.alchemy.payloads.get(&shot).copied(), payload);
                l.tick_players(&mut w, [(&a, &p)]);
                assert!(l.impacts.is_empty());
            }
            assert!(!l.entities.iter().any(|e| e.id == shot));
            assert!(!l.alchemy.payloads.contains_key(&shot));
            assert!(!l.throwers.contains_key(&shot));
            assert!(!l.arrow_flights.contains_key(&shot));
            assert!(!l.arrow_starts.contains_key(&shot));
            reload(&mut l);
        }
    }
}

#[test]
fn only_a_returned_breeze_bolt_counts_as_blowback() {
    for returned in [true, false] {
        let (mut l, mut w) = arena();
        let target = add(&mut l, Breeze, 4, 0);
        l.entities
            .iter_mut()
            .find(|e| e.id == target)
            .unwrap()
            .health = 1;
        let at = above(point(0, 0), 1.2);
        let v = [5., 0., 0.];
        if returned {
            l.resolve_actions(
                &mut w,
                vec![Action::Shot(at, v, ShotKind::WindCharge, target)],
            );
            l.arrow_flights.get_mut(&l.next_id).unwrap().deflected = Some(41);
        } else {
            let id = l.cast_wind(at, [1., 0., 0.], Some(41));
            l.entities.iter_mut().find(|e| e.id == id).unwrap().body = Body::Shot {
                kind: ShotKind::WindCharge,
                velocity: v,
            };
        }
        reload(&mut l);
        let (mut a, p) = player(41, -6);
        l.tick_players(&mut w, [(&a, &p)]);
        l.record_progress(&mut a, p.feet);
        assert!(
            a.journal.has(crate::progress::Goal::Enemy),
            "returned {returned}"
        );
        assert_eq!(a.journal.has(crate::progress::Goal::Blowback), returned);
        a.gear.assert_xp(if returned { 40 } else { 0 });
    }
}
