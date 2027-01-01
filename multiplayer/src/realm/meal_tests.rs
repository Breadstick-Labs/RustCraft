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
fn releasing_use_with_bread_finishes_the_meal_or_the_offhand_draw() -> Result<()> {
    use rustcraft_survival::life::Body;

    for full in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut r = setup(dir.path())?;
        r.online
            .get_mut(&B)
            .unwrap()
            .player
            .relocate([4.5, 116., 0.5]);
        let actor = r.explorers.get_mut(&A).unwrap();
        actor.vitals.food = if full { 20 } else { 10 };
        let bread = Some(Stack::one(297));
        let arrow = Some(Stack::one(262));
        actor.pack.items.belt[0] = bread;
        actor.pack.items.belt[1] = arrow;
        actor.gear.offhand = Some(Stack::one(261));

        tick(&mut r, Some(Command::Use))?;
        for _ in 1..32 {
            tick(&mut r, None)?;
        }
        let observer = snapshot(&r, B)?;
        assert_eq!(observer.peers[0].offhand.unwrap().pose.is_some(), full);
        assert_eq!(observer.peers[0].gesture.meal_tick.is_some(), !full);
        // The native client sends the same edge regardless of the host's choice.
        tick(&mut r, Some(Command::EndMeal))?;
        let owner = snapshot(&r, A)?;
        assert!(!owner.interaction.eating());
        assert_eq!(
            owner.explorer.pack.items.belt[0],
            if full { bread } else { None }
        );
        assert_eq!(
            owner.explorer.pack.items.belt[1],
            if full { None } else { arrow }
        );
        assert_eq!(
            owner.explorer.gear.offhand.unwrap().damage(),
            u16::from(full)
        );
        let observer = snapshot(&r, B)?;
        assert_eq!(observer.peers[0].offhand.unwrap().pose, None);
        assert_eq!(
            observer
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Thrown { item: 262, .. }))
                .count(),
            usize::from(full)
        );
    }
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

#[test]
fn fields_kitchens_and_candle_cakes_reach_both_clients_before_and_after_restart() -> Result<()> {
    use rustcraft_voxel::{ChunkPos, World};

    let kinds = [
        Block::Farmland,
        Block::SugarCane,
        Block::Pumpkin,
        Block::Melon,
        Block::Water,
        Block::Cocoa,
        Block::SweetBerryBush,
        Block::AttachedMelonStem,
        Block::AttachedPumpkinStem,
        Block::MelonStem,
        Block::PumpkinStem,
        Block::Kelp,
        Block::KelpPlant,
        Block::CaveVines,
        Block::TallSeagrass,
        Block::Bamboo,
        Block::BrownMushroomBlock,
        Block::RedMushroomBlock,
        Block::Composter,
        Block::Cake,
        Block::Fire,
        Block::Cauldron,
        Block::Campfire,
        Block::SoulCampfire,
        Block::Furnace,
        Block::Smoker,
    ]
    .map(|b| b.launch_id());
    let blocks: Vec<_> = Block::ALL
        .iter()
        .copied()
        .filter(|b| b.crop_age().is_some() || kinds.contains(&b.launch_id()))
        .collect();
    assert_eq!(
        blocks.iter().filter(|b| b.cake_candle().is_some()).count(),
        34
    );
    assert_eq!(
        blocks
            .iter()
            .filter(|b| b.young_stem_age().is_some())
            .count(),
        14
    );
    let dir = tempfile::tempdir()?;
    let mut realm = setup(dir.path())?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    // Isolate the state codec from growth and neighbour updates. No time
    // passes between placing these states and reading the checkpoint.
    let position = |i: usize| {
        (
            (i % 16) as i32,
            128 + (i / 256) as i32,
            (i / 16 % 16) as i32,
        )
    };
    for (i, block) in blocks.iter().copied().enumerate() {
        let (x, y, z) = position(i);
        layer.world.set(x, y, z, block);
    }
    layer.revision += 1;
    layer.revisions.insert(ChunkPos::at(0, 0), layer.revision);
    let check = |r: &Realm| -> Result<()> {
        for id in [A, B] {
            let frame = r.frame(&id, &mut super::Baseline::default())?;
            let view = super::Frame::from_scene(frame.decode_scene()?).expect("valid field scene");
            let mut remote = World::new(53);
            for patch in view.patches {
                let cells: Vec<_> = patch
                    .cells
                    .into_iter()
                    .map(|(i, state)| (i, Block::from_state_id(state).expect("valid block state")))
                    .collect();
                assert!(remote.apply_edits(
                    ChunkPos {
                        x: patch.x,
                        z: patch.z
                    },
                    &cells
                ));
            }
            for (i, block) in blocks.iter().copied().enumerate() {
                let (x, y, z) = position(i);
                assert_eq!(remote.get(x, y, z), block, "slot {i}, viewer {}", id[0]);
            }
        }
        Ok(())
    };
    check(&realm)?;
    check(&restart(realm, dir.path())?)
}

#[test]
fn attacking_a_peer_on_the_last_bite_interrupts_the_meal() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    r.configure(crate::host::RuleOptions {
        pvp: Some(true),
        ..Default::default()
    });
    r.online
        .get_mut(&B)
        .unwrap()
        .player
        .relocate([3.5, 116., 0.5]);
    let actor = r.explorers.get_mut(&A).unwrap();
    actor.vitals.food = 10;
    actor.vitals.saturation = 0.;
    actor.pack.items.belt[0] = Some(Stack::one(297));
    tick(&mut r, Some(Command::Eat))?;
    for _ in 1..32 {
        tick(&mut r, None)?;
    }
    assert!(snapshot(&r, A)?.interaction.eating());
    r.input(
        &A,
        Input {
            yaw: std::f32::consts::FRAC_PI_2,
            command: Some(Command::Attack),
            ..Default::default()
        },
    )?;
    r.step();
    assert!(r.explorers[&B].vitals.health < 20);
    tick(&mut r, None)?;
    let f = snapshot(&r, A)?;
    assert!(!f.interaction.eating());
    assert_eq!(f.explorer.pack.items.belt[0], Some(Stack::one(297)));
    assert_eq!(f.explorer.vitals.food, 10);
    assert!(!f.explorer.journal.used.contains_key(&297));
    Ok(())
}

#[test]
fn two_guests_share_every_remaining_cake_size_after_restart() -> Result<()> {
    use rustcraft_voxel::shape;

    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    // One checkpoint for all seven cakes, each with its own comparator.
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for x in 0..14 {
        for z in -4..=0 {
            layer.world.set(x, 115, z, Block::Stone);
            for y in 116..=119 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    let site = |n: u8| 2 * i32::from(n - 1);
    let gauge = |n| [site(n) + 1, 116, -2];
    for n in 1..=7 {
        layer
            .world
            .set(site(n), 116, -2, Block::cake((n + 1).min(7)));
        layer
            .life
            .change(&mut layer.world, gauge(n), Block::Comparator);
        layer
            .life
            .machines
            .edit(&mut layer.world, gauge(n), [1., 0., 0.], [0, -1, 0]);
    }

    let bite = |r: &mut Realm, id: Id, n: u8, offset: f32| {
        let (z, yaw) = if id == A {
            (0.5, 0.)
        } else {
            (-3.5, std::f32::consts::PI)
        };
        r.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([site(n) as f32 + offset, 116., z]);
        r.input(
            &id,
            Input {
                yaw,
                pitch: (-1.37_f32).atan2(2.),
                command: Some(Command::Use),
                ..Default::default()
            },
        )
    };
    r.explorers.get_mut(&A).unwrap().vitals.food = 6;
    for n in 1..=6 {
        bite(&mut r, A, n, 0.875)?;
        r.step();
    }
    assert_eq!(snapshot(&r, A)?.explorer.vitals.food, 18);
    for _ in 0..3 {
        r.step();
    }
    r = restart(r, dir.path())?;

    for n in 1..=7 {
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        let cake = layer.world.get(site(n), 116, -2);
        assert_eq!(cake, Block::cake(n));
        assert_eq!(layer.life.machines.signal(gauge(n)), 2 * n);
        for collision in [false, true] {
            let bounds = shape::at(cake, [Block::Air; 4], collision)
                .bounds()
                .unwrap();
            assert_eq!(bounds.min, [15 - 2 * n, 0, 1]);
            assert_eq!(bounds.max, [15, 8, 15]);
        }
        // A bite removes the westernmost slice. The second ray through its
        // center must miss. At the east edge both rays hit while cake lasts.
        let mut remaining = n;
        for (offset, bites) in [(1. - f32::from(n) / 8., 1), (0.875, (n - 1).min(2))] {
            for id in [B, A] {
                let vitals = &mut r.explorers.get_mut(&id).unwrap().vitals;
                vitals.food = 10;
                vitals.saturation = 0.;
                bite(&mut r, id, n, offset)?;
            }
            r.step();
            let mut food = [0; 2];
            for (i, id) in [A, B].into_iter().enumerate() {
                let f = snapshot(&r, id)?;
                let v = &f.explorer.vitals;
                food[i] = v.food;
                assert_eq!(v.saturation, if v.food == 12 { 0.4 } else { 0. });
                assert!(!f.interaction.eating());
            }
            food.sort();
            let expected = [[10, 10], [10, 12], [12, 12]];
            assert_eq!(food, expected[usize::from(bites)], "n={n} x={offset}");
            remaining -= bites;
            for _ in 0..3 {
                r.step();
            }
            let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
            assert_eq!(layer.world.get(site(n), 116, -2), Block::cake(remaining));
            assert_eq!(layer.life.machines.signal(gauge(n)), 2 * remaining);
        }
    }
    Ok(())
}

#[test]
fn queued_carrot_use_remembers_the_modifier_on_the_press() -> Result<()> {
    for sneaking in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut r = setup(dir.path())?;
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.world.set(0, 116, -3, Block::Air);
        layer.world.set(0, 116, -2, Block::Composter);
        let a = r.explorers.get_mut(&A).unwrap();
        a.vitals.food = 10;
        a.pack.items.belt[0] = Some(Stack::one(585));
        r.input(
            &A,
            Input {
                pitch: -0.55,
                descend: sneaking,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        // The player's latest stance can change before the action is sampled.
        r.input(
            &A,
            Input {
                pitch: 0.6,
                descend: !sneaking,
                ..Default::default()
            },
        )?;
        r.step();
        let f = snapshot(&r, A)?;
        assert_eq!(r.online[&A].player.sneaking, !sneaking);
        assert_eq!(f.interaction.eating(), sneaking);
        assert_eq!(
            f.explorer.pack.items.belt[0],
            sneaking.then_some(Stack::one(585))
        );
        assert_eq!(f.explorer.vitals.food, 10);
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        assert_eq!(
            layer.world.get(0, 116, -2),
            Block::composter(u8::from(!sneaking))
        );
    }
    Ok(())
}

#[test]
fn a_farmer_takes_carrots_only_from_the_customer_who_can_pay() -> Result<()> {
    use rustcraft_survival::life::{Body, Creature};
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 116, -2, Block::Air);
    layer.world.set(0, 116, -3, Block::Air);
    layer.world.set(1, 116, -2, Block::Composter);
    layer.life.set_world_time(2500);
    // The villager with entity ID 2 draws the novice carrot offer.
    layer.life.drop_stack([0.5, 116., 0.5], Stack::one(1));
    assert_eq!(layer.life.entities.pop().unwrap().id, 1);
    layer
        .life
        .entity([0.5, 116., -1.5], Body::Creature(Creature::Villager), 20);
    let carrots = |count| Stack {
        count,
        ..Stack::one(585)
    };
    for (id, count) in [(A, 22), (B, 21)] {
        let actor = r.explorers.get_mut(&id).unwrap();
        actor.pack.items = Default::default();
        actor.pack.items.belt[0] = Some(carrots(count));
        actor.vitals.food = 12;
    }
    r.step();
    let offer = |f: &super::Frame| {
        let farmer = f.entities.iter().find(|e| e.id == 2).unwrap();
        f.village
            .market_offer(farmer, 0, Some(carrots(22)))
            .unwrap()
    };
    let quote = offer(&snapshot(&r, A)?);
    assert_eq!((quote.cost, quote.goods), (carrots(22), Stack::one(388)));
    assert!(!quote.sold_out);
    for id in [A, B] {
        r.input(
            &id,
            Input {
                command: Some(Command::Use),
                pitch: -0.22,
                ..Default::default()
            },
        )?;
    }
    r.step();
    for saved in [false, true] {
        if saved {
            r = restart(r, dir.path())?;
        }
        for (id, hand) in [(A, quote.goods), (B, carrots(21))] {
            let f = snapshot(&r, id)?;
            assert_eq!(offer(&f), quote);
            assert_eq!(f.explorer.pack.items.belt[0], Some(hand));
            assert_eq!(f.explorer.pack.items.belt.iter().flatten().count(), 1);
            assert!(f.explorer.pack.items.bag.iter().all(Option::is_none));
            assert!(!f.interaction.eating());
            assert_eq!(f.explorer.vitals.food, 12);
        }
    }
    Ok(())
}
