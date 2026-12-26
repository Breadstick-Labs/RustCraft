//! The host processes contacts, verifies the input and settles the food balance once.
use super::*;

fn serving(item: Stack, food: u8) -> (Life, World, Explorer) {
    let mut w = World::with_generator(37, Generator::Void);
    let mut l = Life::default();
    let mut a = Explorer::default();
    a.vitals.food = food;
    a.vitals.saturation = 0.;
    a.pack.items.belt[0] = Some(item);
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert!(a.interaction.eating());
    l.time += meal_ticks(item.id);
    (l, w, a)
}

fn finish(
    l: &mut Life,
    w: &mut World,
    a: &mut Explorer,
    slot: usize,
    mining: bool,
    cmd: Option<Command>,
) {
    let mut p = Player::new(w.seed());
    p.feet = AIM.feet;
    p.slot = slot;
    l.tick_avatar_for_action(w, a, &mut p, false);
    l.act_from(w, a, Aim { slot, ..AIM }, mining, cmd, Some(&p));
}

fn due(a: &mut Explorer, ticks: usize) {
    for _ in 0..ticks {
        a.vitals.tick(Difficulty::Hard, false, false, false, false);
    }
}

#[test]
fn a_serving_pays_the_final_hunger_pulse_from_the_new_reserve() {
    for (item, food, reserve) in [
        (322, 14, 8.6),
        (701, 14, 8.6),
        (650, 14, 1.4),
        (620, 16, 0.2),
        (373, 9, 0.),
        (335, 9, 0.),
    ] {
        let (mut l, mut w, mut a) = serving(Stack::one(item), 10);
        a.vitals.exhaust(4.);
        a.apply(crate::alchemy::Dose {
            effect: Effect::Hunger,
            ticks: 1,
            amplifier: 0,
            splash: false,
        });
        finish(&mut l, &mut w, &mut a, 0, false, Some(Command::EndMeal));
        l.act(&mut w, &mut a, AIM, false, Some(Command::EndMeal));
        assert_eq!(a.vitals.food, food, "item {item}");
        assert!(
            (a.vitals.saturation - reserve).abs() < 0.00001,
            "item {item}"
        );
        assert_eq!(a.journal.used.get(&item), Some(&1));
        assert_eq!(a.gear.active(Effect::Hunger), None);
        assert_eq!(a.fruit_cooldown.ready(), item != 650);
        if matches!(item, 322 | 701) {
            assert_eq!(a.gear.absorption_ticks(), 2400);
        }
    }
}

#[test]
fn a_last_tick_meal_can_prevent_starvation_but_water_cannot() {
    for (item, meta) in [(297, 0), (373, 0), (373, 8236)] {
        let (mut l, mut w, mut a) = serving(
            Stack {
                meta,
                ..Stack::one(item)
            },
            0,
        );
        l.rules.difficulty = Difficulty::Hard;
        a.vitals.health = 1;
        due(&mut a, 79);
        finish(&mut l, &mut w, &mut a, 0, false, None);
        let a = reload(&a);
        assert_eq!(a.journal.used.get(&item), Some(&1));
        if item == 297 {
            assert_eq!(
                (a.vitals.health, a.vitals.food, a.vitals.saturation),
                (1, 5, 5.)
            );
            assert_eq!(a.journal.deaths, 0);
            assert!(drops(&l).is_empty());
        } else {
            assert_eq!(a.vitals.health, 0);
            assert_eq!(a.journal.deaths, 1);
            assert_eq!(drops(&l), [374]);
        }
    }
}

#[test]
fn interruptions_and_fatal_contact_do_not_claim_a_last_tick_apple() {
    for case in [
        "early",
        "slot",
        "mining",
        "inventory",
        "fire",
        "depart",
        "reload",
        "different",
    ] {
        let (mut l, mut w, mut a) = serving(Stack::one(701), 0);
        a.mode = Mode::Hardcore;
        l.rules.difficulty = Difficulty::Peaceful;
        a.vitals.health = 1;
        due(&mut a, 79);
        match case {
            "early" => l.time -= 1,
            "fire" => a.vitals.fire_ticks = 20,
            "depart" => {
                l.depart_world(&mut w, &mut a, AIM.feet);
                a.journey.teleported(Dimension::Nether);
            }
            "reload" => a = reload(&a),
            "different" => a.pack.items.belt[0] = Some(Stack::one(322)),
            _ => (),
        }
        let cmd = if case == "inventory" {
            Command::Inventory
        } else {
            Command::EndMeal
        };
        finish(
            &mut l,
            &mut w,
            &mut a,
            usize::from(case == "slot"),
            case == "mining",
            Some(cmd),
        );
        assert_eq!(a.vitals.health, 0, "{case}");
        assert_eq!(a.journal.deaths, 1, "{case}");
        assert_eq!(a.journal.used.get(&701), None, "{case}");
        assert_eq!(a.gear.absorption(), 0);
        assert_eq!(drops(&l), [if case == "different" { 322 } else { 701 }]);
        assert_eq!(a.station, Station::Closed);
    }
}

#[test]
fn recovery_and_repeat_use_see_the_completed_meal() {
    let (mut l, mut w, mut a) = serving(Stack::one(297), 19);
    a.vitals.health = 15;
    due(&mut a, 9);
    finish(&mut l, &mut w, &mut a, 0, false, Some(Command::EndMeal));
    assert_eq!(a.vitals.exact_health(), 16.);
    assert_eq!(json!(a.vitals)["exhaustion"], 6.);

    for food in [14, 19] {
        let (mut l, mut w, mut a) = serving(
            Stack {
                count: 2,
                ..Stack::one(297)
            },
            food,
        );
        l.rules.difficulty = Difficulty::Peaceful;
        due(&mut a, 19);
        finish(&mut l, &mut w, &mut a, 0, false, Some(Command::RepeatUse));
        assert_eq!((a.vitals.food, a.vitals.saturation), (20, 7.));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(297)));
        assert_eq!(a.journal.used.get(&297), Some(&1));
        assert!(!a.holding_meal());
    }
}

#[test]
fn creative_and_standalone_ticks_never_owe_a_food_step() {
    let (mut l, mut w, mut a) = serving(Stack::one(701), 10);
    a.mode = Mode::Creative;
    a.vitals.exhaust(5.);
    finish(&mut l, &mut w, &mut a, 0, false, Some(Command::EndMeal));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(701)));
    assert_eq!(a.journal.used.get(&701), None);
    assert_eq!(a.vitals.food, 20);
    assert_eq!(a.gear.absorption_ticks(), 2400);

    let (mut l, mut w, mut a) = serving(Stack::one(297), 10);
    a.vitals.exhaust(8.1);
    let mut p = Player::new(w.seed());
    p.feet = AIM.feet;
    l.tick_avatar(&mut w, &mut a, &mut p, false);
    assert_eq!(a.vitals.food, 9);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(297)));
}

#[test]
fn starvation_sees_the_same_golden_heart_expiry_with_or_without_a_drink() {
    for ticks in [1, 2] {
        for item in [None, Some(373), Some(677), Some(260), Some(335)] {
            let (mut l, mut w, mut a) = match item {
                Some(id) => serving(Stack::one(id), 0),
                None => (
                    Life::default(),
                    World::with_generator(37, Generator::Void),
                    Explorer::default(),
                ),
            };
            l.rules.difficulty = Difficulty::Hard;
            a.vitals.health = 1;
            a.vitals.food = 0;
            a.vitals.saturation = 0.;
            due(&mut a, 79);
            let mut gear = json!(a.gear);
            gear["absorption"] = json!({"points": 4, "ticks": 0, "regular_ticks": ticks});
            a.gear = serde_json::from_value(gear).unwrap();
            // Reject the bite without skipping this tick's starvation damage.
            if item == Some(260) {
                a.pack.items.belt[0] = Some(Stack::one(297));
            }
            finish(
                &mut l,
                &mut w,
                &mut a,
                0,
                false,
                item.map(|_| Command::EndMeal),
            );
            let protected = ticks == 2 && item != Some(335);
            assert_eq!(a.vitals.health, u8::from(protected), "{item:?}, {ticks}");
            assert_eq!(a.journal.deaths, u32::from(!protected));
            assert_eq!(a.gear.absorption(), if protected { 3 } else { 0 });
            assert_eq!(a.journal.used.get(&260), None);
        }
    }
}

#[test]
fn a_regeneration_pulse_can_save_a_starving_player_before_food_settles() {
    let mut l = Life::default();
    let mut w = World::with_generator(37, Generator::Void);
    let mut a = Explorer::default();
    l.rules.difficulty = Difficulty::Hard;
    a.vitals.health = 1;
    a.vitals.food = 0;
    a.vitals.saturation = 0.;
    due(&mut a, 79);
    a.gear.effects.push(crate::alchemy::Dose {
        effect: Effect::Regeneration,
        ticks: 50,
        amplifier: 0,
        splash: false,
    });
    finish(&mut l, &mut w, &mut a, 0, false, None);
    assert_eq!(a.vitals.health, 1);
    assert_eq!(a.journal.deaths, 0);
    assert_eq!(a.gear.effects[0].ticks, 49);
}

#[test]
fn a_book_or_tack_command_cannot_preserve_a_meal_across_a_slot_change() {
    let mut text = ['\0'; 32];
    text[0] = 'A';
    for command in [
        Command::WriteBook {
            slot: 1,
            expected: 0,
            revision: 0,
            page: 0,
            text,
        },
        Command::TakeBook {
            at: [0, 116, -1],
            expected: 0,
        },
        Command::HorseSlot {
            id: 0,
            slot: horses::TackSlot::Saddle,
            expected: None,
        },
    ] {
        let (mut l, mut w, mut a) = serving(Stack::one(297), 10);
        a.pack.items.belt[1] = Some(Stack::one(386));
        l.time -= 1;
        finish(&mut l, &mut w, &mut a, 1, false, Some(command));
        let book = a.pack.items.belt[1].unwrap();
        assert_eq!(book.id, 386);
        assert_eq!(book.meta != 0, matches!(command, Command::WriteBook { .. }));
        assert!(!a.holding_meal());
        assert!(a.interaction.gesture(l.time).meal_tick.is_none());
        l.time += 1;
        finish(&mut l, &mut w, &mut a, 0, false, None);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(297)));
        assert_eq!(a.journal.used.get(&297), None);
        assert_eq!(a.vitals.food, 10);
    }
}
