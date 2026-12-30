use super::*;
use crate::alchemy::Dose;

#[test]
fn milk_and_honey_cure_on_completion_only_and_keep_creative_containers() {
    let mut w = World::new(21);
    for mode in [Mode::Survival, Mode::Creative] {
        for (drink, ticks, empty) in [(335, 32, 325), (620, 40, 374)] {
            let mut life = Life::default();
            let mut a = Explorer {
                mode,
                ..Default::default()
            };
            a.vitals.saturation = 0.;
            a.pack.items.belt[0] = Some(Stack::one(drink));
            a.poison = 40;
            a.gear.golden_hearts(true);
            for effect in [
                Effect::Poison,
                Effect::Hunger,
                Effect::Wither,
                Effect::Nausea,
                Effect::Regeneration,
            ] {
                a.apply(Dose {
                    effect,
                    ticks: 300,
                    amplifier: 0,
                    splash: false,
                });
            }
            a.apply(Dose {
                effect: Effect::Poison,
                ticks: 80,
                amplifier: 1,
                splash: false,
            });
            let mut effects = a.gear.effects.clone();
            assert_eq!(
                effects
                    .iter()
                    .filter(|d| d.effect == Effect::Poison)
                    .count(),
                2
            );
            for cancel in [true, false] {
                life.act(&mut w, &mut a, AIM, false, Some(Command::Use));
                assert!(a.interaction.eating());
                life.time += ticks - 1;
                life.act(
                    &mut w,
                    &mut a,
                    AIM,
                    false,
                    cancel.then_some(Command::EndMeal),
                );
                assert_eq!(a.interaction.eating(), !cancel);
                assert_eq!(a.pack.items.belt[0], Some(Stack::one(drink)));
                assert_eq!(a.gear.effects, effects);
                assert_eq!(a.gear.absorption(), 16);
                assert_eq!(a.journal.used.get(&drink), None);
                assert!(!a.journal.has(crate::progress::Goal::Eat));
                assert_eq!(a.journal.diet_count(), (0, 40));
                assert_eq!(a.poison, 40);
                assert_eq!(a.vitals.saturation, 0.);
                life.time += 1;
            }
            life.act(&mut w, &mut a, AIM, false, Some(Command::EndMeal));
            life.act(&mut w, &mut a, AIM, false, Some(Command::EndMeal));
            assert!(!a.interaction.eating());
            assert_eq!(
                a.pack.items.belt[0],
                Some(Stack::one(if mode == Mode::Creative {
                    drink
                } else {
                    empty
                }))
            );
            assert!(a.pack.items.bag.iter().all(Option::is_none));
            assert!(a.pack.items.belt[1..].iter().all(Option::is_none));
            assert!(life.entities.is_empty());
            assert_eq!(a.vitals.food, 20);
            let spent = mode != Mode::Creative;
            assert_eq!(a.journal.used.get(&drink), spent.then_some(&1));
            assert!(a.journal.has(crate::progress::Goal::Eat));
            assert_eq!(a.journal.diet_count(), (u32::from(drink == 620), 40));
            assert_eq!(a.poison, 0);
            assert_eq!(
                a.interaction.gesture(life.time).sound,
                Some((life.time, ActionSound::Gulp))
            );
            if drink == 620 {
                effects.retain(|d| d.effect != Effect::Poison);
                assert_eq!(a.gear.effects, effects);
                assert_eq!(a.gear.absorption(), 16);
                assert_eq!(a.vitals.saturation, 1.2);
            } else {
                assert!(a.gear.effects.is_empty());
                assert_eq!(a.gear.absorption_ticks(), 0);
                assert_eq!(a.vitals.saturation, 0.);
            }
        }
    }
}

#[test]
fn honey_returns_exactly_one_bottle_when_the_pack_is_full() {
    let mut w = World::new(21);
    for mode in [Mode::Survival, Mode::Creative] {
        let mut life = Life::default();
        let mut a = Explorer {
            mode,
            ..Default::default()
        };
        a.vitals.food = 8;
        a.vitals.saturation = 0.;
        a.pack.items.belt.fill(Some(Stack::one(4)));
        a.pack.items.bag.fill(Some(Stack::one(4)));
        let honey = Stack {
            count: 2,
            ..Stack::one(620)
        };
        a.pack.items.belt[0] = Some(honey);
        life.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        life.time += 40;
        life.act(&mut w, &mut a, AIM, false, Some(Command::EndMeal));
        assert_eq!(a.vitals.food, 14);
        assert_eq!(a.vitals.saturation, 1.2);
        if mode == Mode::Survival {
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(620)));
            assert_eq!(drops(&life), [374]);
            assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(374)));
        } else {
            assert_eq!(a.pack.items.belt[0], Some(honey));
            assert!(life.entities.is_empty());
        }
    }
}

#[test]
fn creative_milk_does_not_need_an_outer_inventory_rollback() {
    let mut a = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    a.pack.items.belt[0] = Some(Stack::one(335));
    a.consume_meal(0, 335, 1);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(335)));
}

#[test]
fn a_checkpoint_during_a_drink_preserves_the_hand_without_finishing_the_drink() {
    let mut w = World::new(21);
    for (id, duration) in [(335, 32), (620, 40)] {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(id));
        a.apply(Dose {
            effect: Effect::Poison,
            ticks: 300,
            amplifier: 0,
            splash: false,
        });
        life.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        life.time += duration - 1;
        life.act(&mut w, &mut a, AIM, false, None);
        assert!(a.interaction.eating());
        life = reload(&life);
        a = reload(&a);
        life.time += 1;
        life.act(&mut w, &mut a, AIM, false, Some(Command::EndMeal));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(id)));
        assert_eq!(a.journal.used.get(&id), None);
        assert_eq!(a.gear.effects[0].effect, Effect::Poison);
        assert!(!a.interaction.eating());
        assert!(life.entities.is_empty());
    }
}

#[test]
fn a_held_pair_of_honey_bottles_at_full_hunger_returns_both_containers() {
    let mut w = World::new(21);
    let mut life = Life::default();
    let mut a = Explorer::default();
    a.vitals.saturation = 0.;
    a.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(620)
    });
    life.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    for n in 1..=2 {
        life.time += 40;
        life.act(&mut w, &mut a, AIM, false, None);
        assert_eq!(a.interaction.eating(), n == 1);
        assert_eq!(a.vitals.saturation, n as f32 * 1.2);
        assert_eq!(a.journal.used.get(&620), Some(&n));
        let bottles = a
            .pack
            .items
            .belt
            .iter()
            .chain(&a.pack.items.bag)
            .flatten()
            .filter(|s| s.id == 374)
            .map(|s| u32::from(s.count))
            .sum::<u32>();
        assert_eq!(bottles, n);
        assert!(life.entities.is_empty());
    }
}

#[test]
fn food_status_shows_active_potencies_and_ages_hidden_potions() {
    let mut life = Life::default();
    let mut a = Explorer::default();
    a.vitals.food = 12;
    for stack in [
        Stack {
            meta: 8260,
            ..Stack::one(373)
        },
        Stack::one(crate::fish::PUFFER),
        Stack::one(322),
    ] {
        a.pack.items.belt[0] = Some(stack);
        a.consume_meal(0, stack.id, 0);
    }
    a = reload(&a);
    assert_eq!(
        a.condition_label().as_deref(),
        Some("Poison II 60s · Hunger III 15s · Nausea 15s · Regen II 5s · Absorption 120s")
    );
    // Keep the golden hearts unspent while the stronger poison wears off.
    a.mode = Mode::Creative;
    for _ in 0..1200 {
        life.tick_effects(&mut a, AIM.feet);
    }
    assert_eq!(
        a.condition_label().as_deref(),
        Some("Poison 30s · Absorption 60s")
    );
    a.poison = 900;
    a.apply(dose(8228).unwrap());
    assert_eq!(
        a.condition_label().as_deref(),
        Some("Poison II 23s · Absorption 60s")
    );
    a.pack.items.belt[0] = Some(Stack::one(620));
    life.drink_honey(&mut a, AIM);
    assert_eq!(a.condition_label().as_deref(), Some("Absorption 60s"));
}

#[test]
fn spider_poison_uses_one_clock_with_food_and_potion_doses() {
    let mut w = World::with_generator(441, Generator::Void);
    for (ticks, amplifier, expected) in [
        (900, 0, &[1, 26, 51, 76, 101, 126][..]),
        (100, 0, &[16, 41, 66, 91, 116]),
        (12, 1, &[1, 16, 41, 66, 91, 116]),
        (30, 1, &[7, 19, 41, 66, 91, 116]),
    ] {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.vitals.food = 12;
        a.poison = 140;
        a.gear.effects.push(Dose {
            effect: Effect::Poison,
            ticks,
            amplifier,
            splash: false,
        });
        let mut pulses = Vec::new();
        for t in 1..=140 {
            if t == 11 {
                a = reload(&a);
            }
            let before = a.vitals.health;
            life.time += 1;
            life.tick_actor(&mut w, &mut a, AIM.feet, false);
            if a.vitals.health != before {
                assert_eq!(a.vitals.health, before - 1);
                pulses.push(t);
            }
        }
        assert_eq!(pulses, expected, "{ticks} ticks at amplifier {amplifier}");
        assert_eq!(a.poison, 0);
        assert_eq!(
            a.gear.effects.first().map(|d| d.ticks),
            (ticks > 140).then(|| ticks - 140)
        );
    }
}

#[test]
fn spider_poison_respects_golden_hearts_resistance_and_the_health_floor() {
    let mut w = World::with_generator(441, Generator::Void);
    for (health, resistance, expected, hearts) in
        [(20, false, 19, 0), (20, true, 20, 0), (1, false, 1, 4)]
    {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.vitals.food = 12;
        a.vitals.health = health;
        a.poison = 140;
        a.gear.golden_hearts(false);
        if resistance {
            a.gear.effects.push(Dose {
                effect: Effect::Resistance,
                ticks: 140,
                amplifier: 0,
                splash: false,
            });
        }
        for t in 1..=140 {
            life.time += 1;
            life.tick_actor(&mut w, &mut a, AIM.feet, false);
            if t == 16 && health > 1 && !resistance {
                assert_eq!(a.gear.absorption(), 3);
                assert_eq!(a.vitals.health, 20);
            }
        }
        assert_eq!(a.vitals.health, expected);
        assert_eq!(a.gear.absorption(), hearts);
        assert_eq!(a.poison, 0);
    }
}
