use super::*;
use crate::alchemy::Effect;
use Creature::*;

fn reload(life: &mut Life) {
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

fn released(life: &Life) -> bool {
    life.entities
        .iter()
        .any(|e| e.age == 0 && matches!(e.body, Body::Missile { arrow: true, .. }))
}

#[test]
fn draw_and_recovery_survive_reload_and_follow_difficulty() {
    for (kind, difficulty, interval) in [
        (Skeleton, Difficulty::Easy, 60),
        (Skeleton, Difficulty::Normal, 60),
        (Skeleton, Difficulty::Hard, 40),
        (Stray, Difficulty::Normal, 60),
        (Bogged, Difficulty::Normal, 90),
        (Bogged, Difficulty::Hard, 70),
        (Parched, Difficulty::Normal, 90),
        (Parched, Difficulty::Hard, 70),
    ] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = difficulty;
        let id = add(&mut l, kind, 0, 0);
        let target = above(point(10, 0), 2.);
        for t in 1..=21 + interval {
            l.tick(&mut w, &[target]);
            if matches!(t, 12 | 24 | 39) {
                reload(&mut l);
            }
            let view = l.visible(target).into_iter().find(|e| e.id == id).unwrap();
            let expected = match (t - 1) % interval {
                n @ 0..20 => MobSignal::Draw(n),
                n @ 20..28 => MobSignal::Strike(n - 20),
                _ => MobSignal::Rest,
            };
            assert_eq!(
                view.mob_signal(),
                expected,
                "{kind:?} {difficulty:?} tick {t}"
            );
            assert!(view.aim_pitch().unwrap() > 0.);
            assert_eq!(released(&l), expected == MobSignal::Strike(0));
        }
    }
}

#[test]
fn no_blind_release_and_charge_is_not_transferred_to_a_new_target() {
    for resume in [42, 80] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Skeleton, 0, 0);
        let (a, p) = player(11, 10);
        let (b, q) = player(12, 11);
        for t in 1..=resume {
            if t == 9 || t == resume {
                for z in -10..=10 {
                    for y in Y..=Y + 4 {
                        w.set(8, y, z, if t == 9 { Block::Stone } else { Block::Air });
                    }
                }
            }
            if t == resume && resume == 80 {
                l.tick_players(&mut w, [(&b, &q)]);
            } else {
                l.tick_players(&mut w, [(&a, &p)]);
            }
            assert_eq!(
                released(&l),
                t == resume && resume == 42,
                "resume {resume} tick {t}"
            );
        }
        if resume == 80 {
            assert_eq!(l.brains[&id].signal(l.time).unwrap().0, MobSignal::Draw(0));
        }
    }
    let (mut l, mut w) = arena();
    let id = add(&mut l, Skeleton, 0, 0);
    let (a, p) = player(11, 10);
    let (b, mut q) = player(12, -10);
    l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
    q.feet = point(4, 0);
    for _ in 1..20 {
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        assert_eq!(l.brains[&id].plan.focus, Some(brain::Focus::Player(11)));
    }
    l.tick_players(&mut w, [(&b, &q)]);
    assert!(!released(&l));
    assert_eq!(l.brains[&id].signal(l.time).unwrap().0, MobSignal::Draw(0));
}

fn fast_arrow(l: &mut Life, kind: Creature) -> u64 {
    l.entity(
        above(point(-2, 0), 1.),
        Body::Missile {
            velocity: [5., 0., 0.],
            arrow: true,
        },
        1,
    );
    let id = l.entities.last().unwrap().id;
    l.arrow_flights.insert(
        id,
        arrows::flight::Flight {
            source: Some((99, kind)),
            ..Default::default()
        },
    );
    id
}

#[test]
fn sweep_prefers_nearest_player_even_with_another_actor_and_a_wall_in_the_segment() {
    for reverse_snapshot in [false, true] {
        for reverse_actor in [false, true] {
            let (mut l, mut w) = arena();
            let (mut a, mut p) = player(20, 0);
            let (mut b, mut q) = player(10, 2);
            w.set(1, Y + 1, 0, Block::Stone);
            let id = fast_arrow(&mut l, Stray);
            let mut observers = [(&a, &p), (&b, &q)];
            if reverse_snapshot {
                observers.reverse();
            }
            l.tick_players(&mut w, observers);
            assert_eq!(l.arrow_flights[&id].pending, Some((l.time, a.owner)));
            assert!((mob(&l, id).at[0] - 0.2).abs() < 0.001);
            let mut actors = [(&mut a, &mut p), (&mut b, &mut q)];
            if reverse_actor {
                actors.reverse();
            }
            for (actor, player) in actors {
                l.tick_avatar(&mut w, actor, player, false);
            }
            assert!(a.vitals.health < 20);
            assert_eq!(a.gear.active(Effect::Slowness), Some(0));
            assert_eq!(b.vitals.health, 20);
            assert_eq!(b.gear.active(Effect::Slowness), None);
            assert!(l.lodged_arrows.is_empty());
        }
    }
}

#[test]
fn skipped_reloaded_and_reassigned_contacts_cannot_hurt_a_later_actor() {
    for load in [false, true] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = player(20, 0);
        let id = fast_arrow(&mut l, Bogged);
        l.tick_players(&mut w, [(&a, &p)]);
        if load {
            reload(&mut l);
        } else {
            a.owner = 3;
        }
        assert!(l.visible(p.feet).iter().all(|shot| shot.id != id));
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.vitals.health, 20);
        a.owner = 20;
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.vitals.health, 20);
        assert!(!l.arrow_flights.contains_key(&id));
        assert!(!l.entities.iter().any(|e| e.id == id));
        assert_eq!(a.gear.active(Effect::Poison), None);
    }
}

#[test]
fn creature_and_solid_cover_are_ordered_against_players_and_each_other() {
    for wall in [-1, 1] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = player(4, 2);
        let animal = add(&mut l, Cow, 0, 0);
        w.set(wall, Y + 1, 0, Block::Stone);
        fast_arrow(&mut l, Bogged);
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(l.lodged_arrows.len(), usize::from(wall < 0));
        assert_eq!(mob(&l, animal).health < 20, wall > 0);
        assert_eq!(l.alchemy.active(animal, Effect::Poison).is_some(), wall > 0);
    }
}

#[test]
fn turned_shaft_does_not_hit_the_guard_again_or_apply_poison_after_reload() {
    let (mut l, mut w) = arena();
    let (mut a, mut p) = player(11, 0);
    p.yaw = -std::f32::consts::FRAC_PI_2;
    a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
    l.act(
        &mut w,
        &mut a,
        Aim {
            feet: p.feet,
            direction: [-1., 0., 0.],
            ..aim(0.)
        },
        false,
        Some(Command::Use),
    );
    l.time += 5;
    let id = fast_arrow(&mut l, Bogged);
    l.tick_players(&mut w, [(&a, &p)]);
    l.tick_avatar(&mut w, &mut a, &mut p, false);
    let worn = a.pack.items.belt[0];
    assert_ne!(worn, Some(Stack::one(combat::SHIELD)));
    assert!(matches!(mob(&l,id).body,Body::Missile{velocity,..} if velocity[0]<0.));
    reload(&mut l);
    for _ in 0..10 {
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.pack.items.belt[0], worn);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(a.gear.active(Effect::Poison), None);
    }
}

#[test]
fn raised_shield_stops_the_first_normal_shot_at_ten_blocks_exactly_once() {
    for kind in [Skeleton, Stray, Bogged, Parched] {
        let mut l = Life::default();
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.rules.difficulty = Difficulty::Normal;
        l.set_world_time(15000);
        let mut w = World::new(64);
        for x in -12..=12 {
            for z in -26..=16 {
                w.set(
                    x,
                    Y - 1,
                    z,
                    if x % 5 == 0 || z % 5 == 0 {
                        Block::Planks
                    } else {
                        Block::Stone
                    },
                );
                for y in Y..=Y + 4 {
                    w.set(x, y, z, Block::Air);
                }
            }
        }
        add(&mut l, kind, 0, -10);
        let (mut a, mut p) = player(1, 0);
        p.yaw = 0.;
        p.pitch = -0.058;
        a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
        l.act(
            &mut w,
            &mut a,
            Aim {
                feet: p.feet,
                can_place: true,
                ..aim(0.)
            },
            false,
            Some(Command::Use),
        );
        for tick in 1..=80 {
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(a.vitals.health, 20, "{kind:?} tick {tick}");
            assert_eq!(a.gear.active(Effect::Slowness), None);
            assert_eq!(a.gear.active(Effect::Weakness), None);
            assert_eq!(a.gear.active(Effect::Poison), None);
            assert_eq!(
                a.pack.items.belt[0].unwrap().meta,
                if tick < 26 { 0 } else { 5 },
                "{kind:?} tick {tick}"
            );
            assert_eq!(released(&l), tick == 21);
        }
    }
}

#[test]
fn doors_and_slabs_obstruct_only_their_occupied_part_of_the_sight_line() {
    let (_, mut w) = arena();
    let a = above(point(0, -3), 1.74);
    let b = above(point(0, 3), 1.62);
    for open in [false, true] {
        w.set(
            0,
            Y,
            0,
            if open {
                Block::OpenWoodDoor
            } else {
                Block::WoodDoor
            },
        );
        w.set(
            0,
            Y + 1,
            0,
            if open {
                Block::UpperOpenWoodDoor
            } else {
                Block::UpperWoodDoor
            },
        );
        assert_eq!(terrain::archer_sight(&mut w, a, b), open);
    }
    w.set(0, Y + 1, 0, Block::Slab);
    assert!(terrain::archer_sight(&mut w, a, b));
    assert!(!terrain::archer_sight(
        &mut w,
        above(a, -0.4),
        above(b, -0.4)
    ));
}

#[test]
fn a_sudden_turn_on_the_release_tick_requires_realignment() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Skeleton, 0, 0);
    let (a, p) = player(9, 10);
    for _ in 0..20 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    let yaw = |l: &Life| {
        l.visible(p.feet)
            .into_iter()
            .find(|e| e.id == id)
            .unwrap()
            .aim_yaw()
            .unwrap()
    };
    let mut prev = yaw(&l);
    let mut shots = vec![];
    let mut q = p;
    q.feet = point(-10, 0);
    for t in 21..=28 {
        l.tick_players(&mut w, [(&a, &q)]);
        let current = yaw(&l);
        let delta = current - prev;
        assert!(delta.sin().atan2(delta.cos()).abs() < 33f32.to_radians());
        prev = current;
        if released(&l) {
            shots.push(t);
        }
    }
    assert_eq!(shots.len(), 1);
    assert!((25..=27).contains(&shots[0]));
    let arrow = l
        .entities
        .iter()
        .find(|e| matches!(e.body, Body::Missile { arrow: true, .. }))
        .unwrap();
    assert!(arrow.arrow_sample().unwrap().0[0] < 0.);
}

#[test]
fn physical_arrow_motion_has_post_step_drag_and_no_homing() {
    let (mut l, mut w) = arena();
    let id = fast_arrow(&mut l, Skeleton);
    w.set(-2, Y + 1, 0, Block::Water);
    l.tick(&mut w, &[point(5, 4)]);
    let e = mob(&l, id);
    assert_eq!(e.at, above(point(3, 0), 1.));
    assert_eq!(e.arrow_sample().unwrap().0, [3., -0.05, 0.]);
    l.tick(&mut w, &[point(5, -4)]);
    let e = mob(&l, id);
    assert_eq!(
        e.arrow_sample().unwrap().0,
        [3. * 0.99, -0.05 * 0.99 - 0.05, 0.]
    );
}

#[test]
fn archer_detection_includes_the_boundary_but_not_the_next_step_or_a_hidden_player() {
    for (limit, sneak, head, invisible, armor) in [
        (16., false, false, false, 0),
        (12.8, true, false, false, 0),
        (8., false, true, false, 0),
        (6.4, true, true, false, 0),
        (2., false, false, true, 0),
        (2.8, false, false, true, 1),
        (11.2, false, false, true, 4),
        (8.96, true, false, true, 4),
    ] {
        for (distance, wall, detected) in [
            (limit - 0.001, false, true),
            (limit, false, true),
            (limit + 0.001, false, false),
            (17., false, false),
            (limit, true, false),
        ] {
            let (mut l, mut w) = arena();
            let id = add(&mut l, Skeleton, 0, 0);
            let (mut a, mut p) = player(7, 0);
            p.feet[0] += distance;
            p.sneaking = sneak;
            if head {
                a.gear.armor[0] = Some(Stack::one(4324));
            }
            if invisible {
                a.apply(crate::alchemy::Dose {
                    effect: Effect::Invisibility,
                    ticks: 100,
                    amplifier: 0,
                    splash: false,
                });
                for (piece, slot) in a.gear.armor.iter_mut().enumerate().take(armor) {
                    *slot = Some(Stack::one(306 + piece as u16));
                }
            }
            if wall {
                w.set(1, Y + 1, 0, Block::Stone);
            }
            l.tick_players(&mut w, [(&a, &p)]);
            let brain = &l.brains[&id];
            assert_eq!(
                brain.plan.focus,
                detected.then_some(brain::Focus::Player(7)),
                "limit {limit}, distance {distance}, wall {wall}"
            );
            assert_eq!(
                brain.signal(l.time).map(|s| s.0),
                detected.then_some(MobSignal::Draw(0))
            );
            if detected {
                p.feet = point(17, 0);
                l.tick_players(&mut w, [(&a, &p)]);
                assert!(l.brains[&id].signal(l.time).is_none());
                assert!(!released(&l));
            }
        }
    }
}

#[test]
fn dispenser_and_player_arrows_choose_one_contact_with_pvp_and_owner_checks() {
    for (owner, pvp, hit) in [
        (None, false, true),
        (Some(4), false, false),
        (Some(4), true, true),
    ] {
        let (mut l, mut w) = arena();
        l.rules.pvp = pvp;
        let (mut a, mut p) = player(4, -1);
        let (mut b, mut q) = player(7, 0);
        if owner.is_none() {
            p.feet = point(3, 0);
        }
        w.set(1, Y + 1, 0, Block::Stone);
        let id = l.launch_projectile(above(point(-2, 0), 1.), [5., 0., 0.], 262, owner);
        l.alchemy
            .payloads
            .insert(id, Stack::one(crate::alchemy::SPECTRAL));
        reload(&mut l);
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        l.tick_avatar(&mut w, &mut b, &mut q, false);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(b.vitals.health, if hit { 10 } else { 20 });
        assert_eq!(b.gear.active(Effect::Glowing).is_some(), hit);
        assert_eq!(l.lodged_arrows.len(), usize::from(!hit));
        assert!(!l.throwers.contains_key(&id));
        assert_eq!(l.alchemy.payloads.contains_key(&id), !hit);
    }
}

#[test]
fn a_creature_in_front_of_a_player_intercepts_even_the_legacy_pvp_query() {
    let (mut l, mut w) = arena();
    l.rules.pvp = true;
    let (mut a, mut p) = player(7, 2);
    let second = add(&mut l, Cow, 1, 0);
    let first = add(&mut l, Cow, 0, 0);
    l.launch_projectile(above(point(-2, 0), 1.), [5., 0., 0.], 262, Some(4));
    assert!(l.hit_arrows(&mut w, &[(a.owner, p.feet)]).is_empty());
    l.tick_players(&mut w, [(&a, &p)]);
    l.tick_avatar(&mut w, &mut a, &mut p, false);
    assert_eq!(a.vitals.health, 20);
    assert_eq!(mob(&l, second).health, 20);
    assert_eq!(mob(&l, first).health, 10);
}

#[test]
fn pvp_guard_deflects_once_and_an_unguarded_lethal_shot_keeps_its_cause() {
    for shield in [false, true] {
        let (mut l, mut w) = arena();
        l.rules.pvp = true;
        let (mut a, mut p) = player(7, 0);
        a.vitals.health = 5;
        if shield {
            p.yaw = -std::f32::consts::FRAC_PI_2;
            a.pack.items.belt[0] = Some(Stack::one(combat::SHIELD));
            l.act(
                &mut w,
                &mut a,
                Aim {
                    feet: p.feet,
                    direction: [-1., 0., 0.],
                    ..aim(0.)
                },
                false,
                Some(Command::Use),
            );
            l.time += 5;
        }
        let id = l.launch_projectile(above(point(-2, 0), 1.), [3., 0., 0.], 262, Some(4));
        for _ in 0..4 {
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            if shield {
                assert_eq!(a.vitals.health, 5);
                assert_eq!(a.pack.items.belt[0].unwrap().meta, 7);
                assert!(mob(&l, id).arrow_sample().unwrap().0[0] < 0.);
            } else {
                assert_eq!(a.vitals.health, 0);
                assert_eq!(a.vitals.death_message(), "Struck by an arrow");
            }
        }
    }
}

#[test]
fn a_typed_player_with_no_owner_number_or_bearing_is_still_a_real_defender() {
    for owner in [None, Some(7)] {
        for yaw in [0., 1.713, -3.08] {
            let (mut l, mut w) = arena();
            l.rules.pvp = true;
            let (mut a, mut p) = player(0, 0);
            p.yaw = yaw;
            let mut observer = Observer::new(&a, &p);
            if yaw == 0. {
                observer.gaze = [0.; 3];
            }
            let id = l.launch_projectile(above(p.feet, 1.), [2., 0., 0.], 262, owner);
            l.step_world(&mut w, &[p.feet], &[observer]);
            assert_eq!(l.arrow_flights[&id].pending, Some((l.time, 0)));
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(a.vitals.health, 16);
            assert!(!l.arrow_flights.contains_key(&id));
        }
    }
}

#[test]
fn a_mob_arrow_cannot_poison_a_closed_shell_or_a_dodging_enderman() {
    for kind in [Shulker, Enderman] {
        let (mut l, mut w) = arena();
        let target = add(&mut l, kind, 0, 0);
        let shot = fast_arrow(&mut l, Bogged);
        l.step_missiles(&mut w, &[Observer::at(point(6, 0))]);
        assert_eq!(mob(&l, target).health, 20);
        assert_eq!(l.alchemy.active(target, Effect::Poison), None);
        if kind == Enderman {
            assert!(l.brains[&target].evade);
            assert_eq!(mob(&l, shot).health, 0);
        } else {
            assert!(mob(&l, shot).arrow_sample().unwrap().0[0] < 0.);
        }
    }
}

#[test]
fn follow_through_survives_a_lost_target_even_when_the_release_frame_is_skipped() {
    for change in ["leave", "creative", "wolf", "retaliate"] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Skeleton, 0, 0);
        let (mut a, p) = player(4, 10);
        let (b, q) = player(7, -10);
        for _ in 1..=20 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert_eq!(l.brains[&id].signal(l.time).unwrap().0, MobSignal::Draw(19));
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(released(&l));
        let t = l.time;
        match change {
            "creative" => a.mode = crate::progress::Mode::Creative,
            "wolf" => {
                add(&mut l, Wolf, 2, 2);
            }
            "retaliate" => l.alarm(id, b.owner, q.feet),
            _ => {}
        }
        reload(&mut l);
        for age in 1..=8 {
            if change == "leave" {
                l.tick_players(&mut w, [(&b, &q)]);
            } else {
                l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            }
            if age == 4 {
                reload(&mut l);
            }
            let brain = &l.brains[&id];
            if age < 8 {
                assert_eq!(
                    brain.signal(l.time),
                    Some((MobSignal::Strike(age), p.feet)),
                    "{change}"
                );
                assert_eq!(brain.release, Some((t, p.feet)));
                let actor = l.visible(q.feet).into_iter().find(|e| e.id == id).unwrap();
                assert_eq!(actor.mob_signal(), MobSignal::Strike(age));
                assert!(actor.aim_yaw().unwrap().sin() > 0.9);
            } else {
                assert_eq!(brain.release, None);
                assert!(!matches!(
                    brain.signal(l.time),
                    Some((MobSignal::Strike(_), _))
                ));
            }
            assert!(!released(&l));
        }
    }
}

#[test]
fn parched_arrows_weaken_a_wounded_target_but_never_a_shield() {
    let (mut l, mut w) = arena();
    let (mut a, mut p) = player(8, 0);
    fast_arrow(&mut l, Parched);
    reload(&mut l);
    l.tick_players(&mut w, [(&a, &p)]);
    l.tick_avatar(&mut w, &mut a, &mut p, false);
    assert!(a.vitals.health < 20);
    assert_eq!(
        a.gear
            .effects
            .iter()
            .find(|d| d.effect == Effect::Weakness)
            .unwrap()
            .ticks,
        600
    );
}
