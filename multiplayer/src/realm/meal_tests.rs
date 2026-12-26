//! Meal authority through two connections, wire frames and a real checkpoint.
use super::rest_tests::{setup, snapshot};
use super::{Command, Dimension, Id, Input, Realm};
use anyhow::Result;
use rustcraft_survival::{Stack, alchemy::Effect};
use rustcraft_voxel::Block;

mod animals;

const A: Id = [1; 32];
const B: Id = [2; 32];

fn tick(r: &mut Realm, command: Option<Command>) -> Result<()> {
    r.input(
        &A,
        Input {
            command,
            ..Default::default()
        },
    )?;
    r.step();
    Ok(())
}

fn eat(r: &mut Realm, item: Stack) -> Result<()> {
    r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(item);
    tick(r, Some(Command::Eat))?;
    for _ in 1..32 {
        tick(r, None)?;
    }
    let f = snapshot(r, A)?;
    assert!(f.interaction.eating());
    assert_eq!(f.explorer.pack.items.belt[0], Some(item));
    tick(r, Some(Command::EndMeal))
}

fn restart(r: Realm, dir: &std::path::Path) -> Result<Realm> {
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir, "Resume", None)?;
    r.join(A, "First".into(), 2)?;
    r.join(B, "Second".into(), 2)?;
    Ok(r)
}

#[test]
fn chorus_moves_one_player_once_and_cannot_restart_its_use_on_reconnect() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let world = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().world;
    for x in -8..=8 {
        for z in -8..=8 {
            for y in 107..=125 {
                world.set(x, y, z, if y <= 115 { Block::Stone } else { Block::Air });
            }
        }
    }
    let mut fruit = Stack::one(650);
    fruit.count = 2;
    eat(&mut r, fruit)?;
    let dest = snapshot(&r, A)?.player.feet;
    assert_ne!(dest, [0.5, 116., 0.5]);
    let peer = snapshot(&r, B)?;
    assert_eq!(peer.peers[0].feet, dest);
    assert_eq!(peer.player.feet, [0.5, 116., 0.5]);
    assert!(!peer.explorer.journal.used.contains_key(&650));
    let mut r = restart(r, dir.path())?;
    tick(&mut r, Some(Command::Eat))?;
    assert!(!snapshot(&r, A)?.interaction.eating());
    tick(&mut r, Some(Command::EndMeal))?;
    let f = snapshot(&r, A)?;
    assert_eq!(f.player.feet, dest);
    assert_eq!(f.explorer.pack.items.belt[0], Some(Stack::one(650)));
    assert_eq!(f.explorer.journal.used[&650], 1);
    for _ in 0..20 {
        tick(&mut r, None)?;
    }
    tick(&mut r, Some(Command::Eat))?;
    assert!(snapshot(&r, A)?.interaction.eating());
    Ok(())
}

#[test]
fn swimming_with_bread_moves_and_finishes_one_meal() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let world = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().world;
    for x in -2..=2 {
        for z in -8..=2 {
            world.set(x, 115, z, Block::Stone);
            for y in 116..=119 {
                world.set(x, y, z, Block::Water);
            }
        }
    }
    let actor = r.explorers.get_mut(&A).unwrap();
    actor.pack.items.belt[0] = Some(Stack::one(297));
    actor.vitals.food = 10;
    for t in 0..=32 {
        let input = Input {
            command: match t {
                0 => Some(Command::Eat),
                32 => Some(Command::EndMeal),
                _ => None,
            },
            movement: [0, 1],
            ..Default::default()
        };
        r.input(&A, input)?;
        r.step();
        assert_eq!(r.explorers[&A].interaction.eating(), t < 32);
    }
    let f = snapshot(&r, A)?;
    assert!(f.player.feet[2] < 0.5);
    assert!(f.explorer.vitals.air < 300);
    assert_eq!(f.explorer.vitals.food, 15);
    assert!(f.explorer.pack.items.belt[0].is_none());
    assert_eq!(f.explorer.journal.used[&297], 1);
    assert!(!snapshot(&r, B)?.explorer.journal.used.contains_key(&297));
    Ok(())
}

#[test]
fn stale_input_and_agent_release_both_end_an_idle_chorus_hold() -> Result<()> {
    for agent_release in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut r = setup(dir.path())?;
        r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(Stack {
            count: 2,
            ..Stack::one(650)
        });
        tick(&mut r, Some(Command::Eat))?;
        for _ in 0..32 {
            tick(&mut r, None)?;
        }
        assert!(r.explorers[&A].holding_meal());
        assert!(!snapshot(&r, A)?.interaction.eating());
        if agent_release {
            let action = crate::agent::Action {
                action: crate::agent::Verb::Use,
                ticks: Some(33),
                ..Default::default()
            };
            assert!(r.agent_input(&A, &action, action.ticks())?);
            r.step();
        } else {
            // Resume sending controls before the cooldown ends.
            for _ in 0..6 {
                r.step();
            }
        }
        assert!(!r.explorers[&A].holding_meal());
        for _ in 0..52 {
            tick(&mut r, None)?;
        }
        let actor = snapshot(&r, A)?.explorer;
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(650)));
        assert_eq!(actor.journal.used[&650], 1);
    }
    Ok(())
}

#[test]
fn stew_returns_one_bowl_and_preserves_only_the_eaters_timer() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    eat(
        &mut r,
        Stack {
            meta: 6,
            ..Stack::one(682)
        },
    )?;
    let saved = snapshot(&r, A)?.explorer.gear.effects;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].effect, Effect::Blindness);
    assert!((219..=220).contains(&saved[0].ticks));
    let mut r = restart(r, dir.path())?;
    tick(&mut r, Some(Command::EndMeal))?;
    let a = snapshot(&r, A)?.explorer;
    assert_eq!(a.gear.effects[0].ticks, saved[0].ticks - 1);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(281)));
    assert_eq!(a.journal.used[&682], 1);
    assert_eq!(a.journal.diet_count(), (1, 40));
    let b = snapshot(&r, B)?.explorer;
    assert!(b.gear.effects.is_empty());
    assert_eq!(b.journal.diet_count(), (0, 40));
    assert!(b.pack.items.belt[0].is_none());
    Ok(())
}

#[test]
fn stronger_apple_expires_first_after_checkpoint() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    eat(&mut r, Stack::one(701))?;
    eat(&mut r, Stack::one(322))?;
    let a = snapshot(&r, A)?.explorer;
    assert_eq!(a.gear.absorption(), 16);
    let mut r = restart(r, dir.path())?;
    for _ in 0..a.gear.absorption_ticks() {
        r.step();
    }
    let a = snapshot(&r, A)?.explorer;
    assert_eq!((a.gear.absorption(), a.gear.absorption_ticks()), (4, 33));
    assert_eq!(snapshot(&r, B)?.explorer.gear.absorption(), 0);
    for _ in 0..33 {
        r.step();
    }
    assert_eq!(snapshot(&r, A)?.explorer.gear.absorption(), 0);
    Ok(())
}

#[test]
fn disabling_natural_recovery_survives_restart_without_suppressing_starvation() -> Result<()> {
    use rustcraft_survival::Difficulty;
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let rules = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().life.rules;
    *rules = serde_json::from_str(
        r#"{"natural_regeneration":false,"spawn_animals":false,"spawn_monsters":false}"#,
    )?;
    for (id, food) in [(A, 20), (B, 0)] {
        let v = &mut r.explorers.get_mut(&id).unwrap().vitals;
        v.health = 12;
        v.food = food;
        v.saturation = if id == A { 5. } else { 0. };
    }
    for _ in 0..8 {
        r.step();
    }
    let mut r = restart(r, dir.path())?;
    for _ in 8..80 {
        r.step();
    }
    let fed = snapshot(&r, A)?.explorer.vitals;
    assert_eq!((fed.health, fed.saturation), (12, 5.));
    assert_eq!(snapshot(&r, B)?.explorer.vitals.health, 11);

    r.configure(crate::host::RuleOptions {
        difficulty: Some(Difficulty::Peaceful),
        ..Default::default()
    });
    for _ in 0..20 {
        r.step();
    }
    let hungry = snapshot(&r, B)?.explorer.vitals;
    assert_eq!((hungry.health, hungry.food, hungry.saturation), (11, 0, 0.));
    r.configure(crate::host::RuleOptions {
        natural_regeneration: Some(true),
        ..Default::default()
    });
    for _ in 0..20 {
        r.step();
    }
    let restored = snapshot(&r, B)?.explorer.vitals;
    assert_eq!(
        (restored.health, restored.food, restored.saturation),
        (12, 2, 1.)
    );
    Ok(())
}

#[test]
fn stocked_packs_keep_doses_and_ingredients_on_both_sides_of_a_restart() -> Result<()> {
    use rustcraft_survival::{Inventory, creative};

    // Include all selectable stacks to cover ingredients, vessels, fuels
    // and their neighbours. Rolled stew durations need separate coverage.
    let mut items: Vec<_> = (0..creative::PALETTE.len())
        .filter_map(creative::stack)
        .collect();
    items.push(Stack {
        meta: 1,
        ..Stack::one(263)
    });
    for meta in 1..=4 {
        items.push(Stack {
            meta,
            ..Stack::one(677)
        });
    }
    for meta in 1..=36 {
        items.push(Stack {
            meta,
            ..Stack::one(682)
        });
    }
    let dir = tempfile::tempdir()?;
    let mut realm = setup(dir.path())?;
    for batch in items.chunks(72) {
        let mut slots = batch.iter().copied();
        let mut packs = [Inventory::default(), Inventory::default()];
        for (id, pack) in [A, B].into_iter().zip(&mut packs) {
            for slot in pack.belt.iter_mut().chain(&mut pack.bag) {
                *slot = slots.next();
            }
            realm.explorers.get_mut(&id).unwrap().pack.items = pack.clone();
        }
        let check = |r: &Realm| -> Result<()> {
            for (id, expected, other) in [(A, &packs[0], &packs[1]), (B, &packs[1], &packs[0])] {
                let host = r.frame(&id, &mut super::Baseline::default())?;
                let frame = super::Frame::from_scene(host.decode_scene()?).expect("valid scene");
                assert_eq!(frame.explorer.pack.items.belt, expected.belt);
                assert_eq!(frame.explorer.pack.items.bag, expected.bag);
                assert_eq!(frame.peers[0].held, other.belt[0]);
            }
            Ok(())
        };
        check(&realm)?;
        realm.checkpoint().write()?;
        drop(realm);
        realm = Realm::open(dir.path(), "BedTest", None)?;
        realm.join(A, "First".into(), 2)?;
        realm.join(B, "Second".into(), 2)?;
        check(&realm)?;
    }
    Ok(())
}

#[test]
fn omen_follows_the_drinker_across_teleport_and_checkpoint_until_milk() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let cage = Block::TrialBreezeSpawner;
    eat(
        &mut r,
        Stack {
            meta: 4,
            ..Stack::one(677)
        },
    )?;
    assert_eq!(snapshot(&r, A)?.explorer.journal.used[&677], 1);
    let check = |r: &mut Realm, expected: Option<&str>| -> Result<()> {
        for (id, timer) in [(A, expected), (B, None)] {
            let host = r.frame(&id, &mut super::Baseline::default())?;
            let frame = super::Frame::from_scene(host.decode_scene()?).expect("valid scene");
            assert_eq!(
                frame.elixirs.timers().collect::<Vec<_>>(),
                timer.into_iter().collect::<Vec<_>>()
            );
            let text = r.agent_view(&id, &crate::agent::Action::default())?;
            assert_eq!(text["conditions"].as_str(), timer);
        }
        Ok(())
    };
    check(&mut r, Some("Bad Omen V 100:00"))?;
    let mut bad = r
        .frame(&A, &mut super::Baseline::default())?
        .decode_scene()?;
    bad.frame.elixirs.bad_omen = Some((6, 120_000));
    assert!(super::Frame::from_scene(bad).is_none());
    let away = r.layers.get_mut(&Dimension::Nether).unwrap();
    away.life.rules.spawn_monsters = true;
    for x in -1..=3 {
        for z in -1..=1 {
            for y in 115..=119 {
                away.world
                    .set(x, y, z, if y == 115 { Block::Stone } else { Block::Air });
            }
        }
    }
    away.world.set(2, 116, 0, cage.trial_pose(false, 1));
    r.explorers
        .get_mut(&B)
        .unwrap()
        .journey
        .teleported(Dimension::Nether);
    r.teleport_to(A, B)?;
    check(&mut r, Some("Bad Omen V 100:00"))?;
    r.leave(&A);
    r.step();
    let away = r.layers.get_mut(&Dimension::Nether).unwrap();
    assert_eq!(away.world.get(2, 116, 0), cage.trial_pose(false, 2));
    let mut r = restart(r, dir.path())?;
    check(&mut r, Some("Bad Omen V 100:00"))?;
    r.step();
    let away = r.layers.get_mut(&Dimension::Nether).unwrap();
    assert_eq!(away.world.get(2, 116, 0), cage.trial_pose(true, 2));
    away.life.rules.spawn_monsters = false;
    check(&mut r, Some("Trial Omen 75:00"))?;
    eat(&mut r, Stack::one(335))?;
    check(&mut r, None)?;
    assert_eq!(
        snapshot(&r, A)?.explorer.pack.items.belt[0],
        Some(Stack::one(325))
    );
    assert!(!snapshot(&r, B)?.explorer.journal.used.contains_key(&677));

    let home = r.layers.get_mut(&Dimension::Overworld).unwrap();
    home.life.rules.spawn_monsters = true;
    home.world.set(2, 116, 0, cage.trial_pose(false, 1));
    r.explorers
        .get_mut(&B)
        .unwrap()
        .journey
        .teleported(Dimension::Overworld);
    r.teleport_to(A, B)?;
    r.step();
    let home = r.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(home.world.get(2, 116, 0), cage.trial_pose(false, 2));
    check(&mut r, None)?;
    Ok(())
}

#[test]
fn the_host_settles_exhaustion_from_the_serving_before_checkpointing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let actor = r.explorers.get_mut(&A).unwrap();
    actor.pack.items.belt[0] = Some(Stack::one(297));
    actor.vitals.food = 10;
    actor.vitals.saturation = 0.;
    tick(&mut r, Some(Command::Eat))?;
    for _ in 1..32 {
        tick(&mut r, None)?;
    }
    assert!(snapshot(&r, A)?.interaction.eating());
    r.explorers.get_mut(&A).unwrap().vitals.exhaust(4.1);
    tick(&mut r, Some(Command::EndMeal))?;
    let check = |r: &Realm| -> Result<()> {
        let f = snapshot(r, A)?;
        assert_eq!(
            (f.explorer.vitals.food, f.explorer.vitals.saturation),
            (15, 5.)
        );
        assert_eq!(f.explorer.journal.used[&297], 1);
        assert!(f.explorer.pack.items.belt[0].is_none());
        assert!(!f.interaction.eating());
        let peer = snapshot(r, B)?;
        assert_eq!(peer.explorer.vitals.food, 20);
        assert!(!peer.explorer.journal.used.contains_key(&297));
        Ok(())
    };
    check(&r)?;
    let mut r = restart(r, dir.path())?;
    tick(&mut r, Some(Command::EndMeal))?;
    check(&r)
}

#[test]
fn a_peaceful_refill_during_a_hold_finishes_only_the_serving_in_progress() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    r.configure(crate::host::RuleOptions {
        difficulty: Some(rustcraft_survival::Difficulty::Peaceful),
        natural_regeneration: Some(true),
        ..Default::default()
    });
    let bread = Stack {
        count: 2,
        ..Stack::one(297)
    };
    let actor = r.explorers.get_mut(&A).unwrap();
    actor.pack.items.belt[0] = Some(bread);
    actor.vitals.food = 19;
    actor.vitals.saturation = 0.;
    tick(&mut r, Some(Command::Eat))?;
    for _ in 1..32 {
        tick(&mut r, None)?;
    }
    let held = snapshot(&r, A)?;
    assert!(held.interaction.eating());
    assert_eq!(held.explorer.pack.items.belt[0], Some(bread));
    assert_eq!(
        (held.explorer.vitals.food, held.explorer.vitals.saturation),
        (20, 1.)
    );
    tick(&mut r, None)?;
    let done = snapshot(&r, A)?;
    assert!(!done.interaction.eating());
    assert_eq!(
        (done.explorer.vitals.food, done.explorer.vitals.saturation),
        (20, 7.)
    );
    assert_eq!(done.explorer.pack.items.belt[0], Some(Stack::one(297)));
    assert_eq!(done.explorer.journal.used[&297], 1);
    tick(&mut r, Some(Command::Eat))?;
    assert!(!snapshot(&r, A)?.interaction.eating());
    assert!(!snapshot(&r, B)?.explorer.journal.used.contains_key(&297));
    Ok(())
}
