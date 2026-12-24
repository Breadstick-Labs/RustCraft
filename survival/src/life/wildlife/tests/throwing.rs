use super::*;
use Creature::*;
use brain::Focus;

fn reload(l: &mut Life) {
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}

fn view(l: &Life, id: u64) -> Entity {
    l.visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
}

fn pin(l: &mut Life, id: u64, feet: Point) {
    l.entities.iter_mut().find(|e| e.id == id).unwrap().at = feet;
}

#[test]
fn the_last_eight_visible_ticks_telegraph_each_real_shot_including_after_load() {
    for (kind, enemy, interval, young) in [
        (SnowGolem, Blaze, 20, false),
        (Llama, Wolf, 40, false),
        (Llama, Wolf, 40, true),
        (TraderLlama, Zombie, 40, false),
    ] {
        let (mut l, mut w) = arena();
        let viewer = point(23, 0);
        let id = add(&mut l, kind, 0, 0);
        if young {
            l.entities[0].body = Body::Young(kind);
        }
        let target = add(&mut l, enemy, 3, 0);
        let mut releases = Vec::new();
        for t in 1..=2 * interval + 8 {
            pin(&mut l, id, point(0, 0));
            pin(&mut l, target, point(3, 0));
            if t == interval || t == interval + 3 {
                reload(&mut l);
            }
            l.tick(&mut w, &[viewer]);
            let e = view(&l, id);
            let elapsed = (t - 1) % interval;
            let expected = if t > interval && elapsed < 8 {
                MobSignal::Strike(elapsed as u8)
            } else if elapsed >= interval - 8 {
                MobSignal::Draw(((elapsed + 8 - interval) * 19 / 7) as u8)
            } else {
                MobSignal::Follow
            };
            assert_eq!(e.mob_signal(), expected, "{kind:?} young={young} t={t}");
            assert!((e.aim_yaw().unwrap() - std::f32::consts::FRAC_PI_2).abs() < 0.02);
            if expected == MobSignal::Strike(0) {
                releases.push(t);
                let arrivals: Vec<_> = l
                    .entities
                    .iter()
                    .filter(|e| {
                        e.age == 0
                            && l.arrow_flights
                                .get(&e.id)
                                .is_some_and(|f| f.source == Some((id, kind)))
                    })
                    .collect();
                assert_eq!(arrivals.len(), 1);
                let projectile = arrivals[0];
                let (forward, y) = match kind {
                    SnowGolem => (0., 1.6),
                    _ if young => (0.725, 0.78825),
                    _ => (0.95, 1.6765),
                };
                assert!((projectile.at[0] - 0.5 - forward).abs() < 1e-4);
                assert!((projectile.at[1] - Y as f32 - y).abs() < 1e-4);
                assert_eq!(
                    matches!(projectile.body, Body::Missile { arrow: false, .. }),
                    kind == SnowGolem
                );
                assert!(projectile.projectile_sample().unwrap().0[0] > 1.);
            }
        }
        assert_eq!(releases, [interval + 1, 2 * interval + 1]);
    }
}

#[test]
fn peaceful_and_unrelated_or_protected_targets_do_not_elicit_a_volley() {
    for (kind, prey, d, expected) in [
        (Llama, Wolf, 4., true),
        (Llama, Wolf, 4.01, false),
        (TraderLlama, Wolf, 4., true),
        (Llama, Zombie, 3., false),
        (TraderLlama, Husk, 16., true),
        (TraderLlama, Husk, 16.01, false),
        (TraderLlama, Frostbite, 6., true),
        (TraderLlama, Drowned, 6., true),
        (TraderLlama, Pillager, 6., true),
        (TraderLlama, Vindicator, 6., true),
        (TraderLlama, Evoker, 6., true),
        (TraderLlama, Illusioner, 6., true),
        (TraderLlama, Witch, 6., false),
        (TraderLlama, Ravager, 6., false),
        (SnowGolem, Blaze, 16., true),
        (SnowGolem, Skeleton, 16.01, false),
        (SnowGolem, Spider, 3., true),
        (SnowGolem, Enderman, 3., true),
        (SnowGolem, Creeper, 6., true),
        (SnowGolem, Ghast, 6., false),
        (SnowGolem, ZombieHorse, 4., false),
        (SnowGolem, Cow, 4., false),
    ] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, 0);
        let target = add(&mut l, prey, 3, 0);
        pin(&mut l, target, [d + 0.5, Y as f32, 0.5]);
        l.tick(&mut w, &[point(20, 5)]);
        assert_eq!(
            l.brains[&id].plan.goal == Goal::Skirmish,
            expected,
            "{kind:?} {prey:?} {d}"
        );
        if prey == Wolf {
            l.environment.owner.insert(target, 42);
            l.tick(&mut w, &[point(20, 5)]);
            assert_ne!(l.brains[&id].plan.goal, Goal::Skirmish);
            l.environment.owner.remove(&target);
        }
        l.rules.difficulty = Difficulty::Peaceful;
        l.tick(&mut w, &[point(20, 5)]);
        assert_ne!(l.brains[&id].plan.goal, Goal::Skirmish);
    }
}

#[test]
fn a_retaliatory_spit_is_single_and_never_transfers_to_a_different_explorer() {
    for (kind, disconnect, peaceful) in [
        (Llama, false, false),
        (Llama, true, false),
        (Llama, false, true),
        (TraderLlama, false, false),
    ] {
        let (mut l, mut w) = arena();
        if peaceful {
            l.rules.difficulty = Difficulty::Peaceful;
        }
        let id = add(&mut l, kind, 0, 0);
        let (a, p) = player(5, 6);
        let (b, q) = player(6, 2);
        l.alarm(id, 5, p.feet);
        let mut releases = Vec::new();
        for tick in 1..=210 {
            pin(&mut l, id, point(0, 0));
            if tick == 40 {
                reload(&mut l);
            }
            if disconnect && tick >= 40 {
                l.tick_players(&mut w, [(&b, &q)]);
            } else {
                l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            }
            let brain = &l.brains[&id];
            assert_ne!(brain.plan.focus, Some(Focus::Player(b.owner)));
            if view(&l, id).mob_signal() == MobSignal::Strike(0) {
                releases.push(tick);
            }
        }
        if peaceful || disconnect {
            assert!(releases.is_empty());
        } else if kind == Llama {
            assert_eq!(releases, [41]);
        } else {
            assert_eq!(releases.len(), 1);
            assert!((142..=154).contains(&releases[0]));
        }
    }
}

#[test]
fn cover_focus_change_and_skipped_release_samples_cannot_create_a_second_launch() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, SnowGolem, 0, 0);
    let first = add(&mut l, Zombie, 6, 0);
    let second = add(&mut l, Zombie, -6, 0);
    let mut shots = vec![];
    for t in 1..=53 {
        pin(&mut l, id, point(0, 0));
        pin(&mut l, first, point(6, 0));
        pin(&mut l, second, point(-6, 0));
        if t == 18 {
            for y in 0..=3 {
                w.set(2, Y + y, 0, Block::Stone);
            }
        }
        if t >= 24 {
            pin(&mut l, first, point(19, 0));
        }
        l.tick(&mut w, &[point(22, 6)]);
        if t == 44 {
            reload(&mut l);
        }
        if (18..24).contains(&t) {
            assert_eq!(view(&l, id).mob_signal(), MobSignal::Rest);
        }
        if t == 46 {
            assert_eq!(view(&l, id).mob_signal(), MobSignal::Strike(2));
        }
        if l.entities
            .iter()
            .any(|e| e.age == 0 && matches!(e.body, Body::Missile { arrow: false, .. }))
        {
            shots.push(t);
        }
    }
    assert_eq!(shots, [44]);
}

#[test]
fn first_contact_consumes_spit_and_snow_once_with_distinct_payloads() {
    for (kind, prey, expected) in [
        (Llama, Cow, 19),
        (SnowGolem, Blaze, 17),
        (SnowGolem, Cow, 20),
    ] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, 0);
        let near = add(&mut l, prey, 2, 0);
        let far = add(&mut l, prey, 4, 0);
        let start = above(point(0, 0), 1.1);
        let v = [5., 0., 0.];
        let action = if kind == Llama {
            Action::Shot(start, v, ShotKind::Spit, id)
        } else {
            Action::Missile(start, v, false, id)
        };
        l.resolve_actions(&mut w, vec![action]);
        reload(&mut l);
        ticks(&mut l, &mut w, point(22, 0), 2);
        assert_eq!(mob(&l, near).health, expected, "{kind:?} {prey:?}");
        assert_eq!(mob(&l, far).health, 20);
        assert_eq!(mob(&l, id).health, 20);
    }
}

#[test]
fn spit_loses_authority_in_water_behind_a_wall_or_when_its_shooter_vanishes() {
    for (block, removed) in [
        (Block::Air, false),
        (Block::Water, false),
        (Block::Stone, false),
        (Block::Air, true),
    ] {
        let (mut l, mut w) = arena();
        let source = add(&mut l, Llama, 0, 0);
        let (mut a, mut p) = player(44, 3);
        let (mut b, mut q) = player(45, 5);
        w.set(1, Y + 1, 0, block);
        l.resolve_actions(
            &mut w,
            vec![Action::Shot(
                above(point(0, 0), 1.3),
                [6., 0., 0.],
                ShotKind::Spit,
                source,
            )],
        );
        if removed {
            l.entities.retain(|e| e.id != source);
        }
        reload(&mut l);
        l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
        l.tick_avatar(&mut w, &mut b, &mut q, false);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(
            a.vitals.health,
            if block == Block::Air && !removed {
                19
            } else {
                20
            }
        );
        assert_eq!(b.vitals.health, 20);
    }
}

#[test]
fn peaceful_interrupts_a_shot_in_flight_even_across_a_save() {
    for kind in [Llama, SnowGolem] {
        let (mut l, mut w) = arena();
        let source = add(&mut l, kind, 0, 0);
        let near = add(&mut l, Blaze, 2, 0);
        let start = above(point(0, 0), 1.1);
        let action = if kind == Llama {
            Action::Shot(start, [3., 0., 0.], ShotKind::Spit, source)
        } else {
            Action::Missile(start, [3., 0., 0.], false, source)
        };
        l.resolve_actions(&mut w, vec![action]);
        reload(&mut l);
        l.rules.difficulty = Difficulty::Peaceful;
        l.step_missiles(&mut w, &[]);
        assert_eq!(mob(&l, near).health, 20);
        assert!(l.arrow_flights.is_empty());
        assert_eq!(l.entities.last().unwrap().health, 0);
    }
}

#[test]
fn trajectories_apply_drag_on_opposite_sides_of_the_first_step() {
    for kind in [Llama, SnowGolem] {
        for wet in [false, true] {
            let (mut l, mut w) = arena();
            let source = add(&mut l, kind, 0, 0);
            let start = above(point(0, 0), 1.3);
            let v = [1.5, 0., 0.];
            let shot = if kind == Llama {
                Action::Shot(start, v, ShotKind::Spit, source)
            } else {
                Action::Missile(start, v, false, source)
            };
            l.resolve_actions(&mut w, vec![shot]);
            let id = l.next_id;
            if wet {
                w.set(0, Y + 1, 0, Block::Water);
            }
            l.tick(&mut w, &[point(18, 0)]);
            if wet && kind == Llama {
                assert!(!l.entities.iter().any(|e| e.id == id && e.health > 0));
                continue;
            }
            let e = mob(&l, id);
            let (velocity, age) = e.projectile_sample().unwrap();
            assert_eq!(age, 1);
            let drag = if wet { 0.8 } else { 0.99 };
            assert!((velocity[0] - 1.5 * drag).abs() < 1e-5);
            if kind == Llama {
                assert_eq!(velocity[1], -0.06);
                assert_eq!(e.at, [start[0] + 1.5, start[1], start[2]]);
            } else {
                assert!((velocity[1] + 0.03 * drag).abs() < 1e-5);
                assert!((e.at[0] - start[0] - velocity[0]).abs() < 1e-5);
            }
        }
    }
}
