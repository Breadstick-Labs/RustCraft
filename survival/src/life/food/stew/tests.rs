use crate::{
    CraftGrid, Inventory, Stack,
    alchemy::{Dose, Effect},
    life::{Aim, Command, Explorer, Life, consumable_stack},
    progress::Mode,
};
use rustcraft_voxel::{Block, World};

const FLOWERS: [(u16, u64, Effect, u16); 17] = [
    (37, 0, Effect::Saturation, 7),
    (250, 0, Effect::FireResistance, 60),
    (250, 1, Effect::Blindness, 220),
    (250, 2, Effect::Saturation, 7),
    (250, 3, Effect::JumpBoost, 100),
    (250, 4, Effect::Saturation, 7),
    (250, 5, Effect::Poison, 220),
    (250, 6, Effect::Weakness, 140),
    (250, 7, Effect::Regeneration, 140),
    (250, 8, Effect::Weakness, 140),
    (250, 9, Effect::NightVision, 100),
    (250, 10, Effect::Weakness, 140),
    (250, 11, Effect::Weakness, 140),
    (250, 12, Effect::Wither, 140),
    (4305, 0, Effect::Nausea, 140),
    (4306, 0, Effect::Blindness, 220),
    (4370, 0, Effect::NightVision, 100),
];

fn dose(effect: Effect, ticks: u16) -> Dose {
    Dose {
        effect,
        ticks,
        amplifier: 0,
        splash: false,
    }
}

#[test]
fn each_flower_works_with_every_mushroom_pair_in_both_grids() {
    let mushrooms = [39, 40, 4304];
    for (id, meta, effect, ticks) in FLOWERS {
        let flower = Stack {
            meta,
            ..Stack::one(id)
        };
        let meal = Stack::stew_from_flower(flower).unwrap();
        assert_eq!(meal.stew_effect(), Some(dose(effect, ticks)));
        for first in mushrooms {
            for second in mushrooms {
                for (table, slots) in [(false, [3, 1, 4, 0]), (true, [8, 3, 1, 5])] {
                    let mut grid = CraftGrid::default();
                    let inputs = [
                        Stack::one(first),
                        flower,
                        Stack::one(second),
                        Stack::one(281),
                    ];
                    for (i, item) in slots.into_iter().zip(inputs) {
                        grid.slots[i] = Some(item);
                    }
                    let mut pack = Inventory::default();
                    assert_eq!(grid.collect(table, &mut pack), Some(meal), "{inputs:?}");
                    assert_eq!(pack.belt[0], Some(meal));
                    assert!(grid.slots.iter().all(Option::is_none));
                }
            }
        }
    }
}

#[test]
fn extra_flowers_and_unrelated_variants_are_rejected() {
    let mut grid = CraftGrid::default();
    for (i, id) in [(0, 281), (1, 39), (3, 40), (4, 4370)] {
        grid.slots[i] = Some(Stack::one(id));
    }
    let torch = grid.result(false).unwrap();
    grid.slots[4] = Some(Stack::one(37));
    let dandelion = grid.result(false).expect("dandelion stew");
    assert_eq!(dandelion.id, 682);
    assert_ne!(dandelion, torch);
    grid.slots[8] = Some(Stack::one(4370));
    assert_eq!(grid.result(true), None);
    grid.slots[8] = None;
    for (id, meta) in [(250, 13), (250, u64::MAX), (37, 1), (4370, 1), (4369, 0)] {
        let invalid = Stack {
            meta,
            ..Stack::one(id)
        };
        assert_eq!(Stack::stew_from_flower(invalid), None);
        grid.slots[4] = Some(invalid);
        assert_eq!(grid.result(true), None);
    }
}

#[test]
fn legacy_and_new_servings_retain_exact_durations_and_never_merge() {
    let plain = Stack::one(682);
    assert_eq!(plain.stew_effect(), None);
    for (meta, effect, ticks) in [
        (1, Effect::JumpBoost, 160),
        (2, Effect::NightVision, 160),
        (3, Effect::Poison, 300),
        (4, Effect::Weakness, 140),
        (5, Effect::NightVision, 100),
    ] {
        let legacy = serde_json::json!({"id": 682, "meta": {"material": meta}, "count": 1});
        let meal = serde_json::from_value::<Stack>(legacy).unwrap();
        assert_eq!(meal.stew_effect(), Some(dose(effect, ticks)));
    }
    for meta in 1..=36 {
        let meal = Stack { meta, ..plain };
        let d = meal.stew_effect().unwrap();
        assert_eq!(Stack::stew_with(d.effect, d.ticks), Some(meal));
        let mut pack = Inventory::default();
        assert_eq!(pack.insert(meal), None);
        assert_eq!(pack.insert(meal), None);
        assert_eq!(pack.belt[..2], [Some(meal), Some(meal)]);
        let saved = serde_json::to_string(&pack).unwrap();
        assert_eq!(serde_json::from_str::<Inventory>(&saved).unwrap(), pack);
    }
    for (meta, count) in [(37, 1), (u64::MAX, 1), (1, 0), (1, 2)] {
        let invalid = Stack {
            id: 682,
            meta,
            count,
        };
        assert!(!consumable_stack(invalid));
        assert_eq!(Inventory::default().insert(invalid), Some(invalid));
        let saved = serde_json::to_string(&invalid).unwrap();
        assert!(serde_json::from_str::<Stack>(&saved).is_err());
    }
    assert_eq!(Stack::stew_with(Effect::Saturation, 140), None);
    assert_eq!(Stack::stew_with(Effect::Healing, 1), None);
}

const AIM: Aim = Aim {
    feet: [0.5, 114., 0.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: None,
    can_place: false,
};

fn eat(world: &mut World, life: &mut Life, a: &mut Explorer, item: Stack) {
    a.pack.items.belt[0] = Some(item);
    let before = a.gear.effects.clone();
    let food = a.vitals.food;
    life.act(world, a, AIM, false, Some(Command::Use));
    assert!(a.interaction.eating());
    life.time += 31;
    life.act(world, a, AIM, false, None);
    assert_eq!(a.pack.items.belt[0], Some(item));
    assert_eq!(a.gear.effects, before);
    assert_eq!(a.vitals.food, food);
    life.time += 1;
    life.act(world, a, AIM, false, None);
    assert!(!a.interaction.eating());
}

#[test]
fn all_servings_work_at_full_hunger_and_milk_clears_only_the_consumer() {
    let mut world = World::new(470);
    let mut life = Life::default();
    for meta in 1..=36 {
        let meal = Stack {
            meta,
            ..Stack::one(682)
        };
        let effect = meal.stew_effect().unwrap();
        let mut a = Explorer::default();
        let mut creative = Explorer {
            mode: Mode::Creative,
            owner: a.owner + 1,
            ..Explorer::default()
        };
        eat(&mut world, &mut life, &mut a, meal);
        eat(&mut world, &mut life, &mut creative, meal);
        assert_eq!(a.gear.effects, [effect]);
        assert_eq!(creative.gear.effects, [effect]);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(281)));
        assert_eq!(creative.pack.items.belt[0], Some(meal));
        let saved = serde_json::to_string(&a).unwrap();
        a = serde_json::from_str(&saved).unwrap();
        assert_eq!(a.gear.effects, [effect]);
        eat(&mut world, &mut life, &mut a, Stack::one(335));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        assert!(a.gear.effects.is_empty());
        assert_eq!(creative.gear.effects, [effect]);
        for _ in 1..effect.ticks {
            life.tick_effects(&mut creative, AIM.feet);
        }
        assert_eq!(creative.gear.effects, [Dose { ticks: 1, ..effect }]);
        life.tick_effects(&mut creative, AIM.feet);
        assert!(creative.gear.effects.is_empty());
    }
}

#[test]
fn swapping_two_stews_during_a_bite_cancels_the_first() {
    let mut world = World::new(470);
    let mut life = Life::default();
    let mut a = Explorer::default();
    a.vitals.food = 10;
    a.pack.items.belt[0] = Stack::stew_with(Effect::Wither, 140);
    life.act(&mut world, &mut a, AIM, false, Some(Command::Use));
    let second = Stack::stew_with(Effect::Nausea, 140);
    a.pack.items.belt[0] = second;
    life.time += 32;
    life.act(&mut world, &mut a, AIM, false, None);
    assert!(!a.interaction.eating());
    assert_eq!(a.pack.items.belt[0], second);
    assert_eq!(a.vitals.food, 10);
    assert!(a.gear.effects.is_empty());
}

#[test]
fn saturation_feeds_on_each_tick_including_the_last_and_survives_reload() {
    let mut world = World::new(470);
    let mut life = Life::default();
    for ticks in 7..=10 {
        let mut a = Explorer::default();
        a.vitals.food = 10;
        a.vitals.saturation = 0.;
        eat(
            &mut world,
            &mut life,
            &mut a,
            Stack::stew_with(Effect::Saturation, ticks).unwrap(),
        );
        assert_eq!(a.vitals.food, 16);
        assert!((a.vitals.saturation - 7.2).abs() < 0.001);
        for elapsed in 1..=ticks {
            if elapsed == 4 {
                a = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
            }
            life.tick_effects(&mut a, AIM.feet);
            assert_eq!(a.vitals.food, (16 + elapsed as u8).min(20));
            assert!((a.vitals.saturation - (7.2 + f32::from(elapsed) * 2.).min(20.)).abs() < 0.001);
        }
        assert!(a.gear.effects.is_empty());
    }
}

#[test]
fn wither_pulses_three_times_can_kill_and_stops_on_death() {
    let mut world = World::new(43);
    let mut life = Life::default();
    life.change(&mut world, [0, 113, 0], Block::Dirt);
    let mut a = Explorer::default();
    a.vitals.food = 5;
    a.vitals.health = 3;
    eat(
        &mut world,
        &mut life,
        &mut a,
        Stack::stew_with(Effect::Wither, 140).unwrap(),
    );
    for elapsed in 1..=101 {
        life.time += 1;
        life.tick_actor(&mut world, &mut a, AIM.feet, false);
        let hits = [21, 61, 101].into_iter().filter(|&t| t <= elapsed).count() as u8;
        assert_eq!(a.vitals.health, 3 - hits, "tick {elapsed}");
    }
    assert!(a.gear.effects.is_empty());
    assert_eq!(a.journal.deaths, 1);
}

#[test]
fn blindness_has_an_owner_and_uses_the_longer_of_spell_and_stew() {
    let mut world = World::new(470);
    let mut life = Life::default();
    let mut a = Explorer::default();
    let peer = Explorer {
        owner: a.owner + 1,
        ..Explorer::default()
    };
    eat(
        &mut world,
        &mut life,
        &mut a,
        Stack::stew_with(Effect::Blindness, 220).unwrap(),
    );
    assert!(!a.sprinting(true, 1., false));
    assert!(peer.sprinting(true, 1., false));
    let view = life.elixir_view(AIM.feet, &[], &a, [&peer]);
    assert!(view.valid(&[], 1, life.time));
    assert_eq!(view.blindness, 220);
    assert_eq!(life.elixir_view(AIM.feet, &[], &peer, [&a]).blindness, 0);
    life.afflictions.blind(a.owner, life.time);
    assert_eq!(life.elixir_view(AIM.feet, &[], &a, []).blindness, 400);
    eat(&mut world, &mut life, &mut a, Stack::one(335));
    assert_eq!(life.elixir_view(AIM.feet, &[], &a, []).blindness, 0);
    assert!(a.sprinting(true, 1., false));
}

#[test]
fn the_strongest_wither_source_alone_controls_the_hit_schedule() {
    // Start at an offset to keep the different schedules distinguishable.
    for (strike, skull, expected) in [
        (0, 0, vec![21, 61, 101]),
        (80, 0, vec![21, 61, 101]),
        (200, 0, vec![1, 41, 81, 121]),
        (0, 90, vec![11, 31, 51, 71, 101]),
    ] {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.apply(dose(Effect::Wither, 140));
        if strike > 0 {
            life.flowers.struck_players.expose(a.owner, 100, strike);
        }
        if skull > 0 {
            life.flowers.skull_players.expose(a.owner, 100, skull);
        }
        let mut hits = vec![];
        for t in 1..=140 {
            if life.flowers.tick_player_effects(&a, 100 + t, false, true) {
                hits.push(t);
            }
            life.tick_effects(&mut a, AIM.feet);
        }
        assert_eq!(hits, expected);
    }
}

#[test]
fn nausea_preserves_a_longer_existing_dose_and_milk_stops_it() {
    let mut world = World::new(470);
    let mut life = Life::default();
    let mut a = Explorer::default();
    a.apply(dose(Effect::Nausea, 300));
    let stew = Stack::stew_from_flower(Stack::one(4305)).unwrap();
    eat(&mut world, &mut life, &mut a, stew);
    assert_eq!(a.gear.effects, [dose(Effect::Nausea, 300)]);
    eat(&mut world, &mut life, &mut a, Stack::one(335));
    eat(&mut world, &mut life, &mut a, stew);
    assert_eq!(a.condition_label().as_deref(), Some("Nausea 7s"));
    life.tick_effects(&mut a, AIM.feet);
    assert_eq!(a.gear.effects, [dose(Effect::Nausea, 139)]);
}
