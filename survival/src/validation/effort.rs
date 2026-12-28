//! Each sample measures motion after collision and the saved food balance.
//! Keep the water static while the controller and actor clocks run.
use super::record;
use crate::{
    Stack,
    life::{Aim, Command, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::{Block, Block::*, Generator, World, player::Player};
use serde_json::json;

fn exhaustion(a: &Explorer) -> f64 {
    json!(a.vitals)["exhaustion"].as_f64().unwrap()
}

#[test]
fn food_follows_steps_and_liftoffs_instead_of_buttons() {
    // Horizontal millimeters and thousandths of one exhaustion point.
    for (case, ticks, mm, cost, jumps) in [
        ("walk", 20, 4317, 0, 0),
        ("sneak", 20, 1295, 0, 0),
        ("wall", 20, 0, 0, 0),
        ("sprint_wall", 20, 0, 0, 0),
        ("slide", 20, 3968, 397, 0),
        ("sprint", 20, 5612, 561, 0),
        ("diagonal", 20, 5612, 561, 0),
        ("slow_floor", 20, 2806, 281, 0),
        ("hungry", 20, 4317, 0, 0),
        ("meal", 20, 863, 0, 0),
        ("creative", 20, 5612, 0, 0),
        ("hardcore", 20, 5612, 561, 0),
        ("jump", 1, 0, 50, 1),
        ("sprint_jump", 1, 409, 200, 1),
        ("held_jump", 20, 0, 100, 2),
        ("blocked_jump", 20, 0, 0, 0),
        ("fall", 20, 5612, 0, 0),
        ("swim", 20, 2800, 28, 0),
        ("fast_swim", 20, 3640, 36, 0),
        ("rise", 20, 0, 30, 0),
        ("sink", 20, 0, 0, 0),
        ("swim_wall", 20, 0, 0, 0),
    ] {
        let wall = matches!(case, "wall" | "slide" | "sprint_wall" | "swim_wall");
        let wet = matches!(case, "swim" | "fast_swim" | "rise" | "sink" | "swim_wall");
        let mut w = World::with_generator(77, Generator::End);
        let mut l = Life::default();
        let mut a = Explorer::default();
        let mut p = Player::new(77);
        p.yaw = 0.;
        a.mode = match case {
            "creative" => Mode::Creative,
            "hardcore" => Mode::Hardcore,
            _ => Mode::Survival,
        };
        a.vitals.food = if case == "hungry" { 6 } else { 10 };
        for x in -2..=8 {
            for z in -9..=2 {
                w.set(
                    x,
                    109,
                    z,
                    if case == "slow_floor" {
                        SoulSand
                    } else {
                        Stone
                    },
                );
                if wet {
                    for y in 110..=116 {
                        w.set(x, y, z, Water);
                    }
                }
            }
            if wall {
                for y in 110..=112 {
                    w.set(x, y, -1, Stone);
                }
            }
        }
        let y = match case {
            "slow_floor" => 109.875,
            "sink" => 114.,
            "fall" => 124.,
            "blocked_jump" => {
                w.set(0, 110, 0, Trapdoor);
                w.set(0, 112, 0, Stone);
                110.1875
            }
            _ => 110.,
        };
        p.relocate([0.5, y, if wall { 0.29 } else { 0.5 }]);
        let start = p.feet;
        let aim = Aim {
            feet: start,
            direction: [0., 0., -1.],
            hit: None,
            can_place: false,
            slot: 0,
        };
        if case == "meal" {
            a.pack.items.belt[0] = Some(Stack::one(366));
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert!(a.interaction.eating());
        }
        let movement = match case {
            "jump" | "held_jump" | "blocked_jump" | "rise" | "sink" => [0., 0.],
            "slide" | "diagonal" => [1., 1.],
            _ => [0., 1.],
        };
        let jump = case.ends_with("jump") || case == "rise";
        let run = !matches!(case, "walk" | "wall" | "swim" | "swim_wall");
        for _ in 0..ticks {
            for _ in 0..3 {
                let step = a.move_player(&mut w, &mut p, movement, jump, case == "sneak", run);
                step.apply(&mut a);
            }
            l.time += 1;
            l.tick_avatar(&mut w, &mut a, &mut p, movement != [0., 0.]);
            if case == "meal" {
                l.act(
                    &mut w,
                    &mut a,
                    Aim {
                        feet: p.feet,
                        ..aim
                    },
                    false,
                    None,
                );
                assert!(a.interaction.eating());
            }
        }
        let distance = (p.feet[0] - start[0]).hypot(p.feet[2] - start[2]);
        let measured = (distance * 1000.).round() as i32;
        let spent = (exhaustion(&a) * 1000.).round() as i32;
        assert_eq!(
            (measured, spent, a.journal.jumps),
            (mm, cost, jumps),
            "{case}"
        );
        if cost == 0 {
            assert_eq!(exhaustion(&a), 0., "{case}");
        }
        if case == "blocked_jump" {
            assert_eq!(p.feet, start);
        }
        if case == "rise" {
            assert!((p.feet[1] - y - 3.).abs() < 0.001);
        }
        if case == "sink" {
            // One second of passive water drag in a deep pool. The dry
            // fall below remains a control for ordinary gravity.
            assert!((p.feet[1] - y + 0.376).abs() < 0.026);
        }
        if case == "fall" {
            assert!(p.feet[1] < y - 1.);
        }
        observe(case, &l, &a, start, p.feet);
    }
}

#[test]
fn swimming_counts_displacement_with_and_against_the_current() {
    for (case, right, distance, expected) in [
        ("drift", 0., 1.39, 0.0139),
        ("downstream", 1., 4.19, 0.0419),
        ("upstream", -1., -1.41, 0.0141),
    ] {
        let mut w = World::with_generator(77, Generator::End);
        let mut p = Player::new(77);
        let mut a = Explorer::default();
        let mut l = Life::default();
        for x in -5..=5 {
            w.set(x, 109, 0, Stone);
            for z in [-1, 1] {
                w.set(x, 110, z, Stone);
            }
            w.set(x, 110, 0, Block::water((x + 5).clamp(0, 7) as u8));
            w.set(x, 111, 0, Water);
        }
        p.relocate([-2.5, 110., 0.5]);
        p.yaw = 0.;
        for _ in 0..20 {
            for _ in 0..3 {
                let step = a.move_player(&mut w, &mut p, [right, 0.], false, false, false);
                step.apply(&mut a);
            }
            l.time += 1;
            l.tick_avatar(&mut w, &mut a, &mut p, right != 0.);
        }
        let dx = p.feet[0] + 2.5;
        assert!((dx - distance).abs() < 0.001, "{case}: {dx}");
        assert!((exhaustion(&a) - expected).abs() < 0.00001);
        observe(case, &l, &a, [-2.5, 110., 0.5], p.feet);
    }
}

#[test]
fn pressure_against_a_wall_cannot_turn_a_piston_shift_into_a_sprint() {
    let mut w = World::new(53);
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    let mut p = Player::new(53);
    let mut a = Explorer::default();
    p.relocate([16.5, 111., 15.29]);
    p.yaw = 0.;
    for x in 13..=19 {
        for y in 110..=114 {
            w.set(x, y, 14, Stone);
            w.set(x, y, 15, if y == 110 { Stone } else { Air });
        }
    }
    let switch = [14, 111, 15];
    for (at, b) in [(switch, Lever), ([15, 111, 15], Piston)] {
        l.change(&mut w, at, b);
        l.machines.edit(&mut w, at, [1., 0., 0.], [0, -1, 0]);
    }
    let start = p.feet;
    for t in 0..3 {
        if t == 1 {
            assert!(l.machines.interact(&mut w, switch, l.time));
        }
        for _ in 0..3 {
            let step = a.move_player(&mut w, &mut p, [0., 1.], false, false, true);
            step.apply(&mut a);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        p.apply_push(&w);
        l.tick_avatar(&mut w, &mut a, &mut p, true);
    }
    assert_eq!(p.feet, [17.5, start[1], start[2]]);
    assert_eq!(exhaustion(&a), 0.);
    observe("piston", &l, &a, start, p.feet);
}

fn observe(case: &str, l: &Life, a: &Explorer, start: [f32; 3], end: [f32; 3]) {
    let horizontal = (end[0] - start[0]).hypot(end[2] - start[2]);
    record(
        "effort",
        case,
        json!({
            "ticks":l.time,
            "distance_mm":(horizontal*1000.).round() as i32,
            "dy_mm":((end[1]-start[1])*1000.).round() as i32,
            "exhaustion_milli":(exhaustion(a)*1000.).round() as i32,
            "jumps":a.journal.jumps
        }),
    );
}

#[test]
fn charges_apply_once_and_deplete_saturation_before_food_even_across_a_save() {
    use crate::{Difficulty, Vitals};
    for (case, protected, damage, cost) in [
        ("impact", true, 2, 100),
        ("fall", false, 2, 0),
        ("blocked", true, 0, 0),
    ] {
        let mut a = Explorer::default();
        for _ in 0..3 {
            a.hurt(damage, 0, protected);
        }
        let spent = (exhaustion(&a) * 1000.).round() as u32;
        assert_eq!(spent, cost);
        assert_eq!(a.vitals.health, 20 - damage);
        record(
            "energy",
            case,
            json!({"health":a.vitals.health,"spent":spent}),
        );
    }

    let mut v = Vitals::default();
    v.food = 10;
    v.saturation = 0.5;
    let tick = |v: &mut Vitals| v.tick(Difficulty::Normal, false, false, false, false);
    // Keep the reviewed sequence and case names together. A large addition
    // can leave a whole charge pending after the one payment for this tick.
    for (case, amount, food, saturation, left) in [
        ("below", 3.875, 10, 0.5, 3875),
        ("at", 0.125, 10, 0.5, 4000),
        ("over", 4.125, 10, 0., 4125),
        ("carry", 3.875, 9, 0., 4000),
    ] {
        v.exhaust(amount);
        v = serde_json::from_slice(&serde_json::to_vec(&v).unwrap()).unwrap();
        tick(&mut v);
        let balance = (json!(v)["exhaustion"].as_f64().unwrap() * 1000.).round() as u32;
        assert_eq!((v.food, v.saturation, balance), (food, saturation, left));
        record(
            "energy",
            case,
            json!({"food":v.food,"saturation":v.saturation,"balance":balance}),
        );
    }
}

#[test]
fn crossing_the_threshold_by_an_eighth_preserves_the_remainder_on_reload() {
    use crate::{Difficulty, Vitals};
    let mut v = Vitals::default();
    v.food = 10;
    v.saturation = 0.5;
    for (amount, food, saturation, left) in [
        (3.875, 10, 0.5, 3.875),
        (0.125, 10, 0.5, 4.),
        (0.125, 10, 0., 0.125),
        (4., 9, 0., 0.125),
    ] {
        v.exhaust(amount);
        v = serde_json::from_slice(&serde_json::to_vec(&v).unwrap()).unwrap();
        v.tick(Difficulty::Normal, false, false, false, false);
        assert_eq!((v.food, v.saturation), (food, saturation));
        assert_eq!(json!(v)["exhaustion"], left);
    }
}

#[test]
fn breaking_a_block_charges_only_the_successful_tick() {
    let cell = [0, 110, -1];
    let mut w = World::with_generator(70, Generator::End);
    w.set(0, 110, -1, Block::Dirt);
    let mut l = Life::default();
    let mut a = Explorer::default();
    let aim = Aim {
        feet: [0.5, 110., 1.5],
        direction: [0., -0.4, -0.92],
        slot: 0,
        hit: Some((cell, [0, 110, 0])),
        can_place: false,
    };
    let mut completed = 0;
    for _ in 0..50 {
        let result = l.act(&mut w, &mut a, aim, true, None);
        completed += usize::from(result.changed == Some(cell));
        assert_eq!((exhaustion(&a) * 1000.).round() as usize, 5 * completed);
        l.time += 1;
    }
    assert_eq!(completed, 1);
    let spent = (exhaustion(&a) * 1000.).round() as u32;
    record(
        "energy",
        "dig",
        json!({"completed":completed,"spent":spent}),
    );
}

#[test]
fn a_vertical_current_counts_only_water_motion_and_stops_against_the_floor() {
    let mut w = World::with_generator(77, Generator::End);
    for x in -1..=1 {
        for z in -1..=1 {
            w.set(x, 108, z, Stone);
            for y in 109..=114 {
                w.set(x, y, z, FallingWater);
            }
        }
    }
    let mut p = Player::new(77);
    p.relocate([0.5, 112., 0.5]);
    let mut a = Explorer::default();
    assert!(w.water_current(p.feet, 0.5).is_some_and(|v| v[1] < -0.99));
    for _ in 0..30 {
        a.move_player(&mut w, &mut p, [0., 0.], false, false, false)
            .apply(&mut a);
    }
    assert!((exhaustion(&a) - 0.00695).abs() < 0.00001);
    p.relocate([0.5, 109., 0.5]);
    let balance = exhaustion(&a);
    for _ in 0..30 {
        a.move_player(&mut w, &mut p, [0., 0.], false, false, false)
            .apply(&mut a);
    }
    assert_eq!(p.feet, [0.5, 109., 0.5]);
    assert_eq!(exhaustion(&a), balance);
}

#[test]
fn creative_flight_sprint_only_boosts_horizontal_motion() {
    let mut world = World::with_generator(77, Generator::End);
    let mut actor = Explorer::default();
    actor.mode = Mode::Creative;
    actor.flying = true;
    let mut player = Player::new(77);
    player.relocate([0.5, 150., 0.5]);
    for (direction, run, speed) in [
        ([0., 1.], false, 10.9),
        ([0., 1.], true, 21.6),
        ([1., 1.], true, 21.6),
        ([0., 1.], false, 10.9),
    ] {
        let start = player.feet;
        for _ in 0..crate::life::PHYSICS_HZ as usize {
            let step = actor.move_player(&mut world, &mut player, direction, true, false, run);
            assert_eq!(step.sprint, run);
            step.apply(&mut actor);
        }
        let [x, y, z] = player.feet;
        assert!(((x - start[0]).hypot(z - start[2]) - speed).abs() < 0.001);
        assert!((y - start[1] - 7.5).abs() < 0.001);
        assert_eq!(exhaustion(&actor), 0.);
    }
}

#[test]
fn repeated_sprint_jumps_carry_momentum_without_stacking() {
    let mut world = World::with_generator(77, Generator::End);
    for z in -80..=1 {
        world.set(0, 115, z, Stone);
    }
    let actor = Explorer::default();
    let mut player = Player::new(77);
    player.relocate([0.5, 116., 0.5]);
    player.yaw = 0.;
    let mut jumps = 0;
    for _ in 0..600 {
        let step = actor.move_player(&mut world, &mut player, [0., 1.], true, false, true);
        if player.grounded() {
            jumps += 1;
        }
        assert!(step.sprint);
    }
    let speed = (0.5 - player.feet[2]) / 10.;
    assert!((speed - 7.127).abs() < 0.03, "{speed}");
    assert!(jumps >= 14);
}
