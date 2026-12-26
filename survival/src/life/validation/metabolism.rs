//! Effects already active at the start of a tick influence that tick's food balance.
use super::*;
use crate::alchemy::Dose;

fn pulse(a: &mut Explorer, effect: Effect, ticks: u16, amplifier: u8) {
    a.apply(Dose {
        effect,
        ticks,
        amplifier,
        splash: false,
    });
}

fn exhaustion(a: &Explorer) -> f32 {
    json!(a.vitals)["exhaustion"].as_f64().unwrap() as f32
}

#[test]
fn last_hunger_tick_pays_now_and_the_hidden_dose_resumes_on_the_next_tick() {
    let mut w = World::new(42);
    let mut life = Life::default();
    let mut a = Explorer::default();
    a.vitals.food = 7;
    a.vitals.saturation = 0.;
    a.vitals.exhaust(4.);
    pulse(&mut a, Effect::Hunger, 2, 0);
    pulse(&mut a, Effect::Hunger, 1, 2);
    a = reload(&a);
    for (tick, remaining) in [(1, 0.015), (2, 0.020), (3, 0.020)] {
        life.time += 1;
        life.tick_actor(&mut w, &mut a, AIM.feet, false);
        assert_eq!(a.vitals.food, 6, "tick {tick}");
        assert!(!a.vitals.sprint_allowed());
        assert!((exhaustion(&a) - remaining).abs() < 0.000001);
        assert_eq!(a.gear.active(Effect::Hunger), (tick == 1).then_some(0));
    }
}

#[test]
fn saturation_can_prevent_a_fatal_starvation_pulse_even_with_hunger() {
    let mut w = World::new(42);
    let mut life = Life::default();
    life.rules.difficulty = Difficulty::Hard;
    let mut a = Explorer::default();
    a.vitals.health = 1;
    a.vitals.food = 0;
    a.vitals.saturation = 0.;
    for _ in 0..79 {
        a.vitals.tick(Difficulty::Hard, false, false, false, false);
    }
    a.vitals.exhaust(4.);
    pulse(&mut a, Effect::Saturation, 1, 0);
    pulse(&mut a, Effect::Hunger, 1, 0);
    a = reload(&a);
    life.tick_actor(&mut w, &mut a, AIM.feet, false);
    assert_eq!(
        (a.vitals.health, a.vitals.food, a.vitals.saturation),
        (1, 1, 0.)
    );
    assert!((exhaustion(&a) - 0.005).abs() < 0.000001);
    assert_eq!(a.journal.deaths, 0);
    assert!(a.gear.effects.is_empty());
}

#[test]
fn saturation_and_hunger_decide_which_healing_interval_is_due() {
    let mut w = World::new(42);
    for effect in [Effect::Saturation, Effect::Hunger] {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.vitals.health = 15;
        a.vitals.food = 19;
        a.vitals.saturation = 0.;
        for _ in 0..9 {
            a.vitals
                .tick(Difficulty::Normal, false, false, false, false);
        }
        if effect == Effect::Hunger {
            a.vitals.food = 20;
            a.vitals.saturation = 1.;
            a.vitals.exhaust(4.);
        }
        pulse(&mut a, effect, 1, 0);
        life.tick_actor(&mut w, &mut a, AIM.feet, false);
        assert_eq!(a.vitals.food, 20);
        if effect == Effect::Saturation {
            assert_eq!(a.vitals.saturation, 2.);
            assert_eq!(a.vitals.exact_health(), 15. + 2. / 6.);
            assert_eq!(exhaustion(&a), 2.);
        } else {
            assert_eq!(a.vitals.saturation, 0.);
            assert_eq!(a.vitals.exact_health(), 15.);
            assert!((exhaustion(&a) - 0.005).abs() < 0.000001);
        }
    }
}

#[test]
fn completion_does_not_replay_or_cancel_the_previous_hunger_pulse() {
    let mut w = World::with_generator(37, Generator::Void);
    for (item, duration, gain) in [
        (322, 32, 4),
        (701, 32, 4),
        (650, 32, 4),
        (373, 32, 0),
        (335, 32, 0),
        (620, 40, 6),
    ] {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.vitals.food = 10;
        a.vitals.saturation = 1.;
        a.pack.items.belt[0] = Some(Stack::one(item));
        life.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert!(a.interaction.eating());
        life.time += duration;
        a.vitals.exhaust(4.);
        pulse(&mut a, Effect::Hunger, 2, 0);
        life.tick_actor(&mut w, &mut a, AIM.feet, false);
        life.act(&mut w, &mut a, AIM, false, Some(Command::EndMeal));
        assert_eq!(a.vitals.food, 10 + gain, "item {item}");
        assert!((exhaustion(&a) - 0.005).abs() < 0.000001, "item {item}");
        assert_eq!(a.journal.used.get(&item), Some(&1));
        assert_eq!(a.gear.active(Effect::Hunger), (item != 335).then_some(0));
        if matches!(item, 322 | 701) {
            assert_eq!(a.gear.absorption_ticks(), 2400);
        }
        life.time += 1;
        life.tick_actor(&mut w, &mut a, AIM.feet, false);
        let cost = if item == 335 { 0.005 } else { 0.010 };
        assert!((exhaustion(&a) - cost).abs() < 0.000001, "item {item}");
        assert_eq!(a.gear.active(Effect::Hunger), None);
    }
}

#[test]
fn newly_eaten_fish_and_stew_start_their_effects_on_the_following_tick() {
    let mut w = World::new(42);
    for (meal, effect, ticks, food, saturation, cost) in [
        (
            Stack::one(crate::fish::PUFFER),
            Effect::Hunger,
            300,
            11,
            0.2,
            0.015,
        ),
        (
            Stack::stew_from_flower(Stack::one(37)).unwrap(),
            Effect::Saturation,
            7,
            16,
            7.2,
            4.,
        ),
    ] {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.vitals.food = 10;
        a.vitals.saturation = 0.;
        a.vitals.exhaust(4.);
        a.pack.items.belt[0] = Some(meal);
        life.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        for _ in 0..32 {
            life.time += 1;
            life.tick_actor(&mut w, &mut a, AIM.feet, false);
            life.act(&mut w, &mut a, AIM, false, None);
        }
        let duration = |a: &Explorer| {
            a.gear
                .effects
                .iter()
                .find(|d| d.effect == effect)
                .unwrap()
                .ticks
        };
        assert_eq!(duration(&a), ticks);
        assert_eq!(a.vitals.food, food);
        assert!((a.vitals.saturation - saturation).abs() < 0.00001);
        assert_eq!(exhaustion(&a), 4.);
        a = reload(&a);
        life.time += 1;
        life.tick_actor(&mut w, &mut a, AIM.feet, false);
        assert_eq!(duration(&a), ticks - 1);
        assert!((exhaustion(&a) - cost).abs() < 0.000001);
        assert_eq!(a.vitals.food, food + u8::from(effect == Effect::Saturation));
        let reserve = if effect == Effect::Saturation {
            9.2
        } else {
            0.
        };
        assert!((a.vitals.saturation - reserve).abs() < 0.00001);
    }
}

#[test]
fn lethal_contact_prevents_food_effects_and_finishing_a_meal() {
    let mut w = World::new(42);
    let mut life = Life::default();
    let mut a = Explorer::default();
    a.vitals.health = 1;
    a.vitals.food = 10;
    a.vitals.saturation = 0.;
    a.pack.items.belt[0] = Some(Stack::one(701));
    life.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    life.time += 32;
    a.vitals.fire_ticks = 20;
    pulse(&mut a, Effect::Saturation, 1, 0);
    pulse(&mut a, Effect::Hunger, 1, 0);
    life.tick_actor(&mut w, &mut a, AIM.feet, false);
    life.act(&mut w, &mut a, AIM, false, None);
    assert_eq!(
        (a.vitals.health, a.vitals.food, exhaustion(&a)),
        (0, 10, 0.)
    );
    assert_eq!(a.gear.absorption(), 0);
    assert_eq!(a.journal.deaths, 1);
    assert_eq!(a.journal.used.get(&701), None);
    assert_eq!(drops(&life), [701]);
}

#[test]
fn regeneration_due_on_the_starvation_tick_keeps_the_last_heart_point() {
    let mut w = World::new(42);
    let mut life = Life::default();
    life.rules.difficulty = Difficulty::Hard;
    let mut a = Explorer::default();
    a.vitals.health = 1;
    a.vitals.food = 0;
    a.vitals.saturation = 0.;
    for _ in 0..79 {
        a.vitals.tick(Difficulty::Hard, false, false, false, false);
    }
    pulse(&mut a, Effect::Regeneration, 50, 0);
    a = reload(&a);
    life.tick_actor(&mut w, &mut a, AIM.feet, false);
    assert_eq!(
        (a.vitals.health, a.vitals.food, a.journal.deaths),
        (1, 0, 0)
    );
}
