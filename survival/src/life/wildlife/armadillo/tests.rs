use super::*;
use crate::{
    alchemy::{Delivery, Effect, Formula, Grade, Kind, SPECTRAL},
    progress::Goal::ShootArrow,
};
use rustcraft_voxel::player::Player;

const HOME: Point = [5.5, 111., 5.5];
fn pen(young: bool) -> (Life, World, u64) {
    let mut w = World::new(64);
    for x in 0..16 {
        for z in 0..16 {
            w.set(x, 110, z, Block::Grass);
            for y in 111..116 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    l.entity(
        HOME,
        if young {
            Body::Young(Armadillo)
        } else {
            Body::Creature(Armadillo)
        },
        12,
    );
    let id = l.entities[0].id;
    (l, w, id)
}
fn step(l: &mut Life, w: &mut World, p: &Observer) {
    l.time += 1;
    l.wildlife_step(w, &[*p]);
}
fn load(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}
fn runner(d: f32) -> Observer {
    let mut p = Observer::at([HOME[0] + d, 111., 5.5]);
    p.position_only = false;
    p.startling = true;
    p.owner = 9;
    p
}
#[test]
fn the_runner_freezes_both_ages_until_a_complete_opening_after_reload() {
    for young in [false, true] {
        let (mut l, mut w, id) = pen(young);
        l.time = 19 - id % 20;
        let mut p = runner(5.);
        for t in 0..=80 {
            step(&mut l, &mut w, &p);
            p.startling = false;
            let expected = match t {
                0..=10 => Roll::Closing,
                11..=49 => Roll::Closed,
                50..=79 => Roll::Opening,
                _ => Roll::Open,
            };
            assert_eq!(l.entities[0].form.armor().roll, expected, "{t}");
            if expected != Roll::Open {
                assert_eq!(l.entities[0].at, HOME);
            }
            if matches!(t, 3 | 21 | 55) {
                l = load(&l);
            }
        }
    }
}

fn archer(owner: u64, feet: Point) -> (Explorer, Player) {
    let mut player = Player::new(owner);
    player.feet = feet;
    (
        Explorer {
            owner,
            ..Default::default()
        },
        player,
    )
}

fn tipped(l: &mut Life, owner: u64, grade: Grade) {
    let shot = l.launch_projectile([3.5, 111.3, 5.5], [2.5, 0., 0.], 262, Some(owner));
    l.alchemy.payloads.insert(
        shot,
        Formula::find(Kind::Harming, grade)
            .unwrap()
            .stack(Delivery::Tipped),
    );
}

fn face([x, y, z]: Point) -> Aim {
    Aim {
        feet: [x, y, z + 2.],
        direction: [0., -0.57346237, -0.8192319],
        slot: 0,
        hit: None,
        can_place: false,
    }
}

#[test]
fn a_following_arrow_competes_with_the_sword_hit_after_shell_reduction() {
    for (raw, accepted) in [(5u8, false), (7, true)] {
        let (mut l, mut w, id) = pen(false);
        let aim = face(HOME);
        let (mut a, p) = archer(17, aim.feet);
        let (mut b, q) = archer(33, [5.5, 111., 3.5]);
        l.alarm(id, a.owner, p.feet);
        a.pack.items.belt[0] = Some(Stack::one(272));
        assert!(l.attack(&mut w, aim, 272, &mut a, 0));
        assert_eq!(l.entities[0].health, 10);
        let mut l = load(&l);
        let [x, y, z] = l.entities[0].at;
        l.launch_projectile(
            [x, y + 0.3, z - 2.],
            [0., 0., f32::from(raw) / 2.],
            262,
            Some(b.owner),
        );
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        l.deliver_progress(&mut a);
        l.deliver_progress(&mut b);
        assert!(!a.journal.has(ShootArrow));
        assert_eq!(b.journal.has(ShootArrow), accepted);
        assert_eq!(
            l.entities.iter().find(|e| e.id == id).unwrap().health,
            10 - u16::from(accepted)
        );
    }
}

#[test]
fn a_second_archer_must_exceed_the_first_hit_after_the_shell_closes() {
    // A four-point hit starts recovery while the animal is open.
    // Incoming 5, 9, 10 and 11 now mean 2, 4, 4.5 and 5 respectively.
    for (raw, accepted, hp) in [(5u8, false, 8), (9, false, 8), (10, true, 8), (11, true, 7)] {
        let (mut l, mut w, id) = pen(false);
        let (mut a, p) = archer(17, [3.5, 111., 5.5]);
        let (mut b, q) = archer(33, [5.5, 111., 3.5]);
        l.launch_projectile([3.5, 111.3, 5.5], [2., 0., 0.], 262, Some(a.owner));
        let shot = l.launch_projectile(
            [5.5, 111.3, 3.5],
            [0., 0., f32::from(raw) / 2.],
            262,
            Some(b.owner),
        );
        l.alchemy.payloads.insert(shot, Stack::one(SPECTRAL));
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        let mut l = load(&l);
        l.deliver_progress(&mut a);
        l.deliver_progress(&mut b);
        assert!(a.journal.has(ShootArrow));
        assert_eq!(b.journal.has(ShootArrow), accepted, "second shot {raw}");
        assert_eq!(l.entities.iter().find(|e| e.id == id).unwrap().health, hp);
        assert_eq!(l.alchemy.active(id, Effect::Glowing).is_some(), accepted);
        assert_eq!(
            l.recent_hits.credited_player(id, l.time),
            Some(if accepted { b.owner } else { a.owner })
        );
    }
}

#[test]
fn a_tipped_arrow_can_close_the_shell_before_its_magic_and_keep_half_a_point_across_reload() {
    for (raw, lead, accepted) in [
        (12u8, false, false),
        (13, false, true),
        (5, true, false),
        (6, true, true),
    ] {
        let (mut l, mut w, id) = pen(false);
        let (mut a, p) = archer(17, [3.5, 111., 5.5]);
        let (mut b, q) = archer(33, [5.5, 111., 3.5]);
        tipped(&mut l, a.owner, Grade::Strong);
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        let mut l = load(&l);
        l.deliver_progress(&mut a);
        assert!(a.journal.has(ShootArrow));
        let animal = l.entities.iter().find(|e| e.id == id).unwrap();
        // Five from the shaft, then only half a point from Harming II.
        assert_eq!(animal.health, 7);
        assert!(animal.rolled_up() && l.alchemy.shells[&id].half);
        let [x, y, z] = animal.at;
        if lead {
            let aim = face([x, y, z]);
            a.pack.items.belt[0] = Some(Stack::one(420));
            assert!(l.handle_lead(&mut w, &mut a, aim, None, false));
            l = load(&l);
            assert!(!l.entities.iter().find(|e| e.id == id).unwrap().rolled_up());
        }
        l.launch_projectile(
            [x, y + 0.3, z - 2.],
            [0., 0., f32::from(raw) / 2.],
            262,
            Some(b.owner),
        );
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        l.deliver_progress(&mut b);
        assert_eq!(b.journal.has(ShootArrow), accepted);
        assert_eq!(l.alchemy.shells[&id].half, !accepted);
        assert_eq!(
            l.entities.iter().find(|e| e.id == id).unwrap().health,
            7 - u16::from(accepted)
        );
    }
}

#[test]
fn swimming_prevents_curling_up_between_an_arrow_and_its_coating() {
    let (mut l, mut w, id) = pen(false);
    w.set(5, 111, 5, Block::Water);
    let (mut a, p) = archer(17, [3.5, 111., 5.5]);
    tipped(&mut l, a.owner, Grade::Base);
    l.tick_players(&mut w, [(&a, &p)]);
    l.deliver_progress(&mut a);
    assert!(a.journal.has(ShootArrow));
    let animal = l.entities.iter().find(|e| e.id == id).unwrap();
    assert!(!animal.rolled_up());
    assert_eq!(animal.health, 6);
}

#[test]
fn a_mixed_pair_of_hits_compares_the_effective_damage_at_each_posture() {
    let (mut l, _, id) = pen(false);
    let open = l.entities[0].clone();
    l.alarm(id, 9, HOME);
    let closed = &l.entities[0];
    let hits = [&open, closed].into_iter().flat_map(|e| {
        (1..=16u8).chain([254, 255]).map(move |raw| {
            let points = f32::from(raw);
            (
                e,
                raw,
                if e.rolled_up() {
                    (points - 1.) / 2.
                } else {
                    points
                },
            )
        })
    });
    for (first, a, x) in hits.clone() {
        for (next, b, y) in hits.clone() {
            for tick in [0, 9, 10] {
                let mut alchemy = splash::Alchemy::default();
                let mut recovery = BTreeMap::new();
                let hit = alchemy.creature_hit(&mut recovery, first, 0, a);
                let first_loss = alchemy.damage(first, hit);
                let impact = alchemy.accepted_impact(&mut recovery, next, tick, b);
                let fresh = tick >= 10;
                assert_eq!(impact.is_some(), fresh || y > x);
                let extra = impact.map_or(0, |(amount, starts)| {
                    assert_eq!(starts, fresh);
                    alchemy.damage(next, amount)
                });
                let total = if fresh { x + y } else { x.max(y) };
                assert_eq!(first_loss + extra, total as u16);
                assert_eq!(alchemy.shells[&id].half, total.fract() != 0.);
            }
        }
    }
}

#[test]
fn reduced_hits_keep_half_points_across_restart() {
    for young in [true, false] {
        let (mut l, _, id) = pen(young);
        for (raw, loss) in [(3, 3), (1, 0), (2, 0), (2, 1), (5, 2)] {
            let e = &mut l.entities[0];
            let damage = l.alchemy.damage(e, raw);
            assert_eq!(damage, loss);
            e.health -= damage;
            l.alarm(id, 9, HOME);
            assert!(l.entities[0].rolled_up());
            assert_eq!(
                l.entities[0].form.armor().deflected,
                l.entities[0].health < 9 || raw != 3
            );
            l = load(&l);
        }
    }
}

#[test]
fn brushing_an_adult_works_four_times_even_when_closed_and_never_on_a_baby() {
    for young in [false, true] {
        let (mut l, _, id) = pen(young);
        let mut a = Explorer::default();
        a.pack.items.belt.fill(Some(Stack::one(679)));
        for n in 1..=4 {
            if n == 2 {
                l.alarm(id, 9, HOME);
            }
            assert!(l.pet_use(&mut a, 0, 0, 679));
            let wear = if young { 0 } else { 16 * n };
            assert_eq!(
                a.pack.items.belt[0].map(|s| s.damage()),
                (wear < 64).then_some(wear)
            );
            let count = l
                .entities
                .iter()
                .filter_map(|e| {
                    if let Body::Drop(s) = e.body {
                        Some(s.count as u16)
                    } else {
                        None
                    }
                })
                .sum::<u16>();
            assert_eq!(count, if young { 0 } else { n });
            assert_eq!(l.entities[0].form.armor().brushed, !young);
            assert_eq!(a.journal.has(crate::progress::Goal::BrushArmadillo), !young);
            l = load(&l);
        }
    }
}

fn count(l: &Life) -> usize {
    l.entities
        .iter()
        .filter_map(|e| {
            if let Body::Drop(s) = e.body
                && s.id == SCUTE
            {
                Some(s.count as usize)
            } else {
                None
            }
        })
        .sum()
}

#[test]
fn powered_brush_spends_only_for_the_first_live_adult_after_restart() {
    for (young, damage, expected) in [
        (false, 47, Some((679, 63))),
        (false, 48, None),
        (true, 48, Some((679, 48))),
    ] {
        let (mut l, mut w, _) = pen(young);
        l.entity(HOME, l.entities[0].body, 12);
        let outlet = [5, 111, 6];
        let switch = [5, 112, 6];
        for (cell, block) in [(outlet, Block::Dispenser), (switch, Block::Lever)] {
            w.set(cell[0], cell[1], cell[2], block);
            l.machines.edit(&mut w, cell, [0., 0., -1.], [0, -1, 0]);
        }
        assert!(l.machines.load_dispenser(&mut w, outlet, 679, damage, 1));
        l.machines.interact(&mut w, switch, 0);
        for n in 0..8 {
            l.tick(&mut w, &[[5.5, 111., 11.5]]);
            if n == 1 {
                l = load(&l);
            }
        }
        assert_eq!(l.machines.take_dispenser_if(outlet, |_, _| true), expected);
        assert_eq!(count(&l), usize::from(!young));
    }
}

#[test]
fn shedding_is_an_active_timer_only_paid_for_adults() {
    for young in [true, false] {
        let (mut l, mut w, id) = pen(young);
        let mut p = runner(5.);
        p.startling = false;
        step(&mut l, &mut w, &p);
        assert!((5999..11999).contains(&l.alchemy.shells[&id].shed_in.unwrap()));
        l.alchemy.shells.get_mut(&id).unwrap().shed_in = Some(1);
        l = load(&l);
        l.wildlife_step(&mut w, &[]);
        assert_eq!(count(&l), 0);
        step(&mut l, &mut w, &p);
        assert_eq!(count(&l), usize::from(!young));
        assert_eq!(l.entities[0].form.armor().shed, !young);
        if young {
            l.entities[0].body = Body::Creature(Armadillo);
            step(&mut l, &mut w, &p);
        }
        assert!((6000..12000).contains(&l.alchemy.shells[&id].shed_in.unwrap()));
        l = load(&l);
        for t in 1..=9 {
            step(&mut l, &mut w, &p);
            assert_eq!(l.entities[0].form.armor().shed, t < 8);
            assert_eq!(count(&l), 1);
        }
    }
}

#[test]
fn nearby_running_players_are_heard_through_walls_but_not_inactive_or_too_far_away() {
    for (young, d, active, scared) in [
        (false, 7.64, true, true),
        (false, 7.66, true, false),
        (true, 7.49, true, true),
        (true, 7.52, true, false),
        (false, 3., false, false),
    ] {
        let (mut l, mut w, id) = pen(young);
        let mut p = runner(d);
        p.active = active;
        for y in 111..115 {
            w.set(7, y, 5, Block::Stone);
        }
        l.time = 19 - id % 20;
        step(&mut l, &mut w, &p);
        assert_eq!(l.entities[0].rolled_up(), scared, "{young} {d}");
    }
}

#[test]
fn threats_cancel_pairing_but_water_and_heat_override_defense() {
    for cause in [Block::Air, Block::Water, Block::MagmaBlock] {
        let (mut l, mut w, id) = pen(false);
        l.environment.love.insert(id, 600);
        l.entity([8., 111., 5.5], Body::Creature(Creature::Husk), 20);
        let mut p = runner(6.);
        p.startling = false;
        l.time = 19 - id % 20;
        step(&mut l, &mut w, &p);
        assert!(l.entities[0].rolled_up());
        assert!(!l.environment.love.contains_key(&id));
        w.set(5, 110 + i32::from(cause == Block::Water), 5, cause);
        w.set(5, 109, 5, Block::Stone);
        for _ in 0..6 {
            step(&mut l, &mut w, &p);
        }
        assert_eq!(l.entities[0].rolled_up(), cause == Block::Air);
        if cause == Block::Air {
            assert!(l.entities[0].at[1] < 111.);
        }
        if cause == Block::MagmaBlock {
            assert_eq!(l.brains[&id].plan.goal, Goal::Flee);
        }
    }
}

#[test]
fn both_spiders_flee_only_near_a_visible_open_animal() {
    for kind in [Creature::Spider, Creature::CaveSpider] {
        for (d, rolled, wall, flee) in [
            (4., false, false, true),
            (6.1, false, false, false),
            (4., true, false, false),
            (4., false, true, false),
        ] {
            let (mut l, mut w, id) = pen(false);
            let mut p = runner(8.);
            p.startling = false;
            if rolled {
                l.alarm(id, 9, HOME);
            }
            if wall {
                for y in 111..115 {
                    w.set(7, y, 5, Block::Stone);
                }
            }
            l.entity([5.5 + d, 111., 5.5], Body::Creature(kind), 16);
            let other = l.entities[1].id;
            step(&mut l, &mut w, &p);
            assert_eq!(
                l.brains[&other].plan.goal == Goal::Flee,
                flee,
                "{kind:?} {d} {rolled} {wall}"
            );
        }
    }
}

#[test]
fn spider_eye_is_accepted_only_when_open_and_unlocks_the_meal_pulse() {
    for young in [false, true] {
        for rolled in [true, false] {
            let (mut l, mut w, id) = pen(young);
            if rolled {
                l.alarm(id, 9, HOME);
            }
            let mut a = Explorer::default();
            a.pack.items.belt[0] = Some(Stack::one(375));
            assert!(l.pet_use(&mut a, 0, 0, 375));
            assert_eq!(a.pack.items.belt[0].is_none(), !rolled);
            assert_eq!(l.entities[0].age, if young && !rolled { 2400 } else { 0 });
            assert_eq!(l.environment.love.contains_key(&id), !young && !rolled);
            let mut p = runner(6.);
            p.startling = false;
            for t in 1..=9 {
                step(&mut l, &mut w, &p);
                assert_eq!(l.entities[0].form.armor().fed, !rolled && t <= 8);
            }
        }
    }
}

#[test]
fn item_guards_and_a_real_lead_interrupt_the_guard_pose() {
    assert!(Stack::one(SCUTE).valid());
    for bad in [
        Stack {
            meta: 1,
            ..Stack::one(SCUTE)
        },
        Stack {
            count: 65,
            ..Stack::one(SCUTE)
        },
    ] {
        assert!(!bad.valid());
        assert!(serde_json::from_slice::<Stack>(&serde_json::to_vec(&bad).unwrap()).is_err());
    }
    for young in [false, true] {
        let (mut l, mut w, id) = pen(young);
        let mut a = Explorer::default();
        let aim = face(HOME);
        l.alarm(id, 9, HOME);
        a.pack.items.belt[0] = Some(Stack::one(420));
        assert!(l.handle_lead(&mut w, &mut a, aim, None, false));
        assert!(a.pack.items.belt[0].is_none());
        assert!(!l.entities[0].rolled_up());
        l = load(&l);
        l.alarm(id, 9, HOME);
        let runner = Observer {
            owner: a.owner,
            ..runner(2.)
        };
        for _ in 0..25 {
            step(&mut l, &mut w, &runner);
            assert!(!l.entities[0].rolled_up());
        }
    }
}

#[test]
fn repeated_threats_allow_peeks_then_opening_can_be_cancelled() {
    let (mut l, mut w, id) = pen(false);
    let mut p = runner(5.);
    l.time = 19 - id % 20;
    let mut first = None;
    for t in 0..=460 {
        step(&mut l, &mut w, &p);
        if l.entities[0].form.armor().peeking {
            first.get_or_insert(t);
            assert_eq!(l.entities[0].form.armor().roll, Roll::Closed);
            assert_eq!(l.visible(HOME)[0].form, l.entities[0].form);
        }
    }
    assert!((160..=460).contains(&first.unwrap()));
    p.startling = false;
    for _ in 0..59 {
        step(&mut l, &mut w, &p);
    }
    assert_eq!(l.entities[0].form.armor().roll, Roll::Opening);
    p.startling = true;
    step(&mut l, &mut w, &p);
    assert_eq!(l.entities[0].form.armor().roll, Roll::Closed);
}

#[test]
fn temptation_stops_during_defense_and_uses_a_separate_retry_deadline() {
    for young in [false, true] {
        let (mut l, mut w, id) = pen(young);
        let mut p = runner(6.);
        p.hands[0] = Some(Stack::one(375));
        p.startling = false;
        step(&mut l, &mut w, &p);
        assert_eq!(l.brains[&id].plan.goal, Goal::Follow);
        assert_eq!(l.brains[&id].plan.stop, if young { 1. } else { 2. });
        p.startling = true;
        for _ in 0..5 {
            step(&mut l, &mut w, &p);
        }
        assert!(l.entities[0].rolled_up());
        assert_eq!(l.brains[&id].plan.goal, Goal::Rest);
        p.startling = false;
        let retry = l.brains[&id].next_growth_bonus;
        l = load(&l);
        while l.time + 1 < retry {
            step(&mut l, &mut w, &p);
            assert_ne!(l.brains[&id].plan.goal, Goal::Follow);
        }
        step(&mut l, &mut w, &p);
        assert_eq!(l.brains[&id].plan.goal, Goal::Follow);
    }
}

#[test]
fn a_baby_without_an_offer_can_follow_a_visible_adult() {
    let (mut l, mut w, id) = pen(true);
    let mut p = runner(3.);
    p.startling = false;
    l.entity([14.5, 111., 5.5], Body::Creature(Armadillo), 12);
    let parent = l.entities[1].id;
    for _ in 0..40 {
        step(&mut l, &mut w, &p);
        if l.brains[&id].plan.focus == Some(Focus::Creature(parent)) {
            assert_eq!(l.brains[&id].plan.goal, Goal::Follow);
            return;
        }
    }
    panic!("never selected the parent");
}

#[test]
fn ordinary_visitors_can_be_watched_but_never_through_a_wall_or_when_rolled() {
    let (mut l, mut w, id) = pen(false);
    let mut p = runner(4.);
    p.startling = false;
    step(&mut l, &mut w, &p);
    let gaze = l.brains[&id].gaze(l.time).unwrap();
    assert!((gaze.0 - std::f32::consts::FRAC_PI_2).abs() < 0.01 && gaze.1 > 0.);
    for y in 111..114 {
        w.set(7, y, 5, Block::Stone);
    }
    let mut l = load(&l);
    step(&mut l, &mut w, &p);
    assert_ne!(l.brains[&id].gaze(l.time), Some(gaze));
    l.alarm(id, p.owner, p.feet);
    step(&mut l, &mut w, &p);
    assert_eq!(l.brains[&id].gaze(l.time), None);
}

#[test]
fn a_pair_can_finish_after_a_checkpoint_and_only_once() {
    let (mut l, mut w, _) = pen(false);
    l.entity([6.5, 111., 5.5], Body::Creature(Armadillo), 12);
    let mut a = Explorer::default();
    for i in 0..2 {
        a.pack.items.belt[0] = Some(Stack::one(375));
        assert!(l.pet_use(&mut a, 0, i, 375));
    }
    let mut p = runner(6.);
    p.startling = false;
    for t in 0..150 {
        if t == 10 {
            l = load(&l);
        }
        step(&mut l, &mut w, &p);
    }
    assert_eq!(
        l.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Young(Armadillo)))
            .count(),
        1
    );
    assert!(l.environment.love.is_empty());
}
