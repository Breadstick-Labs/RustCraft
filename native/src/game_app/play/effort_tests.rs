use super::*;
use rustcraft_survival::life::{Explorer, Life};
use rustcraft_voxel::{Block, World, player::Player};

fn runway() -> (World, Player, Life, Explorer) {
    let mut w = World::new(77);
    let mut p = Player::new(77);
    for z in -65..=1 {
        w.set(0, 115, z, Block::Stone);
        for y in 116..=120 {
            w.set(0, y, z, Block::Air);
        }
    }
    p.relocate([0.5, 116., 0.5]);
    p.yaw = 0.;
    let mut a = Explorer::default();
    a.vitals.food = 7;
    a.vitals.saturation = 0.;
    (w, p, Life::default(), a)
}

fn cost(a: &Explorer) -> f64 {
    serde_json::json!(a.vitals)["exhaustion"].as_f64().unwrap()
}

#[test]
fn ten_seconds_match_the_predicted_route_through_the_last_sprint_step() {
    let mut reference = None;
    for fps in [10, 20, 24, 30, 45, 50, 60, 75, 90, 120, 144, 165, 240] {
        let (mut w, mut p, mut l, mut a) = runway();
        let mut elapsed = 0.;
        let mut steps = 0u32;
        let mut predicted = p;
        let mut slowed = None;
        for _ in 0..10 * fps {
            for _ in
                0..super::super::embedded::ticks(&mut elapsed, 1. / fps as f32) * STEPS_PER_TICK
            {
                if steps.is_multiple_of(STEPS_PER_TICK) {
                    let input = rustcraft_net::Input {
                        movement: [0, 1],
                        sprint: true,
                        ..Default::default()
                    };
                    let before = cost(&a);
                    input.step_player(&mut w, &mut predicted, &a);
                    assert_eq!(cost(&a), before);
                }
                let step = a.move_player(&mut w, &mut p, [0., 1.], false, false, true);
                if !step.sprint {
                    slowed.get_or_insert(steps);
                }
                step.apply(&mut a);
                steps += 1;
                if steps.is_multiple_of(STEPS_PER_TICK) {
                    l.time += 1;
                    l.tick_avatar(&mut w, &mut a, &mut p, true);
                    assert_eq!(predicted.feet, p.feet);
                }
            }
        }
        assert_eq!(
            (steps, l.time, a.vitals.food, slowed),
            (600, 200, 6, Some(429)),
            "{fps}"
        );
        assert!((cost(&a) - 0.0126515).abs() < 0.0001);
        let result = (p.feet, cost(&a));
        assert_eq!(*reference.get_or_insert(result), result);
    }
}

#[test]
fn a_single_sprinting_substep_costs_the_same_in_each_part_of_a_tick() {
    for selected in 0..3 {
        let (mut w, mut p, mut l, mut a) = runway();
        for i in 0..3 {
            let step = a.move_player(&mut w, &mut p, [0., 1.], false, false, i == selected);
            step.apply(&mut a);
        }
        l.tick_avatar(&mut w, &mut a, &mut p, true);
        assert!((0.5 - p.feet[2] - 0.237435).abs() < 0.00001);
        assert!((cost(&a) - 0.56121 / 60.).abs() < 1e-7);
    }
}
