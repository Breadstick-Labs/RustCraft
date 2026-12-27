use super::*;

mod heat;

#[test]
fn a_thrower_is_safe_from_its_own_instant_damage_but_not_other_effects() {
    let (base, mut w) = arena();
    for kind in [Kind::Harming, Kind::Poison, Kind::Slowness] {
        let mut l = base.clone();
        let id = caster(&mut l, Witch);
        let other = caster(&mut l, Witch);
        let spider = caster(&mut l, Spider);
        l.entity(point(0, 0), Body::Creature(Zombie), 10);
        let undead = l.next_id;
        let bottle = Formula::find(
            kind,
            if kind == Kind::Harming {
                Grade::Strong
            } else {
                Grade::Base
            },
        )
        .unwrap()
        .stack(Delivery::Splash);
        l.resolve_actions(
            &mut w,
            vec![Action::Potion(
                above(point(0, 0), 1.),
                [0., -2., 0.],
                bottle,
                id,
            )],
        );
        let shot = l.next_id;
        reload(&mut l);
        l.tick(&mut w, &[point(5, 0)]);
        assert!(!l.arrow_flights.contains_key(&shot));
        assert!(!l.alchemy.payloads.contains_key(&shot));
        assert_eq!(l.impacts.iter().filter(|hit| hit.item == 373).count(), 1);
        match kind {
            Kind::Harming => {
                assert_eq!(mob(&l, id).health, 26);
                assert_eq!(mob(&l, other).health, 25);
                assert_eq!(mob(&l, spider).health, 4);
                assert_eq!(mob(&l, undead).health, 18);
            }
            Kind::Poison => {
                for who in [id, other] {
                    assert!(l.alchemy.active(who, Effect::Poison).is_some());
                }
                for who in [spider, undead] {
                    assert!(l.alchemy.active(who, Effect::Poison).is_none());
                }
            }
            _ => {
                for who in [id, other, spider, undead] {
                    assert!(l.alchemy.active(who, Effect::Slowness).is_some());
                }
            }
        }
    }
}

#[test]
fn a_saved_bottle_keeps_its_source_after_the_shooter_dies_in_flight() {
    let (base, mut w) = arena();
    for gone in [false, true] {
        let mut l = base.clone();
        let id = caster(&mut l, Witch);
        l.entity(point(4, 0), Body::Creature(Witch), 26);
        let other = l.next_id;
        let bottle = Formula::find(Kind::Harming, Grade::Strong)
            .unwrap()
            .stack(Delivery::Splash);
        l.resolve_actions(
            &mut w,
            vec![Action::Potion(
                above(point(0, 0), 1.2),
                [2.5, 0., 0.],
                bottle,
                id,
            )],
        );
        let shot = l.next_id;
        if gone {
            l.entities[0].health = 0;
        }
        l.tick(&mut w, &[point(9, 0)]);
        assert!(l.impacts.is_empty());
        assert_eq!(l.entities.iter().any(|e| e.id == id && e.health > 0), !gone);
        reload(&mut l);
        assert_eq!(l.arrow_flights[&shot].source, Some((id, Witch)));
        assert_eq!(l.alchemy.payloads[&shot], bottle);
        l.tick(&mut w, &[point(9, 0)]);
        let hit = l.impacts.iter().find(|hit| hit.projectile == shot).unwrap();
        assert_eq!((hit.owner, hit.item), (None, 373));
        assert!(!l.arrow_flights.contains_key(&shot));
        assert_eq!(mob(&l, other).health, 25);
        assert!(l.alchemy.player_hits.is_empty());
        reload(&mut l);
        l.tick(&mut w, &[point(9, 0)]);
        assert!(l.impacts.is_empty());
        assert_eq!(mob(&l, other).health, 25);
    }
}

fn ready(w: &mut World, mut l: Life, skip: u64) -> Life {
    l.next_id = skip;
    let id = caster(&mut l, Witch);
    let (a, p) = player(17, 6);
    for _ in 0..60 {
        l.tick_players(w, [(&a, &p)]);
    }
    reload(&mut l);
    assert_eq!(mob(&l, id).at, point(0, 0));
    assert!(l.alchemy.payloads.is_empty());
    l
}

fn release(w: &mut World, l: &Life, p: Observer) -> (Kind, Point) {
    let mut l = l.clone();
    l.step_world(w, &[p.feet], &[p]);
    assert_eq!(l.time, 61);
    assert_eq!(l.alchemy.payloads.len(), 1);
    let (&shot, &stack) = l.alchemy.payloads.first_key_value().unwrap();
    let (formula, form) = Formula::read(stack).unwrap();
    assert_eq!(form, Delivery::Splash);
    let (v, _) = mob(&l, shot).projectile_sample().unwrap();
    (formula.kind(), v)
}

fn target(distance: f32, height: f32, hp: u8) -> Observer {
    let (mut a, mut p) = player(17, 0);
    a.vitals.health = hp;
    p.feet[0] += distance;
    p.feet[1] += height;
    Observer::new(&a, &p)
}

#[test]
fn the_witch_weakness_roll_includes_exactly_three_horizontal_blocks() {
    let (base, mut w) = arena();
    // The first caster rolls Weakness at t61, the second does not.
    let hit = ready(&mut w, base.clone(), 0);
    let miss = ready(&mut w, base, 1);
    for y in [0., 2.] {
        for (x, expected) in [
            (2.999, Kind::Weakness),
            (3., Kind::Weakness),
            (3.001, Kind::Harming),
        ] {
            let p = target(x, y, 7);
            assert_eq!(release(&mut w, &hit, p).0, expected, "x={x} y={y}");
            assert_eq!(release(&mut w, &miss, p).0, Kind::Harming);
            assert_eq!(
                release(&mut w, &hit, Observer { weak: true, ..p }).0,
                Kind::Harming
            );
            assert_eq!(
                release(&mut w, &hit, Observer { health: 8, ..p }).0,
                Kind::Poison
            );
            assert_eq!(
                release(
                    &mut w,
                    &hit,
                    Observer {
                        health: 8,
                        poisoned: true,
                        ..p
                    }
                )
                .0,
                expected
            );
        }
    }
}

#[test]
fn slowness_starts_at_eight_horizontal_blocks_and_respects_existing_effects() {
    let (base, mut w) = arena();
    let l = ready(&mut w, base, 0);
    for y in [0., 2.] {
        for (x, expected) in [
            (7.999, Kind::Poison),
            (8., Kind::Slowness),
            (8.001, Kind::Slowness),
        ] {
            let p = target(x, y, 8);
            assert_eq!(release(&mut w, &l, p).0, expected, "x={x} y={y}");
            assert_eq!(
                release(&mut w, &l, Observer { slow: true, ..p }).0,
                Kind::Poison
            );
            assert_eq!(
                release(
                    &mut w,
                    &l,
                    Observer {
                        slow: true,
                        poisoned: true,
                        ..p
                    }
                )
                .0,
                Kind::Harming
            );
        }
    }
}

#[test]
fn the_throw_and_choice_follow_the_same_horizontal_motion() {
    let (base, mut w) = arena();
    let l = ready(&mut w, base, 0);
    for (x, hp, dx, expected) in [
        (3., 7, 0.25, Kind::Harming),
        (3., 7, -0.25, Kind::Weakness),
        (8., 8, -0.25, Kind::Poison),
        (8., 8, 0.25, Kind::Slowness),
    ] {
        let p = Observer {
            motion: [dx, 1., 0.],
            ..target(x, 1., hp)
        };
        let shot = release(&mut w, &l, p);
        assert_eq!(shot.0, expected);
        assert_eq!(shot, release(&mut w, &l, target(x + dx, 1., hp)));
    }
    let p = Observer {
        motion: [0., 0., 0.25],
        ..target(3., 0., 7)
    };
    let shot = release(&mut w, &l, p);
    assert_eq!(shot.0, Kind::Harming);
    let mut ahead = target(3., 0., 7);
    ahead.feet[2] += 0.25;
    ahead.eye[2] += 0.25;
    assert_eq!(shot, release(&mut w, &l, ahead));
}

#[test]
fn a_witch_slows_close_throws_at_two_blocks_even_against_a_player() {
    let (base, mut w) = arena();
    let l = ready(&mut w, base, 0);
    for (x, dx, close) in [
        (1.999, 0., true),
        (2., 0., true),
        (2.001, 0., false),
        (2., 0.25, false),
        (2.25, -0.25, true),
    ] {
        let p = Observer {
            motion: [dx, 0., 0.],
            ..target(x, 1., 8)
        };
        let (kind, v) = release(&mut w, &l, p);
        assert_eq!(kind, Kind::Poison);
        assert_eq!(dist(v, [0.; 3]).sqrt() < 0.57, close, "{x}+{dx}");
    }
}

#[test]
fn natural_witches_require_darkness_and_can_despawn_after_reload() {
    let (mut l, mut w) = arena();
    let pos = [0, Y, 0];
    assert!(l.natural_position(Witch, &mut w, pos, 7).is_none());
    l.rules.spawn_monsters = true;
    l.set_world_time(6_000);
    assert!(l.natural_position(Witch, &mut w, pos, 7).is_none());
    l.set_world_time(15_000);
    let feet = l.natural_position(Witch, &mut w, pos, 7).unwrap();
    l.admit_natural(&w, feet, Witch, 7);
    let id = l.next_id;
    reload(&mut l);
    assert!(l.wild_since.contains_key(&id));
    assert_eq!(mob(&l, id).health, 26);
    assert!(matches!(mob(&l, id).body, Body::Creature(Witch)));
    l.retire_wildlife(&w, &[Observer::at(point(129, 0))]);
    assert!(l.entities.is_empty());
    assert!(!l.wild_since.contains_key(&id));
}

#[test]
fn witch_bottles_gain_the_same_splash_margin_as_player_bottles() {
    let (base, mut w) = arena();
    for (age, expected) in [(0, 1091), (2, 1114), (7, 1226), (50, 1226)] {
        let mut l = base.clone();
        l.entity(point(2, 0), Body::Creature(Witch), 26);
        let id = l.next_id;
        let bottle = Formula::find(Kind::Slowness, Grade::Base)
            .unwrap()
            .stack(Delivery::Splash);
        l.resolve_actions(
            &mut w,
            vec![Action::Potion(
                above(point(0, 0), 0.05),
                [0., -0.2, 0.],
                bottle,
                id,
            )],
        );
        let shot = l.next_id;
        l.entities.last_mut().unwrap().age = age;
        reload(&mut l);
        l.tick(&mut w, &[point(5, 0)]);
        let hit = l.impacts.iter().find(|h| h.projectile == shot).unwrap();
        assert_eq!(hit.at, point(0, 0));
        let effect = l.alchemy.active(id, Effect::Slowness).unwrap();
        assert_eq!(effect.ticks, expected - 1, "age={age}");
        assert!(!l.arrow_flights.contains_key(&shot));
    }
}
