//! Check elapsed ticks and the state on either side of completion.
use super::record;
use crate::{
    Difficulty, Stack,
    environment::Weather,
    life::{Aim, Command, Explorer, Feedback, Life},
};
use rustcraft_voxel::{Block, World};
use serde_json::json;

const AIM: Aim = Aim {
    feet: [0.5, 116., 0.5],
    direction: [0., -0.5, -0.866_025_4],
    slot: 0,
    hit: Some(([0, 116, -2], [0, 117, -2])),
    can_place: true,
};

fn fixture() -> (World, Life, Explorer) {
    let mut world = World::new(79);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.tick(&mut world, &[]);
    world.set(0, 115, 0, Block::Stone);
    world.set(0, 115, -2, Block::Stone);
    world.set(0, 116, -2, Block::Bed);
    (world, life, Explorer::default())
}

#[test]
fn sleep_entry_boundaries_respect_weather_and_the_simulation_clock() {
    use Weather::*;
    for (weather, hour, allowed) in [
        (Clear, 12522, false),
        (Clear, 12523, true),
        (Clear, 23477, true),
        (Clear, 23478, false),
        (Rain, 12001, false),
        (Rain, 12002, true),
        (Rain, 23998, true),
        (Rain, 23999, false),
        (Thunder, 0, true),
        (Thunder, 6000, true),
        (Thunder, 18000, true),
    ] {
        for advance in [true, false] {
            let (mut w, mut life, mut actor) = fixture();
            life.environment.weather = weather;
            life.rules.advance_time = advance;
            life.set_world_time(hour);
            let start = life.time;
            life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
            let entered = actor.interaction.resting();
            assert_eq!(entered, allowed, "{weather:?} {hour}");
            assert_eq!(life.world_time(), hour);
            if !entered {
                assert_eq!(actor.interaction.message(start), Some(Feedback::NightOnly));
                assert_eq!(actor.bed, None);
            }
            while actor.interaction.resting() {
                assert!(life.time - start < 101);
                let previous = life.world_time();
                life.tick(&mut w, &[]);
                let before = life.world_time();
                assert_eq!(before, previous + u64::from(advance));
                life.tick_actor(&mut w, &mut actor, AIM.feet, false);
                life.act(&mut w, &mut actor, AIM, false, None);
                if life.time - start < 101 {
                    assert_eq!(life.world_time(), before);
                    assert!(actor.bed.is_none());
                }
            }
            let ticks = life.time - start;
            assert_eq!(ticks, if entered { 101 } else { 0 });
            assert_eq!(actor.bed.is_some(), entered);
            let now = life.world_time();
            // A late rain entry may cross midnight without a time jump.
            assert_eq!(
                now,
                if advance && entered {
                    (hour + ticks).max(24000)
                } else {
                    hour
                }
            );
            record(
                "sleep",
                format!("{weather:?}/{hour}/{advance}"),
                json!({"material":26,"weather":format!("{weather:?}"),"hour":hour,"advance_time":advance,
                    "entered":entered,"ticks":ticks,"clock_after":now,"bed_saved":actor.bed.is_some()}),
            );
        }
    }
}

#[test]
fn cancelling_or_losing_a_bed_leaves_the_day_and_previous_spawn_alone() {
    for cause in ["use", "walk", "damage", "broken", "leave", "unsafe"] {
        let (mut w, mut life, mut actor) = fixture();
        actor.bed = Some([5, 117, 5]);
        life.set_world_time(15000);
        life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
        assert!(actor.interaction.resting());
        for t in 1..=105 {
            life.tick(&mut w, &[]);
            if t == 55 {
                match cause {
                    "damage" => actor.vitals.hit(2),
                    "broken" => {
                        life.change(&mut w, [0, 116, -2], Block::Air);
                    }
                    "leave" => life.depart(&mut actor, AIM.feet),
                    "unsafe" => life.entity(
                        [3., 116., -2.],
                        crate::life::Body::Creature(crate::life::Creature::Zombie),
                        20,
                    ),
                    _ => (),
                }
            }
            life.tick_actor(&mut w, &mut actor, AIM.feet, cause == "walk" && t == 55);
            life.act(
                &mut w,
                &mut actor,
                AIM,
                false,
                (cause == "use" && t == 55).then_some(Command::Use),
            );
            assert_eq!(actor.interaction.resting(), t < 55, "{cause}");
        }
        assert_eq!(life.world_time(), 15105);
        assert_eq!(actor.bed, Some([5, 117, 5]));
        record(
            "wake",
            cause,
            json!({"material":26,"elapsed":105,"clock_after":life.world_time(),"resting":actor.interaction.resting()}),
        );
    }
}

#[test]
fn hungry_player_can_stop_starvation_before_the_next_damage_tick() {
    for (difficulty, floor) in [
        (Difficulty::Peaceful, 20),
        (Difficulty::Easy, 10),
        (Difficulty::Normal, 1),
        (Difficulty::Hard, 0),
    ] {
        let (mut w, mut life, mut actor) = fixture();
        life.rules.difficulty = difficulty;
        actor.vitals.food = 0;
        actor.vitals.saturation = 0.;
        let mut first = None;
        for tick in 1..=1680 {
            life.time += 1;
            life.tick_actor(&mut w, &mut actor, AIM.feet, false);
            if actor.vitals.health < 20 {
                first.get_or_insert(tick);
            }
        }
        assert_eq!(first, (difficulty != Difficulty::Peaceful).then_some(80));
        assert_eq!(actor.vitals.health, floor);
        let mut player = Explorer::default();
        player.vitals.food = 0;
        player.vitals.saturation = 0.;
        player.pack.items.belt[0] = Some(Stack {
            count: 3,
            ..Stack::one(366)
        });
        let ground = Aim {
            hit: Some(([0, 115, -1], [0, 116, -1])),
            ..AIM
        };
        w.set(0, 115, -1, Block::Grass);
        for tick in 0..=200 {
            life.time += 1;
            life.tick_actor(&mut w, &mut player, AIM.feet, false);
            life.act(
                &mut w,
                &mut player,
                ground,
                false,
                match tick {
                    0 => Some(Command::Use),
                    32 => Some(Command::EndMeal),
                    _ => None,
                },
            );
            assert_eq!(player.vitals.food, if tick < 32 { 0 } else { 6 });
            assert_eq!(player.vitals.health, 20);
        }
        let left = player.pack.items.belt[0].unwrap().count;
        assert_eq!(left, 2);
        record(
            "starvation",
            format!("{difficulty:?}"),
            json!({"item":366,"first_damage":first,
            "floor":actor.vitals.health,"after_meal":player.vitals.health,"remaining":left}),
        );
    }
}

#[test]
fn a_press_is_not_a_meal_and_cannot_move_between_slots_or_saves() {
    for cause in [
        "release",
        "slot",
        "inventory",
        "pause",
        "reload",
        "death",
        "stack",
    ] {
        let (mut w, mut life, mut actor) = fixture();
        actor.vitals.food = 3;
        actor.pack.items.belt[0] = Some(Stack::one(366));
        actor.pack.items.belt[1] = Some(Stack::one(297));
        let mut aim = Aim { hit: None, ..AIM };
        life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
        assert!(actor.interaction.eating());
        for tick in 1..=64 {
            life.time += 1;
            let mut cmd = None;
            if tick == 31 {
                match cause {
                    "release" => cmd = Some(Command::EndMeal),
                    "slot" => aim.slot = 1,
                    "inventory" => cmd = Some(Command::Inventory),
                    "pause" => cmd = Some(Command::CancelWeapon),
                    "reload" => {
                        actor =
                            serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap()
                    }
                    "death" => actor.vitals.health = 0,
                    "stack" => actor.pack.items.belt[0] = Some(Stack::one(260)),
                    _ => unreachable!(),
                }
            }
            life.act(&mut w, &mut actor, aim, false, cmd);
            assert_eq!(actor.interaction.eating(), tick < 31, "{cause}");
        }
        assert_eq!(actor.vitals.food, 3);
        assert_eq!(
            actor.pack.items.belt[0],
            Some(Stack::one(if cause == "stack" { 260 } else { 366 }))
        );
        assert_eq!(actor.pack.items.belt[1], Some(Stack::one(297)));
        record(
            "cancel_meal",
            cause,
            json!({"item":366,"released_at":31,"food_gain":actor.vitals.food-3,
            "used":actor.journal.used.get(&366).copied().unwrap_or(0)}),
        );
    }
}
