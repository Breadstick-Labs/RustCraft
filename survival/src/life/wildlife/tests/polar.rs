use super::*;
use Creature::PolarBear;

#[test]
fn one_fish_draw_per_adult_respects_fire_and_looting_and_spares_the_cub() {
    for looting in [0, 3] {
        let mut cod = 0;
        let mut salmon = 0;
        let mut maximum = 0;
        for time in 0..512 {
            let mut l = Life {
                time,
                ..Life::default()
            };
            l.spawn_creature(point(0, 0), PolarBear);
            let mut e = l.entities.pop().unwrap();
            l.creature_loot(&e, looting);
            let raw = l.entities.pop().map(|drop| {
                let Body::Drop(s) = drop.body else { panic!() };
                assert!(s.valid());
                maximum = maximum.max(s.count);
                let id = match s.id {
                    349 => {
                        cod += 1;
                        350
                    }
                    crate::fish::RAW_SALMON => {
                        salmon += 1;
                        crate::fish::COOKED_SALMON
                    }
                    _ => panic!(),
                };
                (id, s.count)
            });
            assert!(l.entities.is_empty());
            l.burning.insert(e.id, time + 1);
            l.creature_loot(&e, looting);
            let cooked = l.entities.pop().map(|drop| {
                let Body::Drop(s) = drop.body else { panic!() };
                assert!(s.valid());
                (s.id, s.count)
            });
            assert_eq!(raw, cooked);
            e.body = Body::Young(PolarBear);
            l.creature_loot(&e, looting);
            assert!(l.entities.is_empty());
        }
        assert_eq!(maximum, 2 + looting);
        assert!(salmon > 40 && cod > 2 * salmon && cod < 5 * salmon);
        assert!(cod + salmon < 512);
    }
}

fn bear(l: &mut Life, x: i32, z: i32, cub: bool) -> u64 {
    l.spawn_creature(point(x, z), PolarBear);
    let e = l.entities.last_mut().unwrap();
    if cub {
        e.body = Body::Young(PolarBear);
    }
    e.id
}

fn seen(l: &Life, id: u64) -> ActorView {
    l.visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
}

#[test]
fn a_cub_flees_and_summons_adults_in_its_own_box_only_if_it_survived() {
    for (young, cubs, died, expected) in [
        (true, false, false, [true, true, false, true, false]),
        (true, false, true, [false; 5]),
        (false, true, false, [true, false, false, true, false]),
        (false, false, false, [false; 5]),
    ] {
        let (mut l, _) = arena();
        let victim = bear(&mut l, 0, 0, young);
        if died {
            l.entities[0].health = 0;
        }
        if cubs {
            bear(&mut l, 8, 0, true);
        }
        let mut others = vec![];
        for (x, y, z) in [
            (10, 0, 10),
            (20, 0, 20),
            (21, 0, 0),
            (-1, 10, 0),
            (0, 11, 0),
        ] {
            let id = bear(&mut l, x, z, false);
            l.entities.last_mut().unwrap().at[1] += y as f32;
            others.push(id);
        }
        l.alarm(victim, 41, point(-1, 0));
        for (id, want) in others.into_iter().zip(expected) {
            assert_eq!(
                l.brains.get(&id).and_then(|b| b.alarm).map(|a| a.owner),
                want.then_some(41)
            );
        }
    }
}

#[test]
fn a_close_bear_warns_rises_strikes_and_recovers_on_the_host_clock() {
    for (difficulty, damage) in [
        (Difficulty::Peaceful, 0),
        (Difficulty::Easy, 4),
        (Difficulty::Normal, 6),
        (Difficulty::Hard, 9),
    ] {
        let (mut l, mut w) = arena();
        l.rules.difficulty = difficulty;
        let id = bear(&mut l, 0, 0, false);
        let (mut a, mut p) = player(44, -1);
        let (mut b, mut q) = player(22, 1);
        l.alarm(id, a.owner, p.feet);
        let mut cues = Vec::new();
        let mut hits = Vec::new();
        let mut warning = false;
        for t in 1..=63 {
            p.feet = point(-1, 0);
            a.vitals.health = 20;
            l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            l.tick_avatar(&mut w, &mut b, &mut q, false);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert_eq!(b.vitals.health, 20);
            let e = seen(&l, id);
            if e.mob_signal() == MobSignal::Strike(0) {
                hits.push(t);
                assert_eq!(a.vitals.health, 20 - damage, "{difficulty:?} t {t}");
                l.tick_avatar(&mut w, &mut a, &mut p, false);
                assert_eq!(a.vitals.health, 20 - damage);
            }
            if e.bear_warning() && !warning {
                cues.push(t);
            }
            warning = e.bear_warning();
            if (11..=16).contains(&t) {
                assert_eq!(e.bear_stance(), (t - 10) as u8);
            }
            if [12, 20, 21, 50].contains(&t) {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
                let other = seen(&l, id);
                assert_eq!(
                    (e.bear_stance(), e.bear_warning(), e.mob_signal()),
                    (
                        other.bear_stance(),
                        other.bear_warning(),
                        other.mob_signal()
                    )
                );
            }
        }
        assert_eq!(hits, [1, 21, 41, 61]);
        assert_eq!(cues, [11, 51]);
        assert_eq!(mob(&l, id).form, Form::Natural);
    }
}

#[test]
fn nursery_ignores_creative_unseen_and_remote_players_but_defends_the_cub() {
    for (young, blocked, creative, range, active) in [
        (false, false, false, 10, true),
        (false, false, false, 11, false),
        (false, true, false, 6, false),
        (false, false, true, 6, false),
        (true, false, false, 1, false),
    ] {
        let (mut l, mut w) = arena();
        let id = bear(&mut l, 0, 0, young);
        let cub = bear(&mut l, -2, 0, true);
        if blocked {
            for y in Y..=Y + 3 {
                w.set(2, y, 0, Block::Stone);
            }
        }
        let (mut a, mut p) = player(27, range);
        if creative {
            a.mode = crate::progress::Mode::Creative;
        }
        let mut found = false;
        for _ in 0..100 {
            l.entities[0].at = point(0, 0);
            l.entities[1].at = point(-2, 0);
            l.tick_players(&mut w, [(&a, &p)]);
            assert_ne!(l.brains[&cub].plan.goal, Goal::Pursue);
            if l.brains[&id].plan.goal == Goal::Pursue {
                assert_eq!(l.brains[&id].plan.focus, Some(brain::Focus::Player(27)));
                assert_eq!(seen(&l, id).mob_signal(), MobSignal::Follow);
                found = true;
                break;
            }
        }
        assert_eq!(
            found, active,
            "young={young} creative={creative} blocked={blocked} range={range}"
        );
        if found {
            l.entities[1].health = 0;
            let (b, q) = player(31, 2);
            l.entities[0].at = point(0, 0);
            p.feet = point(20, 0);
            l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            assert_eq!(l.brains[&id].plan.focus, Some(brain::Focus::Player(27)));
            l.entities[0].at = point(0, 0);
            p.feet[0] += 0.001;
            l.tick_players(&mut w, [(&a, &p)]);
            assert_ne!(l.brains[&id].plan.goal, Goal::Pursue);
        }
    }
}

#[test]
fn a_lone_adult_hunts_a_fox_but_a_cub_never_joins_or_takes_the_prey() {
    for young in [true, false] {
        let (mut l, mut w) = arena();
        let id = bear(&mut l, 0, 0, young);
        let prey = add(&mut l, Creature::Fox, 1, 0);
        let mut strikes = 0;
        for _ in 0..35 {
            l.entities[0].at = point(0, 0);
            l.entities[1].at = point(1, 0);
            ticks(&mut l, &mut w, point(-21, 0), 1);
            if seen(&l, id).mob_signal() == MobSignal::Strike(0) {
                strikes += 1;
            }
        }
        if young {
            assert_eq!(strikes, 0);
        } else {
            assert!(strikes >= 1);
        }
        assert_eq!(mob(&l, prey).health, 20 - 6 * strikes);
    }
}

#[test]
fn a_hit_on_a_cub_panics_it_while_its_mother_prefers_the_attacker_to_a_nearer_player() {
    let (mut l, mut w) = arena();
    let cub = bear(&mut l, 0, 0, true);
    let adult = bear(&mut l, 2, 0, false);
    let (mut a, p) = player(44, -2);
    let (b, q) = player(22, 3);
    let gaze = Aim {
        feet: p.feet,
        direction: [0.8, -0.6, 0.],
        ..aim(0.)
    };
    l.act(&mut w, &mut a, gaze, false, Some(Command::Attack));
    assert!(mob(&l, cub).health < 30);
    assert_eq!(mob(&l, adult).health, 30);
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
    assert_eq!(l.brains[&cub].plan.goal, Goal::Flee);
    assert_eq!(l.brains[&adult].plan.focus, Some(brain::Focus::Player(44)));
}

#[test]
fn a_lone_bear_lowers_its_paws_on_disconnect_without_swiping_a_bystander() {
    let (mut l, mut w) = arena();
    let id = bear(&mut l, 0, 0, false);
    let (mut a, mut p) = player(44, -1);
    let (mut b, mut q) = player(22, 1);
    l.alarm(id, a.owner, p.feet);
    for _ in 0..16 {
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
    }
    assert_eq!(seen(&l, id).bear_stance(), 6);
    for _ in 0..50 {
        l.tick_players(&mut w, [(&b, &q)]);
        l.tick_avatar(&mut w, &mut b, &mut q, false);
        assert_ne!(l.brains[&id].plan.goal, Goal::Pursue);
        assert_ne!(seen(&l, id).mob_signal(), MobSignal::Strike(0));
        assert_eq!(b.vitals.health, 20);
    }
    assert!(l.brains[&id].rearing.is_none());
}

#[test]
fn a_provoked_adult_reaches_a_swimmer_or_walker_after_a_warning() {
    for wet in [false, true] {
        let (mut l, mut w) = arena();
        if wet {
            for x in -2..=8 {
                for z in -2..=2 {
                    w.set(x, Y, z, Block::Water);
                }
            }
        }
        let id = bear(&mut l, 0, 0, false);
        let (mut a, mut p) = player(44, 6);
        l.alarm(id, a.owner, p.feet);
        let mut warning = None;
        let mut hit = None;
        for t in 1..=90 {
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            let e = seen(&l, id);
            if e.bear_warning() {
                warning.get_or_insert(t);
            }
            if a.vitals.health < 20 {
                hit = Some(t);
                break;
            }
        }
        if !wet {
            assert_eq!(hit, Some(34));
        }
        assert!(
            warning.is_some() && hit.is_some_and(|t| t >= warning.unwrap() + 10),
            "wet {wet} warning {warning:?} hit {hit:?}"
        );
    }
}

#[test]
fn polar_contact_needs_overlapping_height_and_both_horizontal_axes_in_reach() {
    let (mut l, _) = arena();
    let id = bear(&mut l, 0, 0, false);
    let e = mob(&l, id);
    let me = e.collision_body().unwrap();
    for (offset, want) in [(1.82, true), (1.85, false)] {
        let [x, y, z] = e.at;
        assert_eq!(me.bite_reaches([x + offset, y, z - offset], 1.8, 0.3), want);
        assert!(!me.bite_reaches([x + offset, y + 1.5, z], 1.8, 0.3));
    }
}

#[test]
fn an_unchallenged_bear_looks_without_a_swipe_and_runs_to_water_while_burning() {
    let (mut l, mut w) = arena();
    let id = bear(&mut l, 0, 0, false);
    let (mut a, mut p) = player(44, -4);
    let mut looks = 0;
    for _ in 0..360 {
        l.entities[0].at = point(0, 0);
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        let e = seen(&l, id);
        if e.aim_yaw().is_some_and(|yaw| yaw.sin() < -0.99) {
            looks += 1;
        }
        assert_ne!(l.brains[&id].plan.goal, Goal::Pursue);
        assert!(!e.bear_warning());
    }
    assert!(looks > 0);
    l.entities[0].at = point(0, 0);
    l.alarm(id, a.owner, p.feet);
    l.burning.insert(id, l.time + 160);
    w.set(3, Y, 0, Block::Water);
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(seen(&l, id).mob_signal(), MobSignal::Flee);
    assert_eq!(l.brains[&id].plan.destination, point(3, 0));
    for _ in 0..25 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(!l.burning.contains_key(&id));
    assert_eq!(l.brains[&id].plan.goal, Goal::Pursue);
}

#[test]
fn a_charging_bear_finishes_outside_the_camera_but_inside_swipe_range() {
    for (x, z) in [(4, 0), (-5, 1), (5, -5), (0, -6)] {
        let (mut l, mut w) = arena();
        let id = bear(&mut l, 0, 0, false);
        let (mut a, mut p) = player(44, x);
        p.feet = point(x, z);
        l.alarm(id, a.owner, p.feet);
        let mut hit = false;
        for _ in 0..62 {
            l.tick_players(&mut w, [(&a, &p)]);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            let e = seen(&l, id);
            let clearance = (p.feet[0] - e.at[0]).hypot(p.feet[2] - e.at[2]);
            assert!(clearance >= 1.72, "{x} {z} {clearance}");
            if a.vitals.health < 20 {
                hit = true;
                break;
            }
        }
        assert!(hit, "{x} {z}");
    }
}

#[test]
fn nursery_checks_body_overlap_on_all_three_axes() {
    for (x, y, z, expected) in [
        (9.049, 0., -9.049, true),
        (9.051, 0., 0., false),
        (0., 0., -9.051, false),
        (0., 5.39, 0., true),
        (0., 5.41, 0., false),
        (0., -4.69, 0., true),
        (0., -4.71, 0., false),
    ] {
        let (mut l, mut w) = arena();
        let id = bear(&mut l, 0, 0, false);
        bear(&mut l, 0, 0, true);
        let (a, p) = player(14, 6);
        let mut found = false;
        for _ in 0..100 {
            l.entities[0].at = point(0, 0);
            l.entities[1].at = [0.5 + x, Y as f32 + y, 0.5 + z];
            l.tick_players(&mut w, [(&a, &p)]);
            if l.brains[&id].plan.goal == Goal::Pursue {
                found = true;
                break;
            }
        }
        assert_eq!(found, expected, "{x}/{y}/{z}");
    }
}

#[test]
fn a_guardian_remembers_one_intruder_without_tracking_through_stone() {
    for duration in [10, 60, 61] {
        let (mut l, mut w) = arena();
        let id = bear(&mut l, 0, 0, false);
        bear(&mut l, -2, 0, true);
        let (a, mut p) = player(14, 6);
        for _ in 0..100 {
            l.entities[0].at = point(0, 0);
            l.tick_players(&mut w, [(&a, &p)]);
            if l.brains[&id].plan.goal == Goal::Pursue {
                break;
            }
        }
        let focus = Some(brain::Focus::Player(14));
        assert_eq!(l.brains[&id].plan.focus, focus);
        l.entities[1].health = 0;
        for y in Y..Y + 4 {
            w.set(2, y, 0, Block::Stone);
        }
        p.feet = point(13, 0);
        for t in 1..=duration {
            l.entities[0].at = point(0, 0);
            l.tick_players(&mut w, [(&a, &p)]);
            let plan = l.brains[&id].plan;
            if t <= 60 {
                assert_eq!(plan.goal, Goal::Investigate);
                assert_eq!(plan.destination, point(6, 0));
                assert_eq!(plan.focus, focus);
            } else {
                assert_eq!(plan.focus, None);
            }
            if t == 9 {
                l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            }
        }
        for y in Y..Y + 4 {
            w.set(2, y, 0, Block::Air);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.brains[&id].plan.goal == Goal::Pursue, duration <= 60);
    }
}
