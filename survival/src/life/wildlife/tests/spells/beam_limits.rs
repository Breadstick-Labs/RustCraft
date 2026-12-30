use super::*;

fn line(l: &Life, id: u64) -> Option<Point> {
    l.visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
        .beam_line()
        .map(|(_, to)| to)
}

#[test]
fn both_guardians_open_outside_three_and_only_the_elder_keeps_a_close_lock() {
    for (kind, end, damage) in [(Guardian, 90, 6), (ElderGuardian, 70, 8)] {
        for d in [2.999, 3., 3.001, 16., 16.001] {
            for held in [false, true] {
                let (mut l, mut w) = arena();
                l.rules.difficulty = Difficulty::Normal;
                let id = add(&mut l, kind, 0, 0);
                let (mut a, mut p) = player(71, 6);
                let valid = d <= 16. && (d > 3. || (held && kind == ElderGuardian));
                for t in 1..=end {
                    if !held || t >= 30 {
                        p.feet[0] = 0.5 + d;
                    }
                    if t == 30 || t == end {
                        reload(&mut l);
                    }
                    l.tick_players(&mut w, [(&a, &p)]);
                    assert_eq!(
                        line(&l, id).is_some(),
                        t >= 10 && (valid || (held && t <= 30)),
                        "{kind:?} d={d} held={held} t={t}"
                    );
                    l.tick_actor(&mut w, &mut a, p.feet, false);
                    assert_eq!(
                        a.vitals.health,
                        if valid && t == end { 20 - damage } else { 20 }
                    );
                }
            }
        }
    }
}

#[test]
fn a_new_prey_needs_its_own_range_check_and_full_charge() {
    for (kind, end, damage) in [(Guardian, 90, 6), (ElderGuardian, 70, 8)] {
        for prey in [Squid, GlowSquid, Axolotl] {
            let (mut l, mut w) = arena();
            l.rules.difficulty = Difficulty::Normal;
            let id = add(&mut l, kind, 0, 0);
            l.entity(point(0, 8), Body::Creature(prey), prey.max_hp());
            let victim = l.entities.last().unwrap().id;
            let (mut a, mut p) = player(71, 6);
            for t in 1..=end + 30 {
                // Hold the prey at a known distance while its own AI runs.
                let mut at = point(0, 8);
                if t >= 15 {
                    at[2] = match t {
                        15..=19 => 4.5,
                        20..=30 => 3.5,
                        _ => 3.501,
                    };
                }
                if t == 20 {
                    p.feet = point(17, 0);
                }
                l.entities.iter_mut().find(|e| e.id == victim).unwrap().at = at;
                if t == 20 || t == 39 || t == end + 30 {
                    reload(&mut l);
                }
                l.tick_players(&mut w, [(&a, &p)]);
                let beam = line(&l, id);
                match t {
                    10..=20 => assert!(beam.unwrap()[0] > 6.),
                    40.. => assert!(beam.unwrap()[2] > 3.3),
                    _ => assert!(beam.is_none(), "{kind:?} against {prey:?} t={t}"),
                }
                l.tick_actor(&mut w, &mut a, p.feet, false);
                assert_eq!(a.vitals.health, 20);
                assert_eq!(
                    mob(&l, victim).health,
                    prey.max_hp() - if t == end + 30 { damage } else { 0 },
                    "{kind:?} against {prey:?} t={t}"
                );
            }
        }
    }
}

#[test]
fn only_stationary_guardians_reflect_a_close_melee_hit() {
    for kind in [Guardian, ElderGuardian] {
        for (difficulty, damage) in [
            (Difficulty::Easy, 2),
            (Difficulty::Normal, 2),
            (Difficulty::Hard, 3),
        ] {
            for swimming in [false, true] {
                let (mut l, mut w) = arena();
                l.rules.difficulty = difficulty;
                if swimming {
                    for x in -4..=4 {
                        for z in -4..=4 {
                            for y in Y..=Y + 3 {
                                w.set(x, y, z, Block::Water);
                            }
                        }
                    }
                }
                let id = add(&mut l, kind, 0, 0);
                let (mut a, p) = player(42, 2);
                l.tick_players(&mut w, [(&a, &p)]);
                assert_eq!(
                    mob(&l, id).at != point(0, 0),
                    swimming,
                    "{kind:?} {difficulty:?}"
                );
                assert_eq!(a.vitals.health, 20);
                assert!(l.attack(
                    &mut w,
                    Aim {
                        feet: p.feet,
                        ..aim(0.)
                    },
                    0,
                    &mut a,
                    0
                ));
                assert!(mob(&l, id).health < 20);
                assert_eq!(a.vitals.health, if swimming { 20 } else { 20 - damage });
            }
        }
    }
}

#[test]
fn guardian_range_checks_alternate_but_sight_and_identity_do_not() {
    for (kind, end, damage) in [(Guardian, 90, 6), (ElderGuardian, 70, 8)] {
        for delay in [0, 1] {
            for (distance, blocked, replaced) in [
                (2.999, false, false),
                (3., false, false),
                (3.001, false, false),
                (16., false, false),
                (16.001, false, false),
                (22., false, false),
                (22., true, false),
                (6., true, false),
                (6., false, true),
            ] {
                let (mut l, mut w) = arena();
                l.time = delay;
                l.rules.difficulty = Difficulty::Normal;
                let id = add(&mut l, kind, 0, 0);
                let (mut a, mut p) = player(71, 6);
                for _ in 1..end {
                    l.tick_players(&mut w, [(&a, &p)]);
                }
                assert_eq!(pose(&l, id), MobSignal::Draw(19));
                if blocked {
                    cover(&mut w, Block::Glass);
                }
                if replaced {
                    a.owner += 1;
                }
                p.feet[0] = 0.5 + distance;
                reload(&mut l);
                l.tick_players(&mut w, [(&a, &p)]);
                let finish = !blocked
                    && !replaced
                    && (delay == 0
                        || (distance <= 16. && (distance > 3. || kind == ElderGuardian)));
                assert_eq!(
                    pose(&l, id) == MobSignal::Strike(0),
                    finish,
                    "{kind:?} d={distance} delay={delay}"
                );
                if finish {
                    assert!((line(&l, id).unwrap()[0] - p.feet[0]).abs() < 0.15);
                }
                l.tick_actor(&mut w, &mut a, p.feet, false);
                assert_eq!(a.vitals.health, if finish { 20 - damage } else { 20 });
            }
        }
    }
}

#[test]
fn guardian_reacquisition_in_the_same_pass_can_redirect_either_way() {
    for (kind, end, damage) in [(Guardian, 90, 6), (ElderGuardian, 70, 8)] {
        for prey in [Squid, GlowSquid, Axolotl] {
            for player_first in [false, true] {
                // Same scan cadence, different deterministic search rolls.
                for (change, carry) in [(33, true), (35, false)] {
                    let (mut l, mut w) = arena();
                    l.rules.difficulty = Difficulty::Normal;
                    let id = add(&mut l, kind, 0, 0);
                    l.entity(point(0, 6), Body::Creature(prey), prey.max_hp());
                    let victim = l.entities.last().unwrap().id;
                    let (mut a, mut p) = player(71, 6);
                    let release = if carry { end } else { end + change - 1 };
                    for t in 1..=release {
                        let target_player = (t < change) == player_first;
                        p.feet = point(if target_player { 6 } else { 22 }, 0);
                        l.entities.iter_mut().find(|e| e.id == victim).unwrap().at =
                            if target_player {
                                point(-17, 0)
                            } else {
                                point(0, 6)
                            };
                        if t == change || t == change + 1 || t == release {
                            reload(&mut l);
                        }
                        l.tick_players(&mut w, [(&a, &p)]);
                        if t == change {
                            assert_eq!(line(&l, id).is_some(), carry);
                        }
                        if let Some(to) = line(&l, id) {
                            assert!(to[if target_player { 0 } else { 2 }] > 6.);
                        }
                        assert_eq!(pose(&l, id) == MobSignal::Strike(0), t == release);
                        l.tick_actor(&mut w, &mut a, p.feet, false);
                        assert_eq!(
                            a.vitals.health,
                            if t == release && target_player {
                                20 - damage
                            } else {
                                20
                            }
                        );
                        assert_eq!(
                            mob(&l, victim).health,
                            prey.max_hp()
                                - if t == release && !target_player {
                                    u16::from(damage)
                                } else {
                                    0
                                },
                            "{kind:?} {prey:?} player_first={player_first} change={change} t={t}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn guardian_replacement_requires_a_visible_departing_target_and_different_prey() {
    // The t33 draw would carry a charge from a retreating player to a squid.
    for reason in 0..4 {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Guardian, 0, 0);
        let (mut a, mut p) = player(71, 6);
        let (mut b, q) = player(72, 7);
        for _ in 1..33 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert!(line(&l, id).is_some());
        if reason != 3 {
            add(&mut l, Squid, 0, 6);
        }
        p.feet = point(22, 0);
        match reason {
            0 => cover(&mut w, Block::Glass),
            1 => p.feet = point(3, 0),
            2 => a.owner += 2,
            _ => {}
        }
        reload(&mut l);
        for _ in 33..=90 {
            l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            assert!(!matches!(pose(&l, id), MobSignal::Strike(_)));
            if l.time == 33 {
                assert!(line(&l, id).is_none());
            }
            l.tick_actor(&mut w, &mut b, q.feet, false);
            assert_eq!(b.vitals.health, 20);
        }
    }
}

#[test]
fn stationary_spines_answer_a_creature_blow_once_and_respect_armor() {
    for kind in [Guardian, ElderGuardian] {
        for (moving, armored) in [(false, false), (true, false), (false, true)] {
            let (mut l, w) = arena();
            let id = add(&mut l, kind, 0, 0);
            let wolf = add(&mut l, Wolf, 1, 0);
            let mut b = Brain::new(mob(&l, id).collision_body().unwrap(), l.time);
            if moving {
                b.plan = Plan::go(Goal::Swim, point(4, 0), 0.07);
            }
            l.brains.insert(id, b);
            if armored {
                l.environment.owner.insert(wolf, 17);
                l.alchemy.wolf_armor.insert(wolf, Stack::one(703));
            }
            let source = Mob::snapshot(mob(&l, wolf), &l.environment, true, l.time).unwrap();
            l.creature_strike(&w, id, source);
            assert!(mob(&l, id).health < 20);
            assert_eq!(
                mob(&l, wolf).health,
                if moving || armored { 20 } else { 18 }
            );
            if armored {
                assert_eq!(l.alchemy.wolf_armor[&wolf].damage(), 2);
            }
        }
    }
}

#[test]
fn a_displaced_elder_patrols_back_toward_its_saved_home_between_beams() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, ElderGuardian, 0, 0);
    let home = point(0, 0);
    let b = Brain::new(mob(&l, id).collision_body().unwrap(), l.time);
    l.brains.insert(id, b);
    l.entities[0].at = point(19, 0);
    for x in 16..=21 {
        w.set(x, Y, 0, Block::Water);
    }
    reload(&mut l);
    let (mut a, p) = player(17, 19);
    a.mode = crate::progress::Mode::Creative;
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.brains[&id].plan.destination, home);
    assert!(mob(&l, id).at[0] < 19.5);
}
