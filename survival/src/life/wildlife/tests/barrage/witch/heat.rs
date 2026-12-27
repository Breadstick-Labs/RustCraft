use super::*;

#[test]
fn a_witch_remembers_an_accepted_hot_floor_hit_for_forty_world_ticks() {
    let expected = Some((
        0,
        Formula::find(Kind::FireResistance, Grade::Base)
            .unwrap()
            .index(),
    ));
    // Each ID gets a Fire Resistance roll when observed at the indicated delay.
    // The delayed cases miss that roll on the first hit.
    for (id, gap) in [(1, 0), (5, 1), (34, 40), (9, 41)] {
        let (mut l, mut w) = arena();
        l.time = 9;
        l.next_id = id - 1;
        assert_eq!(caster(&mut l, Witch), id);
        w.set(0, Y - 1, 0, Block::MagmaBlock);
        l.tick(&mut w, &[point(6, 0)]);
        assert_eq!(mob(&l, id).health, 25);
        assert!(!l.burning.contains_key(&id));
        if gap > 0 {
            assert_eq!(l.brains[&id].drink, None);
            w.set(0, Y - 1, 0, Block::Stone);
            reload(&mut l);
            for _ in 1..gap {
                l.tick(&mut w, &[]);
            }
            reload(&mut l);
            l.tick(&mut w, &[point(6, 0)]);
        }
        assert_eq!(l.time, 10 + gap);
        assert_eq!(
            l.brains[&id].drink,
            if gap <= 40 { expected } else { None },
            "gap {gap}"
        );
    }
}

#[test]
fn a_later_blow_replaces_fire_but_a_miss_cannot() {
    let (base, mut w) = arena();
    for hit in [false, true] {
        let mut l = base.clone();
        l.time = 9;
        l.next_id = 4;
        let id = caster(&mut l, Witch);
        w.set(0, Y - 1, 0, Block::MagmaBlock);
        l.tick(&mut w, &[point(6, 0)]);
        w.set(0, Y - 1, 0, Block::Stone);
        let (mut actor, p) = player(99, 2);
        l.act(
            &mut w,
            &mut actor,
            Aim {
                feet: p.feet,
                direction: [if hit { -1. } else { 1. }, 0., 0.],
                slot: 0,
                hit: None,
                can_place: false,
            },
            true,
            Some(Command::Attack),
        );
        assert_eq!(mob(&l, id).health, if hit { 24 } else { 25 });
        reload(&mut l);
        l.tick(&mut w, &[point(6, 0)]);
        assert_eq!(l.brains[&id].drink.is_some(), !hit);
    }
}

#[test]
fn a_bolt_igniting_a_witch_records_only_the_burn_pulse_as_fire() {
    let (mut l, mut w) = arena();
    l.time = 18;
    let id = caster(&mut l, Witch);
    l.environment.lightning = Some(crate::environment::Lightning {
        at: [0, Y, 0],
        tick: 19,
    });
    l.tick(&mut w, &[point(6, 0)]);
    assert_eq!(mob(&l, id).health, 21);
    assert!(l.burning.contains_key(&id));
    assert!(!l.alchemy.recent_fire(id, l.time));
    reload(&mut l);
    l.tick(&mut w, &[point(6, 0)]);
    assert_eq!(mob(&l, id).health, 20);
    assert!(l.alchemy.recent_fire(id, l.time));
}

#[test]
fn a_hot_cube_and_small_fireball_count_only_if_the_witch_is_hurt() {
    for cube in [true, false] {
        for immune in [true, false] {
            let (mut l, mut w) = arena();
            l.time = 9;
            let id = caster(&mut l, Witch);
            if immune {
                l.alchemy.absorb(
                    id,
                    crate::alchemy::Dose {
                        effect: Effect::FireResistance,
                        ticks: 200,
                        amplifier: 0,
                        splash: false,
                    },
                    true,
                );
            }
            if cube {
                caster(&mut l, SulfurCube);
                assert!(l.give_block(1, Stack::one(4230)));
            } else {
                let source = add(&mut l, Blaze, -3, 0);
                l.resolve_actions(
                    &mut w,
                    vec![Action::Shot(
                        above(point(-3, 0), 1.),
                        [5., 0., 0.],
                        ShotKind::SmallFireball,
                        source,
                    )],
                );
            }
            reload(&mut l);
            l.tick(&mut w, &[point(6, 0)]);
            assert_eq!(
                mob(&l, id).health,
                if immune {
                    26
                } else if cube {
                    25
                } else {
                    21
                },
                "cube={cube}"
            );
            assert_eq!(l.alchemy.recent_fire(id, l.time), !immune);
        }
    }
}

#[test]
fn a_witch_ignores_future_fire_history_after_reload() {
    let (base, mut w) = arena();
    let expected = Formula::find(Kind::FireResistance, Grade::Base)
        .unwrap()
        .index();
    for (hit, hot) in [
        (8, false),
        (9, false),
        (10, false),
        (11, false),
        (u64::MAX, false),
        (10, true),
    ] {
        let mut l = base.clone();
        l.time = 9;
        let id = caster(&mut l, Witch);
        l.alchemy.record_injury(&l.entities[0], Some(hit));
        reload(&mut l);
        if hot {
            w.set(0, Y - 1, 0, Block::MagmaBlock);
        }
        l.tick(&mut w, &[point(6, 0)]);
        reload(&mut l);
        assert_eq!(l.time, 10);
        assert_eq!(mob(&l, id).health, if hot { 25 } else { 26 });
        let valid = hit <= 9 || hot;
        assert_eq!(
            l.brains[&id].drink,
            valid.then_some((0, expected)),
            "hit={hit} hot={hot}"
        );
        assert_eq!(l.alchemy.recent_fire(id, l.time), valid);
    }
}
