use super::*;
use Creature::{Creeper, Pig};
use brain::Focus;
use std::f32::consts::{FRAC_PI_2, PI};

fn hand(owner: u64, x: i32, held: u16) -> (Explorer, Player) {
    let (mut a, p) = player(owner, x);
    a.pack.items.belt[0] = Some(Stack::one(held));
    (a, p)
}

fn view(l: &Life, id: u64) -> ActorView {
    l.visible(point(0, 0))
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
}

fn reload(l: &mut Life) {
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}

fn angle(actual: Option<f32>, expected: f32) {
    let diff = actual.unwrap() - expected;
    assert!(
        diff.sin().atan2(diff.cos()).abs() < 0.014,
        "{actual:?} expected {expected}"
    );
}

#[test]
fn food_and_a_steering_stick_lure_pigs_but_only_food_is_edible() {
    for (item, edible) in [
        (585, true),
        (659, true),
        (685, true),
        (296, false),
        (661, false),
        (crate::alchemy::GOLDEN_CARROT, false),
        (643, false),
    ] {
        assert_eq!(Pig.accepts_food(item), edible, "{item}");
        let (mut l, mut w) = arena();
        let id = add(&mut l, Pig, 0, 0);
        let (a, p) = hand(12, 4, item);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            view(&l, id).mob_signal() == MobSignal::Follow,
            edible || item == 643,
            "{item}"
        );
    }
    assert!(Creature::Cow.accepts_food(296));
}

#[test]
fn temptation_respects_sneak_and_three_dimensional_range_but_can_path_around_cover() {
    for (sneak, x, rise, found) in [
        (false, 10., 0., true),
        (false, 10.001, 0., false),
        (true, 8., 0., true),
        (true, 8.001, 0., false),
        (false, 8., 6., true),
        (false, 8., 6.001, false),
    ] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Pig, 0, 0);
        let (a, mut p) = hand(4, 0, 585);
        p.feet[0] += x;
        p.feet[1] += rise;
        p.sneaking = sneak;
        for y in Y..Y + 4 {
            w.set(2, y, 0, Block::Stone);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            l.brains[&id].plan.focus,
            found.then_some(Focus::Player(4)),
            "{sneak} {x} {rise}"
        );
    }
}

#[test]
fn food_lost_and_reoffered_waits_but_switching_to_the_stick_can_resume_immediately() {
    for item in [585, 643] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Pig, 0, 0);
        let (mut a, p) = hand(4, 2, 585);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(view(&l, id).mob_signal(), MobSignal::Follow);
        a.pack.items.belt[0] = None;
        for elapsed in 0..=100 {
            if elapsed == 1 {
                a.pack.items.belt[0] = Some(Stack::one(item));
            }
            if elapsed == 50 {
                reload(&mut l);
            }
            l.tick_players(&mut w, [(&a, &p)]);
            let active = elapsed == 100 || item == 643 && elapsed > 0;
            assert_eq!(
                l.brains[&id].plan.focus,
                active.then_some(Focus::Player(4)),
                "{item} {elapsed}"
            );
        }
    }
}

#[test]
fn pig_turns_on_the_short_arc_and_uses_both_eye_heights() {
    for young in [false, true] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Pig, 0, 0);
        if young {
            l.entities[0].body = Body::Young(Pig);
        }
        let (a, mut p) = hand(1, 2, 585);
        l.tick_players(&mut w, [(&a, &p)]);
        let initial = view(&l, id);
        angle(initial.aim_yaw(), FRAC_PI_2);
        let height = if young { 0.40625 } else { 0.765 };
        angle(initial.aim_pitch(), (1.62f32 - height).atan2(2.));
        p.feet = above(point(0, -2), 3.);
        l.tick_players(&mut w, [(&a, &p)]);
        let turn = view(&l, id);
        angle(turn.aim_yaw(), PI / 12.);
        assert!(turn.aim_pitch().unwrap() > initial.aim_pitch().unwrap());
        assert!(turn.aim_pitch().unwrap() - initial.aim_pitch().unwrap() < 41_f32.to_radians());
        reload(&mut l);
        l.tick_players(&mut w, [(&a, &p)]);
        angle(view(&l, id).aim_yaw(), 0.);
        angle(view(&l, id).aim_pitch(), 40_f32.to_radians());
    }
}

#[test]
fn only_the_riders_stick_can_override_the_nearby_bait() {
    for (steering, off) in [(true, false), (true, true), (false, false)] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Pig, 0, 0);
        l.entities[0].form = Form::breed(Pig, 2, 1);
        let (mut rider, mut p) = hand(9, 0, 643);
        if off {
            rider.gear.offhand = rider.pack.items.belt[0].take();
        } else if !steering {
            rider.pack.items.belt[0] = None;
        }
        p.yaw = FRAC_PI_2;
        p.pitch = 0.4;
        let (other, q) = hand(1, -4, 585);
        for tick in 1..=4 {
            l.saddles.insert(id, Some((9, l.time)));
            if tick == 3 {
                reload(&mut l);
            }
            l.tick_players(&mut w, [(&other, &q), (&rider, &p)]);
            let pig = view(&l, id);
            assert!(pig.saddled());
            assert_eq!((pig.form.coat(), pig.form.voice()), (2, 1));
            assert_eq!(pig.mob_signal(), MobSignal::Follow);
            if steering {
                angle(pig.aim_yaw(), FRAC_PI_2);
                angle(pig.aim_pitch(), 0.2);
                assert!(pig.at[0] > 0.5);
            } else {
                angle(pig.aim_yaw(), -FRAC_PI_2);
                assert!(pig.at[0] < 0.5);
            }
        }
    }
}

#[test]
fn pig_priority_is_panic_then_mate_then_temptation_then_parent() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Pig, 0, 0);
    let adult = add(&mut l, Pig, 5, 0);
    l.entities[0].body = Body::Young(Pig);
    let (a, p) = hand(3, -4, 585);
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(3)));
    l.entities[0].body = Body::Creature(Pig);
    for parent in [id, adult] {
        l.environment.love.insert(parent, l.time + 600);
    }
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.brains[&id].plan.goal, Goal::Court);
    l.alarm(id, 3, p.feet);
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(view(&l, id).mob_signal(), MobSignal::Flee);
    assert!(view(&l, id).aim_yaw().is_some());
}

#[test]
fn piglet_coat_inherits_from_a_parent_and_voice_is_independent() {
    let variants: BTreeSet<_> = (0..6)
        .map(|roll| {
            let pig = family::piglet(
                Form::breed(Creature::Pig, 1, 1),
                Form::breed(Creature::Pig, 2, 2),
                roll,
            );
            (pig.coat(), pig.voice())
        })
        .collect();
    assert_eq!(
        variants,
        BTreeSet::from([(1, 0), (2, 0), (1, 1), (2, 1), (1, 2), (2, 2)])
    );
    let (mut l, mut w) = arena();
    for x in [1, 3] {
        let id = add(&mut l, Pig, x, 0);
        l.entities.last_mut().unwrap().form = if x == 1 {
            Form::breed(Pig, 1, 1)
        } else {
            Form::breed(Pig, 2, 2)
        };
        l.environment.love.insert(id, l.time + 600);
    }
    ticks(&mut l, &mut w, point(9, 0), 25);
    reload(&mut l);
    ticks(&mut l, &mut w, point(9, 0), 25);
    let baby = l
        .entities
        .iter()
        .find(|e| matches!(e.body, Body::Young(Pig)))
        .unwrap();
    assert!(variants.contains(&(baby.form.coat(), baby.form.voice())));
}

#[test]
fn ordinary_watch_is_limited_to_visible_nearby_players_and_does_not_start_a_chase() {
    for (distance, wall, watch) in [(6., false, true), (6.001, false, false), (6., true, false)] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Pig, 0, 0);
        let (a, mut p) = player(2, 0);
        p.feet[0] += distance;
        if wall {
            for y in Y..=Y + 2 {
                w.set(2, y, 0, Block::Stone);
            }
        }
        // Use a known attention roll, separating it from the independent
        // idle-look draw so that absence is observable.
        let tick = (1..10000u64)
            .find(|t| {
                let draw = mix(w.seed() ^ id.rotate_left(31) ^ t);
                (t ^ id).is_multiple_of(2)
                    && draw.is_multiple_of(50)
                    && !(draw >> 12).is_multiple_of(50)
            })
            .unwrap();
        l.time = tick - 1;
        l.tick_players(&mut w, [(&a, &p)]);
        let pig = view(&l, id);
        assert_eq!(pig.mob_signal(), MobSignal::Rest);
        assert_eq!(pig.aim_yaw().is_some(), watch, "{distance} {wall}");
        assert_eq!(l.brains[&id].plan.focus, None);
        if watch {
            angle(pig.aim_yaw(), FRAC_PI_2);
            reload(&mut l);
            for y in Y..=Y + 2 {
                w.set(2, y, 0, Block::Stone);
            }
            l.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(view(&l, id).aim_yaw(), None);
        }
    }
}

#[test]
fn first_eligible_player_is_chosen_by_distance_then_identity_regardless_of_observer_order() {
    for reverse in [true, false] {
        for kind in [Pig, Creeper] {
            let (mut l, mut w) = arena();
            let id = add(&mut l, kind, 0, 0);
            let (a, p) = hand(34, 4, 585);
            let (b, q) = hand(13, -4, 585);
            let mut nearby = [(&a, &p), (&b, &q)];
            if reverse {
                nearby.reverse();
            }
            l.tick_players(&mut w, nearby);
            assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(13)));
            angle(view(&l, id).aim_yaw(), -FRAC_PI_2);
        }
    }
}

#[test]
fn natural_and_forced_fuses_survive_reloads_without_early_damage_or_second_explosions() {
    for charged in [false, true] {
        for forced in [false, true] {
            let (mut l, mut w) = arena();
            let id = add(&mut l, Creeper, 0, 0);
            if charged {
                l.creepers.entry(id).or_default().powered = true;
            }
            let (mut a, p) = player(17, 2);
            if forced {
                assert!(l.light_creeper(0));
                assert!(!l.light_creeper(0));
                a.mode = crate::progress::Mode::Creative;
            }
            for n in u8::from(forced)..30 {
                l.tick_players(&mut w, [(&a, &p)]);
                if matches!(n, 0 | 13 | 29) {
                    reload(&mut l);
                }
                let e = view(&l, id);
                assert_eq!(e.mob_signal(), MobSignal::Fuse(n));
                assert_eq!(e.powered(), charged);
                if !forced {
                    angle(e.aim_yaw(), FRAC_PI_2);
                }
                assert_eq!(e.at, point(0, 0));
                assert_eq!(w.get(0, Y - 1, 0), Block::Stone);
            }
            l.tick_players(&mut w, [(&a, &p)]);
            assert!(!l.entities.iter().any(|e| e.id == id));
            assert!(l.charge(id).fuse_ticks == 0);
            reload(&mut l);
            l.tick_players(&mut w, [(&a, &p)]);
            assert!(!l.entities.iter().any(|e| e.id == id));
        }
    }
}

#[test]
fn fuse_starts_inside_three_and_continues_through_seven() {
    for (d, armed) in [(2.999, true), (3., false)] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Creeper, 0, 0);
        let mut target = point(0, 0);
        target[0] += d;
        l.tick(&mut w, &[target]);
        assert_eq!(view(&l, id).mob_signal() == MobSignal::Fuse(0), armed);
    }
    for (d, progress) in [(7., 10), (7.001, 8)] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Creeper, 0, 0);
        ticks(&mut l, &mut w, point(2, 0), 9);
        let mut target = point(0, 0);
        target[0] += d;
        l.tick(&mut w, &[target]);
        assert_eq!(view(&l, id).mob_signal(), MobSignal::Fuse(9));
        l.tick(&mut w, &[target]);
        assert_eq!(view(&l, id).mob_signal(), MobSignal::Fuse(progress));
        assert_eq!(mob(&l, id).at, point(0, 0));
        l.tick(&mut w, &[target]);
        assert_eq!(mob(&l, id).at[0] > point(0, 0)[0], d > 7.);
    }
}

#[test]
fn natural_charge_finishes_before_rechecking_sight_and_range() {
    for age in [8, 28, 29] {
        for loss in ["wall", "slab", "far", "outside", "distant"] {
            let (mut l, mut w) = arena();
            let id = add(&mut l, Creeper, 0, 0);
            let (a, mut p) = player(1, 2);
            for _ in 0..=age {
                l.tick_players(&mut w, [(&a, &p)]);
            }
            assert_eq!(view(&l, id).mob_signal(), MobSignal::Fuse(age));
            reload(&mut l);
            match loss {
                "wall" => {
                    for y in Y..Y + 3 {
                        w.set(1, y, 0, Block::Obsidian);
                    }
                }
                "slab" => {
                    w.set(1, Y + 1, 0, Block::Slab);
                }
                "outside" => p.feet[0] = point(0, 0)[0] + 16.001,
                "distant" => p.feet[0] = point(0, 0)[0] + 20.,
                _ => p.feet[0] = point(0, 0)[0] + 7.001,
            }
            l.tick_players(&mut w, [(&a, &p)]);
            if age == 29 {
                assert_eq!(l.blasts().len(), 1, "{loss}");
                assert!(!l.entities.iter().any(|e| e.id == id));
            } else {
                assert_eq!(view(&l, id).mob_signal(), MobSignal::Fuse(age + 1));
            }
            l.tick_players(&mut w, [(&a, &p)]);
            assert!(l.blasts().is_empty(), "{loss}, {age}");
            if age < 29 {
                assert_eq!(view(&l, id).mob_signal(), MobSignal::Fuse(age), "{loss}");
            }
        }
    }
}

#[test]
fn natural_charge_cannot_transfer_on_the_last_tick() {
    for loss in ["reassigned", "creative", "asleep", "absent"] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Creeper, 0, 0);
        let (mut a, p) = player(1, 2);
        for _ in 0..30 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert_eq!(view(&l, id).mob_signal(), MobSignal::Fuse(29));
        reload(&mut l);
        match loss {
            "reassigned" => a.owner = 2,
            "creative" => a.mode = crate::progress::Mode::Creative,
            "asleep" => l.tick(&mut w, &[point(80, 0)]),
            _ => {}
        }
        if loss == "absent" {
            l.tick(&mut w, &[point(20, 0)]);
        } else {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        let expected = if loss == "asleep" { 0 } else { 28 };
        assert_eq!(
            view(&l, id).mob_signal(),
            MobSignal::Fuse(expected),
            "{loss}"
        );
        assert_eq!(w.get(0, Y - 1, 0), Block::Stone);
        if loss == "reassigned" || loss == "absent" {
            a.owner = 2;
            for _ in 0..28 {
                l.tick_players(&mut w, [(&a, &p)]);
            }
            assert_eq!(view(&l, id).mob_signal(), MobSignal::Rest);
            l.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(view(&l, id).mob_signal(), MobSignal::Fuse(0));
        }
    }
}

#[test]
fn a_skeleton_hitting_a_creeper_can_provoke_it_without_a_vulnerable_player() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Creeper, 0, 0);
    let shooter = add(&mut l, Creature::Skeleton, -2, 0);
    let (mut a, p) = player(55, 9);
    a.mode = crate::progress::Mode::Creative;
    l.entity(
        above(point(-1, 0), 1.),
        Body::Missile {
            velocity: [1.4, 0., 0.],
            arrow: true,
        },
        1,
    );
    let arrow = l.entities.last().unwrap().id;
    l.arrow_flights.insert(
        arrow,
        arrows::flight::Flight {
            source: Some((shooter, Creature::Skeleton)),
            ..Default::default()
        },
    );
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(mob(&l, id).health < 20);
    assert_eq!(l.brains[&id].plan.focus, Some(Focus::Creature(shooter)));
    assert_eq!(view(&l, id).mob_signal(), MobSignal::Fuse(0));
    reload(&mut l);
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(view(&l, id).mob_signal(), MobSignal::Fuse(1));
}

#[test]
fn steering_boost_spends_seven_once_and_preserves_the_curve_and_seat_across_a_restart() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Pig, 0, 0);
    let (mut a, mut p) = hand(12, 0, 643);
    a.mount = Some(Ride::Pig(id));
    l.saddles.insert(id, Some((12, l.time)));
    p.yaw = FRAC_PI_2;
    l.tick_players(&mut w, [(&a, &p)]);
    let input = Aim {
        feet: p.feet,
        ..aim(0.)
    };
    let start = l.time;
    for _ in 0..2 {
        l.act(&mut w, &mut a, input, false, Some(Command::Use));
    }
    assert_eq!(a.pack.items.belt[0].unwrap().damage(), 7);
    let end = l.brains[&id].boost_until;
    let duration = end - start;
    assert!((140..=700).contains(&duration));
    reload(&mut l);
    let b = &l.brains[&id];
    assert_eq!(b.boost_start, Some(start));
    let near = |x: f32, y: f32| assert!((x - y).abs() < 0.001, "{x} {y}");
    near(b.ridden_pace(start), 0.121);
    near(b.ridden_pace(start + duration / 2), 0.26015);
    near(
        b.ridden_pace(start + duration / 4),
        b.ridden_pace(end - duration / 4),
    );
    near(b.ridden_pace(end), 0.121);
    let mut legacy = serde_json::to_value(b).unwrap();
    legacy.as_object_mut().unwrap().remove("boost_start");
    legacy.as_object_mut().unwrap().remove("attention");
    let b: Brain = serde_json::from_value(legacy).unwrap();
    near(b.ridden_pace(start + 1), 0.24);
    near(b.ridden_pace(end), 0.121);
    l.time = start + duration / 2 - 1;
    l.saddles.insert(id, Some((12, l.time)));
    let before = mob(&l, id).at;
    l.tick_players(&mut w, [(&a, &p)]);
    let pose = view(&l, id);
    near(pose.at[0] - before[0], 0.26015);
    angle(pose.aim_yaw(), p.yaw);
    let travel = l.act(&mut w, &mut a, input, false, None);
    assert_eq!(travel.teleport, Some(above(pose.at, 1.)));
}

#[test]
fn the_final_use_returns_a_rod_and_creative_riders_pay_no_wear() {
    for (remaining, free) in [(1, false), (6, false), (7, false), (6, true)] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Pig, 0, 0);
        let (mut a, p) = hand(13, 0, 643);
        let mut stick = Stack::one(643);
        stick.meta = u64::from(stick.durability().unwrap().remaining - remaining);
        a.pack.items.belt[0] = Some(stick);
        if free {
            a.mode = crate::progress::Mode::Creative;
        }
        a.mount = Some(Ride::Pig(id));
        l.saddles.insert(id, Some((13, l.time)));
        l.tick_players(&mut w, [(&a, &p)]);
        l.act(
            &mut w,
            &mut a,
            Aim {
                feet: p.feet,
                ..aim(0.)
            },
            false,
            Some(Command::Use),
        );
        assert!(l.brains[&id].boost_until > l.time);
        assert_eq!(a.journal.used[&643], 1);
        assert_eq!(
            a.pack.items.belt[0],
            Some(if !free { Stack::one(346) } else { stick })
        );
    }
}

#[test]
fn a_rider_cannot_be_driven_into_a_low_ceiling_even_with_an_active_boost() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Pig, 0, 0);
    let (mut a, mut p) = hand(12, 0, 643);
    a.mount = Some(Ride::Pig(id));
    p.yaw = FRAC_PI_2;
    w.set(1, Y + 2, 0, Block::Stone);
    for n in 0..=10 {
        l.saddles.insert(id, Some((a.owner, l.time)));
        l.tick_players(&mut w, [(&a, &p)]);
        let pig = view(&l, id);
        assert!(pig.at[0] + 0.29 <= 1.);
        angle(pig.aim_yaw(), p.yaw);
        if n == 0 {
            let b = l.brains.get_mut(&id).unwrap();
            b.boost_start = Some(0);
            b.boost_until = 200;
            l.time = 100;
            reload(&mut l);
        }
    }
    w.set(1, Y + 2, 0, Block::Air);
    for _ in 0..3 {
        l.saddles.insert(id, Some((a.owner, l.time)));
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(mob(&l, id).at[0] > 1.);
}

#[test]
fn a_legacy_natural_charge_needs_its_original_player_to_finish() {
    for (planned, owner, explodes) in [(Some(7), 7, true), (Some(7), 8, false), (None, 8, false)] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Creeper, 0, 0);
        let (a, p) = player(7, 2);
        l.tick_players(&mut w, [(&a, &p)]);
        let b = l.brains.get_mut(&id).unwrap();
        b.plan.focus = planned.map(Focus::Player);
        b.attention = None;
        l.creepers.clear();
        l.legacy_fuses.insert(id, 29);
        l.prepare_creepers(true).unwrap();
        // A later AI plan cannot transfer an already primed charge.
        l.brains.get_mut(&id).unwrap().plan.focus = Some(Focus::Player(8));
        reload(&mut l);
        l.prepare_creepers(false).unwrap();
        let (a, mut p) = player(owner, 0);
        p.feet[0] += 6.9;
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(!l.entities.iter().any(|e| e.id == id), explodes);
    }
}

#[test]
fn sight_memory_tracks_the_last_known_point_without_tracking_a_hidden_player() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Creeper, 0, 0);
    let (a, mut p) = player(2, 2);
    let (b, q) = player(3, -2);
    l.tick_players(&mut w, [(&a, &p)]);
    let last = p.feet;
    for y in Y..=Y + 2 {
        w.set(1, y, 0, Block::Stone);
    }
    p.feet[0] += 2.;
    for i in 1..=60 {
        if i == 30 {
            reload(&mut l);
        }
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        assert_eq!(l.brains[&id].plan.focus, None);
        assert_eq!(l.brains[&id].last_seen.map(|(feet, _)| feet), Some(last));
        // The swell goal holds position through the first two ticks
        // of a retreat, then investigates the last visible place.
        let expected = if i <= 2 { point(0, 0) } else { last };
        assert_eq!(l.brains[&id].plan.destination, expected);
    }
    l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(3)));
    assert_eq!(view(&l, id).mob_signal(), MobSignal::Fuse(0));
}

#[test]
fn a_sneaking_or_invisible_observer_needs_to_get_closer_unless_wearing_visible_armor() {
    for (kind, limit, armor, sneak) in [
        (Pig, 2., 0, false),
        (Pig, 3.5, 2, false),
        (Pig, 5.6, 4, true),
        (Creeper, 2., 0, false),
        (Creeper, 5.6, 2, false),
        (Creeper, 8.96, 4, true),
    ] {
        for (d, found) in [(limit - 0.001, true), (limit + 0.001, false)] {
            let (mut l, mut w) = arena();
            let id = add(&mut l, kind, 0, 0);
            let (mut a, mut p) = hand(7, 0, 585);
            p.sneaking = sneak;
            p.feet[0] += d;
            a.apply(crate::alchemy::Dose {
                effect: crate::alchemy::Effect::Invisibility,
                ticks: 100,
                amplifier: 0,
                splash: false,
            });
            for (i, slot) in a.gear.armor.iter_mut().enumerate().take(armor) {
                *slot = Some(Stack::one(306 + i as u16));
            }
            l.tick_players(&mut w, [(&a, &p)]);
            assert_eq!(
                l.brains[&id].plan.focus,
                found.then_some(Focus::Player(7)),
                "{kind:?} {d}"
            );
        }
    }
}

#[test]
fn a_pig_tracks_the_crouched_eye_and_drops_an_inactive_observer() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Pig, 0, 0);
    let (mut a, mut p) = hand(7, 2, 585);
    p.sneaking = true;
    l.tick_players(&mut w, [(&a, &p)]);
    angle(view(&l, id).aim_pitch(), (1.5f32 - 0.765).atan2(2.));
    a.vitals.health = 0;
    l.tick_players(&mut w, [(&a, &p)]);
    assert_eq!(l.brains[&id].plan.focus, None);
    assert_ne!(view(&l, id).mob_signal(), MobSignal::Follow);
}

#[test]
fn boosts_reach_both_limits_without_overwriting_an_active_timer() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Pig, 0, 0);
    let (a, p) = hand(11, 0, 643);
    l.tick_players(&mut w, [(&a, &p)]);
    let brain = l.brains.get_mut(&id).unwrap();
    let mut durations = std::collections::BTreeSet::new();
    for draw in 1..=8192 {
        let now = brain.boost_until;
        assert!(brain.start_boost(draw, now));
        let end = brain.boost_until;
        durations.insert(end - now);
        assert!(!brain.start_boost(draw + 1, end - 1));
        assert_eq!((brain.boost_start, brain.boost_until), (Some(now), end));
    }
    assert_eq!(durations, (140..=700).collect());
}
