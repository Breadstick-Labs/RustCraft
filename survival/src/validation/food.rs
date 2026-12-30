use super::record;
use crate::{
    Stack,
    alchemy::Effect,
    item,
    life::{Aim, Command, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::World;
use serde_json::json;

// Item, hunger gain, saturation gain in tenths (capped at the new food level).
const FOODS: [(u16, u8, u16); 38] = [
    (199, 2, 4),
    (260, 4, 24),
    (282, 6, 72),
    (297, 5, 60),
    (319, 3, 18),
    (320, 8, 128),
    (322, 4, 96),
    (349, 2, 4),
    (350, 5, 60),
    (357, 2, 4),
    (360, 2, 12),
    (363, 3, 18),
    (364, 8, 128),
    (365, 2, 12),
    (366, 6, 72),
    (367, 4, 8),
    (375, 2, 32),
    (411, 3, 18),
    (412, 5, 60),
    (413, 10, 120),
    (423, 2, 12),
    (424, 6, 96),
    (515, 1, 2),
    (516, 2, 4),
    (517, 6, 96),
    (518, 1, 2),
    (584, 6, 144),
    (585, 3, 36),
    (650, 4, 24),
    (656, 1, 6),
    (657, 2, 4),
    (659, 1, 6),
    (660, 5, 60),
    (661, 2, 12),
    (685, 1, 12),
    (686, 6, 72),
    (701, 4, 96),
    (720, 8, 48),
];

const AIM: Aim = Aim {
    feet: [0.5, 115., 0.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: None,
    can_place: false,
};

fn eat(w: &mut World, life: &mut Life, actor: &mut Explorer, id: u16) -> u64 {
    actor.pack.items.belt[0] = Some(Stack::one(id));
    let start = life.time;
    let before = actor.vitals.food;
    life.act(w, actor, AIM, false, Some(Command::Use));
    while actor.interaction.eating() {
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(id)));
        assert_eq!(actor.vitals.food, before);
        assert!(life.time - start < 32);
        life.time += 1;
        life.act(w, actor, AIM, false, None);
    }
    let ticks = life.time - start;
    assert_eq!(
        ticks,
        if before < 20 || actor.mode == Mode::Creative || matches!(id, 322 | 335 | 650 | 701) {
            if id == 656 { 16 } else { 32 }
        } else {
            0
        }
    );
    ticks
}

#[test]
fn food_only_costs_an_item_when_eaten_and_stays_within_both_meters() {
    let mut world = World::new(441);
    let mut life = Life::default();
    for (id, points, tenths) in FOODS {
        let name = item(id).unwrap().name;
        let mut actor = Explorer::default();
        actor.vitals.saturation = 0.;
        actor.vitals.food = 10;
        let ticks = eat(&mut world, &mut life, &mut actor, id);
        let food_gain = actor.vitals.food - 10;
        let sat = (actor.vitals.saturation * 10.).round() as u16;
        assert_eq!((food_gain, sat), (points, tenths), "{name}");
        let empty = matches!(id, 282 | 413 | 686).then(|| Stack::one(281));
        assert_eq!(actor.pack.items.belt[0], empty, "{name}");
        let mut full = Explorer::default();
        eat(&mut world, &mut life, &mut full, id);
        let ate_full = full.pack.items.belt[0].is_none();
        assert_eq!(ate_full, matches!(id, 322 | 650 | 701), "{name}");
        assert_eq!(full.vitals.food, 20);
        assert!(full.vitals.saturation <= 20.);
        if !ate_full {
            assert_eq!(full.pack.items.belt[0], Some(Stack::one(id)));
            assert!(full.gear.effects.is_empty());
        }
        let mut builder = Explorer::default();
        builder.mode = Mode::Creative;
        builder.vitals.food = 15;
        eat(&mut world, &mut life, &mut builder, id);
        assert_eq!(builder.pack.items.belt[0], Some(Stack::one(id)));
        record(
            "food",
            id,
            json!({"name":name,"ticks":ticks,"food_gain":food_gain,"saturation_tenths":sat,
            "ate_full":ate_full,"container":actor.pack.items.belt[0].map(|s|s.id)}),
        );
    }
}

#[test]
fn scarce_food_and_risky_ingredients_work_from_the_hotbar() {
    let mut world = World::new(718);
    let mut life = Life::default();
    for (id, effect, ticks) in [(322, Effect::Regeneration, 100), (375, Effect::Poison, 100)] {
        let mut actor = Explorer::default();
        actor.vitals.food = 12;
        actor.vitals.health = 10;
        eat(&mut world, &mut life, &mut actor, id);
        let dose = actor.gear.effects.first().expect("missing food effect");
        assert_eq!((dose.effect, dose.ticks), (effect, ticks));
        assert_eq!(dose.amplifier, u8::from(id == 322));
        if id == 322 {
            assert_eq!(
                (actor.gear.absorption(), actor.gear.absorption_ticks()),
                (4, 2400)
            );
        }
        let actual_ticks = dose.ticks;
        let mut saved: Explorer =
            serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
        eat(&mut world, &mut life, &mut saved, 335);
        assert!(saved.gear.effects.is_empty());
        for t in 1..=ticks {
            life.time += 1;
            life.tick_actor(&mut world, &mut actor, AIM.feet, false);
            assert_eq!(actor.gear.active(effect).is_some(), t < ticks);
        }
        assert_eq!(actor.vitals.health, if id == 322 { 14 } else { 6 });
        record(
            "meal_effect",
            id,
            json!({"name":item(id).unwrap().name,"effect":format!("{effect:?}"),
           "ticks":actual_ticks,"milk_cleared":saved.gear.effects.is_empty()}),
        );
    }
}

#[test]
fn risky_meals_are_repeatable_and_exhaustion_stops_after_milk() {
    let mut world = World::new(144);
    let mut life = Life::default();
    const N: u64 = 2048;
    for (id, expected_percent) in [(365, 30), (367, 80)] {
        let mut affected = 0;
        let mut sample = None;
        for owner in 1..=N {
            let mut actor = Explorer::default();
            actor.owner = owner;
            actor.vitals.food = 8;
            actor.vitals.saturation = 0.;
            let mut replay = actor.clone();
            let start = life.time;
            eat(&mut world, &mut life, &mut actor, id);
            life.time = start;
            eat(&mut world, &mut life, &mut replay, id);
            assert_eq!(actor.gear.effects, replay.gear.effects);
            assert_eq!(actor.journal.used[&id], 1);
            if let Some(dose) = actor.gear.effects.first() {
                assert_eq!((dose.effect, dose.ticks), (Effect::Hunger, 600));
                affected += 1;
                sample = Some(actor);
            }
        }
        assert!(
            (affected * 100 / N).abs_diff(expected_percent) <= 4,
            "{id} affected {affected}/{N}"
        );
        let mut actor = sample.unwrap();
        assert_eq!(actor.condition_label().as_deref(), Some("Hunger 30s"));
        let ticks = actor.gear.effects[0].ticks;
        actor.vitals.exhaust(3.);
        let mut treated: Explorer =
            serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
        assert_eq!(treated.gear.effects, actor.gear.effects);
        eat(&mut world, &mut life, &mut treated, 335);
        assert!(treated.gear.effects.is_empty());
        assert!(treated.condition_label().is_none());
        for t in 1..=ticks {
            life.time += 1;
            for player in [&mut actor, &mut treated] {
                life.tick_actor(&mut world, player, AIM.feet, false);
            }
            assert_eq!(actor.gear.active(Effect::Hunger).is_some(), t < ticks);
        }
        assert!(actor.vitals.saturation < treated.vitals.saturation);
        record(
            "meal_effect",
            id,
            json!({"name":item(id).unwrap().name,"effect":"Hunger","ticks":ticks,
            "milk_cleared":treated.gear.effects.is_empty(), "samples":N,"affected":affected}),
        );
    }
}

#[test]
fn nearby_meal_cues_follow_the_actual_serving_at_every_release_boundary() {
    use crate::life::ActionSound::{Bite, Finish, Gulp, Sip};

    let mut world = World::new(43);
    let meals = FOODS
        .into_iter()
        .map(|(id, points, _)| (id, points, if id == 656 { 16 } else { 32 }))
        .chain([(335, 0, 32), (620, 6, 40), (677, 0, 32), (682, 6, 32)]);
    for (id, points, duration) in meals {
        let (chew, finish) = if matches!(id, 335 | 620 | 677) {
            (Sip, Gulp)
        } else {
            (Bite, Finish)
        };
        let container = match id {
            282 | 413 | 682 | 686 => Some(281),
            335 => Some(325),
            620 => Some(374),
            _ => None,
        };
        for release in 1..=duration + 1 {
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.vitals.food = 2;
            actor.vitals.saturation = 0.;
            actor.pack.items.belt[0] = Some(Stack::one(id));
            let key = format!("{id}/{release}");
            let mut sounds = Vec::new();
            let mut cutoffs = Vec::new();
            let mut frames = Vec::new();
            let mut active = 0;
            // Start off the global eight-tick boundary. Stale feedback can
            // span snapshots, but never count one sound more than once.
            let start = 157;
            for tick in 0..=duration + rustcraft_voxel::SOUND_WINDOW {
                life.time = start + tick;
                let command = if tick == 0 {
                    Some(Command::Use)
                } else {
                    (tick == release).then_some(Command::EndMeal)
                };
                life.act(&mut world, &mut actor, AIM, false, command);
                let gesture = actor.interaction.gesture(life.time);
                frames.push(gesture);
                let in_progress = tick < release.min(duration);
                // Observers use the same 32 phases even for a longer drink.
                assert_eq!(
                    gesture.meal_tick,
                    in_progress.then_some((tick * 32 / duration) as u8),
                    "{key} at {tick}"
                );
                active += u8::from(gesture.meal_tick.is_some());

                let done = tick >= duration && release >= duration;
                assert_eq!(
                    actor.vitals.food,
                    2 + if done { points } else { 0 },
                    "{key} at {tick}"
                );
                assert_eq!(
                    actor.pack.items.belt[0],
                    if done {
                        container.map(Stack::one)
                    } else {
                        Some(Stack::one(id))
                    },
                    "{key} at {tick}"
                );
                let expected = match tick {
                    10 | 20 | 30 if in_progress && id == 620 => Some(chew),
                    8 | 16 | 24 if in_progress && id != 620 => Some(chew),
                    t if t == duration && done => Some(finish),
                    _ => None,
                };
                let due = gesture.sound.and_then(|(at, cue)| {
                    assert!((start..=life.time).contains(&at));
                    (at == life.time).then_some(cue)
                });
                assert_eq!(due, expected, "{key} at {tick}");
                if let Some(sound) = due {
                    sounds.push((tick, sound));
                    cutoffs.push(super::cue_cutoff(gesture, life.time));
                }
            }
            let held = actor.pack.items.belt[0].map(|item| item.id);
            let replays = super::sparse_cues(start, &frames, &sounds);
            record(
                "meal_cue",
                key,
                json!({
                    "item":id,"active":active,"completed":held != Some(id),
                    "in_hand":held,"food_gain":actor.vitals.food - 2,"replays":replays,"sounds":sounds,"cutoffs":cutoffs
                }),
            );
        }
    }
}

#[test]
fn animal_products_reject_corrupt_ingredients_and_full_bowls_do_not_stack() {
    for id in [411, 412, 413, 415, 423, 424, 701] {
        let held = Stack::one(id);
        assert!(held.requires_block_palette());
        assert!(held.valid());
        let value = serde_json::to_value(held).unwrap();
        assert_eq!(value["meta"], serde_json::json!({"material":0}));
        assert_eq!(serde_json::from_value::<Stack>(value).unwrap(), held);
        for bad in [
            Stack { meta: 1, ..held },
            Stack { count: 0, ..held },
            Stack {
                count: if id == 413 { 2 } else { 65 },
                ..held
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
            assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
        }
    }
}

#[test]
fn golden_fruit_requires_a_full_ring_of_the_right_metal() {
    use crate::alchemy::{CARROT, GOLDEN_CARROT};
    for (fruit, metal, result) in [
        (260, 266, 322),
        (360, 371, 382),
        (CARROT, 371, GOLDEN_CARROT),
    ] {
        let mut pack = crate::Pack::default();
        pack.grid.slots = [Some(Stack::one(metal)); 9];
        pack.grid.slots[4] = Some(Stack::one(fruit));
        assert_eq!(pack.grid.result(false), None);
        assert_eq!(pack.grid.result(true), Some(Stack::one(result)));
        pack.grid.slots[8] = None;
        assert_eq!(pack.grid.result(true), None);
        let wrong = if metal == 266 { 371 } else { 266 };
        pack.grid.slots[8] = Some(Stack::one(wrong));
        assert_eq!(pack.take_result(true, None), None);
        assert_eq!(pack.grid.slots[4], Some(Stack::one(fruit)));
        assert_eq!(pack.grid.slots[8], Some(Stack::one(wrong)));
        pack.grid.slots[8] = Some(Stack::one(metal));
        assert_eq!(pack.take_result(true, None), Some(Stack::one(result)));
        assert!(pack.grid.slots.iter().all(Option::is_none));
    }
    let mut pack = crate::Pack::default();
    pack.grid.slots = [Some(Stack::one(41)); 9];
    pack.grid.slots[4] = Some(Stack::one(260));
    assert_eq!(pack.grid.result(true), None);
    pack.grid.slots = [None; 9];
    pack.grid.slots[0] = Some(Stack::one(360));
    pack.grid.slots[1] = Some(Stack::one(371));
    assert_eq!(pack.grid.result(true), None);
}

#[test]
fn cookie_restores_two_points_and_a_small_saturation_reserve() {
    let mut actor = Explorer::default();
    actor.vitals.food = 0;
    actor.vitals.saturation = 0.;
    eat(&mut World::new(441), &mut Life::default(), &mut actor, 357);
    assert_eq!(actor.vitals.food, 2);
    assert!((actor.vitals.saturation - 0.4).abs() < 1e-5);
}

#[test]
fn pumpkin_pie_from_a_pocket_grid_keeps_ingredients_and_servings_distinct() {
    let mut pack = crate::Pack::default();
    for (cell, id) in [(0, 353), (3, 344), (4, 86)] {
        pack.grid.slots[cell] = Some(Stack::one(id));
    }
    let pie = Stack::one(720);
    assert_eq!(pack.take_result(false, None), Some(pie));
    assert!(pack.grid.slots.iter().all(Option::is_none));
    let saved: crate::Pack = serde_json::from_slice(&serde_json::to_vec(&pack).unwrap()).unwrap();
    assert_eq!(saved.cursor, Some(pie));
    for id in [86, 353, 344, 103, 382, 296] {
        assert!(!crate::life::consumable(id));
    }
    assert!(Stack { count: 64, ..pie }.valid());
    assert!(!Stack { count: 65, ..pie }.valid());
    let invalid = Stack { meta: 1, ..pie };
    let bytes = serde_json::to_vec(&invalid).unwrap();
    assert!(serde_json::from_slice::<Stack>(&bytes).is_err());
    assert!(!invalid.valid());
    assert!(!invalid.valid_for_transfer());
}

#[test]
fn creative_servings_keep_the_stack_and_apply_effects_even_when_full() {
    let mut world = World::new(201);
    let mut life = Life::default();
    for (id, absorption, effect) in [
        (322, 4, Effect::Regeneration),
        (701, 16, Effect::Regeneration),
        (375, 0, Effect::Poison),
    ] {
        let mut actor = Explorer::default();
        actor.mode = Mode::Creative;
        assert_eq!(eat(&mut world, &mut life, &mut actor, id), 32);
        assert_eq!(actor.gear.absorption(), absorption);
        assert!(actor.gear.active(effect).is_some());
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(id)));
        assert!(!actor.journal.used.contains_key(&id));
        assert!(actor.journal.has(crate::progress::Goal::Eat));
        assert_eq!(actor.journal.diet_count(), (1, 40));
    }
}

#[test]
fn chorus_fruit_moves_only_on_completion_and_cools_down_across_slots_and_reload() {
    use rustcraft_voxel::{Block, Generator};
    let mut world = World::with_generator(228, Generator::End);
    for x in -8..=8 {
        for z in -8..=8 {
            for y in 105..=114 {
                world.set(x, y, z, Block::Stone);
            }
        }
    }
    let mut actor = Explorer::default();
    let mut life = Life::default();
    let fruit = Some(Stack::one(650));
    actor.pack.items.belt[..2].fill(fruit);
    life.act(&mut world, &mut actor, AIM, false, Some(Command::Eat));
    assert!(actor.interaction.eating());
    life.time += 31;
    let cancel = life.act(&mut world, &mut actor, AIM, false, Some(Command::EndMeal));
    assert_eq!(cancel.teleport, None);
    assert_eq!(actor.pack.items.belt[0], fruit);
    assert!(
        serde_json::to_value(&actor)
            .unwrap()
            .get("fruit_cooldown")
            .is_none()
    );
    life.act(&mut world, &mut actor, AIM, false, Some(Command::Eat));
    for _ in 1..32 {
        life.time += 1;
        assert!(
            life.act(&mut world, &mut actor, AIM, false, None)
                .teleport
                .is_none()
        );
    }
    life.time += 1;
    let point = life
        .act(&mut world, &mut actor, AIM, false, None)
        .teleport
        .unwrap();
    assert_eq!(point[1], 115.);
    assert_ne!(point, AIM.feet);
    assert!((point[0] - 0.5).abs() <= 8. && (point[2] - 0.5).abs() <= 8.);
    assert_eq!(actor.pack.items.belt[0], None);
    let mut saved = serde_json::to_value(&actor).unwrap();
    assert_eq!(saved["fruit_cooldown"], 20);
    actor = serde_json::from_value(saved.clone()).unwrap();
    saved["fruit_cooldown"] = 21.into();
    assert!(serde_json::from_value::<Explorer>(saved).is_err());
    let other = Aim {
        slot: 1,
        feet: point,
        ..AIM
    };
    for tick in 1..=20 {
        life.time += 1;
        life.tick_actor(&mut world, &mut actor, point, false);
        life.act(&mut world, &mut actor, other, false, Some(Command::Eat));
        assert_eq!(actor.interaction.eating(), tick == 20);
        assert_eq!(actor.pack.items.belt[1], fruit);
    }
}

#[test]
fn failed_chorus_teleport_still_costs_one_serving_and_delays_the_next() {
    let mut world = World::with_generator(37, rustcraft_voxel::Generator::Void);
    let mut actor = Explorer::default();
    actor.vitals.food = 3;
    actor.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(650)
    });
    let aim = Aim {
        feet: [400.5, 6., 400.5],
        ..AIM
    };
    let mut life = Life::default();
    life.act(&mut world, &mut actor, aim, false, Some(Command::Eat));
    life.time += 32;
    let outcome = life.act(&mut world, &mut actor, aim, false, None);
    assert_eq!(outcome.teleport, None);
    assert!(!actor.interaction.eating());
    assert_eq!(actor.vitals.food, 7);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(650)));
    life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
    assert!(!actor.interaction.eating());
    assert_eq!(actor.journal.used[&650], 1);
}

#[test]
fn diet_counts_completed_foods_independently_of_other_uses_and_rewards_once() {
    use crate::progress::Goal;
    let mut actor = Explorer::default();
    let mut w = World::new(1205);
    let mut life = Life::default();
    // Existing saves include all kinds of uses, including planting and trading.
    actor.journal.used.insert(585, 5);
    let mut old = serde_json::to_value(&actor).unwrap();
    old["journal"].as_object_mut().unwrap().remove("diet");
    let mut actor: Explorer = serde_json::from_value(old).unwrap();
    assert_eq!(actor.journal.diet_count(), (0, 40));
    let expected: Vec<_> = FOODS.iter().map(|r| r.0).chain([620, 682]).collect();
    for (index, &id) in expected.iter().enumerate() {
        actor.vitals.food = 0;
        actor.vitals.saturation = 0.;
        let meal = Stack {
            meta: if id == 682 { 6 } else { 0 },
            ..Stack::one(id)
        };
        actor.pack.items.belt[0] = Some(meal);
        life.act(&mut w, &mut actor, AIM, false, Some(Command::Eat));
        life.time += if id == 620 {
            39
        } else if id == 656 {
            15
        } else {
            31
        };
        life.act(&mut w, &mut actor, AIM, false, None);
        assert_eq!(actor.journal.diet_count().0 as usize, index);
        assert!(actor.journal.missing_foods().any(|item| item == id));
        life.time += 1;
        life.act(&mut w, &mut actor, AIM, false, Some(Command::EndMeal));
        assert!(actor.journal.has(Goal::Eat), "{id}");
        assert_eq!(actor.journal.diet_count().0 as usize, index + 1, "{id}");
        assert_eq!(actor.journal.has(Goal::Diet), index == 39);
        assert_eq!(actor.gear.levels == 0, index != 39);
        actor = serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
    }
    let mut reward = Explorer::default();
    reward.gear.gain(100);
    for _ in 0..2 {
        actor.vitals.food = 0;
        eat(&mut w, &mut life, &mut actor, 260);
        assert_eq!(actor.journal.diet_count(), (40, 40));
        assert_eq!(
            (actor.gear.levels, actor.gear.progress),
            (reward.gear.levels, reward.gear.progress)
        );
    }
}

#[test]
fn becoming_full_during_a_bite_finishes_one_meal_without_starting_another() {
    let mut world = World::new(49);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    actor.vitals.food = 19;
    actor.vitals.saturation = 0.;
    actor.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(297)
    });
    life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
    assert!(actor.interaction.eating());
    for tick in 1..=32 {
        life.time = tick;
        if tick == 20 {
            // A Peaceful hunger pulse arrives before the bite is complete.
            actor.vitals.food = 20;
        }
        life.act(&mut world, &mut actor, AIM, false, None);
    }
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(297)));
    assert_eq!((actor.vitals.food, actor.vitals.saturation), (20, 6.));
    assert!(!actor.interaction.eating());
    life.act(&mut world, &mut actor, AIM, false, Some(Command::Use));
    assert!(!actor.interaction.eating());
}
