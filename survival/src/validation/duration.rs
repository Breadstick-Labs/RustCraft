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
                assert_eq!(actor.bed, Some([0, 116, -2]));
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
                    assert_eq!(actor.bed, Some([0, 116, -2]));
                }
            }
            let ticks = life.time - start;
            assert_eq!(ticks, if entered { 101 } else { 0 });
            assert_eq!(actor.bed, Some([0, 116, -2]));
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
fn cancelling_or_losing_a_bed_never_moves_the_clock() {
    for cause in ["use", "walk", "damage", "broken", "leave"] {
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
        assert_eq!(actor.bed, Some([0, 116, -2]));
        record(
            "wake",
            cause,
            json!({"material":26,"elapsed":105,"clock_after":life.world_time(),"resting":actor.interaction.resting()}),
        );
    }
}

#[test]
fn nearby_monster_after_entry_does_not_wake_the_player() {
    let (mut w, mut life, mut actor) = fixture();
    life.set_world_time(15000);
    life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
    assert!(actor.interaction.resting());
    life.entity(
        [3., 116., -2.],
        crate::life::Body::Creature(crate::life::Creature::Zombie),
        20,
    );
    life.time += crate::life::REST_TICKS;
    life.act(&mut w, &mut actor, AIM, false, None);
    assert_eq!(life.world_time(), 24000);
    assert!(!actor.interaction.resting());
    record(
        "wake",
        "approach",
        json!({"material":26,"elapsed":crate::life::REST_TICKS,"clock_after":life.world_time(),"resting":false}),
    );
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
            let recovery = if difficulty == Difficulty::Peaceful {
                (tick + 1) / 10
            } else {
                0
            };
            let meal = if tick < 32 { 0 } else { 6 };
            assert_eq!(player.vitals.food, (recovery + meal).min(20));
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

#[test]
fn hostile_neighborhood_distinguishes_living_threats_from_neutral_animals() {
    use crate::life::{Body, Creature::*};
    use crate::progress::Mode;
    for (kind, unsafe_here) in [
        (Skeleton, true),
        (Stray, true),
        (Bogged, true),
        (Husk, true),
        (Breeze, true),
        (Zombie, true),
        (Spider, true),
        (CaveSpider, true),
        (Silverfish, true),
        (Creeper, true),
        (Blaze, true),
        (Enderman, true),
        (Sheep, false),
        (Cow, false),
        (Pig, false),
        (Chicken, false),
        (Mooshroom, false),
        (Wolf, false),
        (Squid, false),
        (Villager, false),
        (Horse, false),
        (TropicalFish, false),
        (Cod, false),
        (Salmon, false),
        (Pufferfish, false),
        (GlowSquid, false),
        (Bee, false),
        (SnowGolem, false),
        (Pigman, false),
        (Ghast, false),
        (Slime, false),
        (MagmaCube, false),
    ] {
        let (mut world, mut life, _) = fixture();
        life.set_world_time(15000);
        // The corner is inside the bed neighborhood despite being outside a sphere of radius 8.
        life.entity([8.4, 121., 6.4], Body::Creature(kind), kind.max_hp());
        for (name, mode, hp, y, at_risk) in [
            ("near", Mode::Survival, 10, 121., unsafe_here),
            ("above", Mode::Survival, 10, 122., false),
            ("dead", Mode::Survival, 0, 121., false),
            ("builder", Mode::Creative, 10, 121., false),
        ] {
            let mut a = Explorer::default();
            a.mode = mode;
            life.entities[0].health = hp.min(kind.max_hp());
            life.entities[0].at[1] = y;
            life.act(&mut world, &mut a, AIM, false, Some(Command::Use));
            assert_eq!(a.interaction.resting(), !at_risk, "{kind:?} {name}");
            assert_eq!(
                a.journal.has(crate::progress::Goal::Sleep),
                !at_risk,
                "{kind:?} {name}"
            );
            assert_eq!(a.bed, Some([0, 116, -2]));
            if at_risk {
                assert_eq!(a.interaction.message(life.time), Some(Feedback::Unsafe));
            }
            record(
                "sleep_threat",
                format!("{kind:?}/{name}"),
                json!({"material":26,"blocked":!a.interaction.resting(),"checkpoint":a.bed.is_some()}),
            );
        }
    }
}

#[test]
fn missing_part_range_and_blocked_wake_cannot_replace_a_good_checkpoint() {
    for reason in ["orphan", "distant", "blocked", "closed_later"] {
        let (mut w, mut life, mut a) = fixture();
        w.set(0, 116, -2, Block::BedFootNorth);
        w.set(0, 115, -3, Block::Stone);
        if reason != "orphan" {
            w.set(0, 116, -3, Block::BedHeadNorth);
        }
        let mut aim = AIM;
        if reason == "distant" {
            aim.feet[2] = 1.51;
        }
        let trap = |w: &mut World| {
            for x in -1..=1 {
                for z in -4..=-1 {
                    w.set(x, 117, z, Block::Stone);
                }
            }
        };
        if reason == "blocked" {
            trap(&mut w);
        }
        life.set_world_time(17000);
        a.bed = Some([2, 33, 4]);
        life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        let entered = a.interaction.resting();
        assert_eq!(entered, reason == "closed_later");
        if entered {
            trap(&mut w);
            life.time += 101;
            life.act(&mut w, &mut a, aim, false, None);
            assert_eq!(
                a.interaction.message(life.time),
                Some(Feedback::Interrupted)
            );
            assert_eq!(life.world_time(), 17101);
            a.vitals.health = 0;
            let out = life.act(&mut w, &mut a, aim, false, Some(Command::Respawn));
            assert!(out.teleport.is_some());
            assert!(a.bed.is_none());
        } else {
            assert_eq!(a.bed, Some([2, 33, 4]));
            assert_eq!(
                a.interaction.message(life.time),
                Some(if reason == "distant" {
                    Feedback::TooFar
                } else {
                    Feedback::BedBlocked
                })
            );
        }
        record(
            "sleep_space",
            reason,
            json!({"material":26,"entered":entered,"clock_skipped":life.world_time()>=24000,"bed_saved":a.bed.is_some()}),
        );
    }
}

#[test]
fn a_rest_survives_placement_repeats_and_damage_after_healing_wakes_the_player() {
    let (mut w, mut life, mut a) = fixture();
    life.set_world_time(15000);
    a.vitals.health = 14;
    a.pack.items.belt[0] = Some(Stack::one(5));
    life.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    for t in 1..=40 {
        life.time += 1;
        if t == 5 {
            a.vitals.health = 18;
        }
        if t == 40 {
            a.vitals.hit(1);
        }
        life.act(
            &mut w,
            &mut a,
            AIM,
            false,
            (t % 4 == 0).then_some(Command::RepeatUse),
        );
        assert_eq!(a.interaction.resting(), t < 40);
    }
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(5)));
    assert_eq!(
        a.interaction.message(life.time),
        Some(Feedback::Interrupted)
    );
}

#[test]
fn daylight_checkpoint_and_side_of_approach_survive_reload() {
    for side in [-1, 1] {
        let (mut w, mut life, mut a) = fixture();
        w.set(0, 116, -2, Block::BedFootNorth);
        w.set(0, 116, -3, Block::BedHeadNorth);
        for x in -1..=1 {
            w.set(x, 115, -3, Block::Stone);
        }
        life.set_world_time(6000);
        let mut aim = AIM;
        aim.feet[0] += side as f32;
        life.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert!(!a.interaction.resting());
        assert!(!a.journal.has(crate::progress::Goal::Sleep));
        let mut a: Explorer = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
        assert_eq!(a.bed, Some([0, 116, -3]));
        assert_eq!(a.home_position(&mut w), [side as f32 + 0.5, 116., -2.5]);
        w.set(side, 116, -3, Block::Lava);
        assert_ne!(a.home_position(&mut w), [side as f32 + 0.5, 116., -2.5]);
    }
}
