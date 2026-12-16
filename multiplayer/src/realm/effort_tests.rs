//! Compare real host samples, agent pulses, serialized frames and rejoin.
use super::*;
use crate::agent::Action;
use rustcraft_survival::{Stack, life::Ride};
use rustcraft_voxel::{Block, vehicles::VehicleKind};
use serde_json::json;

const A: Id = [9; 32];
const START: [f32; 3] = [0.5, 116., 0.5];

fn rig(path: &std::path::Path) -> Result<Realm> {
    let mut r = Realm::open(path, "77", None)?;
    r.join(A, "Walker".into(), 1)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_monsters = false;
    layer.life.rules.spawn_animals = false;
    layer.life.set_world_time(15000);
    for x in -2..=2 {
        for z in -18..=2 {
            layer.world.set(x, 115, z, Block::Stone);
            for y in 116..=121 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    let p = &mut r.online.get_mut(&A).unwrap().player;
    p.relocate(START);
    p.yaw = 0.;
    Ok(r)
}

fn spent(a: &Explorer) -> f64 {
    json!(a.vitals)["exhaustion"].as_f64().unwrap()
}

fn walk() -> Input {
    Input {
        movement: [0, 1],
        sprint: true,
        ..Default::default()
    }
}

#[test]
fn agents_and_clients_pay_for_the_same_accepted_steps_across_a_midair_rejoin() -> Result<()> {
    let mut reference = Vec::new();
    for (agent, restore) in [(false, false), (false, true), (true, true)] {
        let dir = tempfile::tempdir()?;
        let mut r = rig(dir.path())?;
        let mut predicted = r.online[&A].player;
        let mut observed = Vec::new();
        for t in 0..36 {
            let jump = (3..=21).contains(&t);
            let sample = Input { jump, ..walk() };
            if agent {
                let action = Action {
                    forward: 1,
                    sprint: true,
                    jump,
                    ..Default::default()
                };
                assert!(r.agent_input(&A, &action, 0)?);
            } else {
                r.input(&A, postcard::from_bytes(&postcard::to_allocvec(&sample)?)?)?;
            }
            let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
            sample.step_player(&mut layer.world, &mut predicted, &r.explorers[&A]);
            r.step();
            let frame = r.frame(&A, &mut Baseline::default())?;
            let f: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
            assert_eq!(f.player.feet, predicted.feet);
            assert_eq!(spent(&f.explorer), spent(&r.explorers[&A]));
            observed.push((f.player.feet, spent(&f.explorer), f.explorer.journal.jumps));
            if t == 8 && restore {
                assert!(!frame.player.grounded());
                r.checkpoint().write()?;
                drop(r);
                r = Realm::open(dir.path(), "ignored", None)?;
                r.join(A, "Walker".into(), 1)?;
            }
        }
        assert_eq!(observed[2].2, 0);
        assert_eq!(observed[3].2, 1);
        assert!((observed[3].1 - 0.2858).abs() < 1e-6);
        assert_eq!(observed.last().unwrap().2, 2);
        if reference.is_empty() {
            reference = observed;
        } else {
            assert_eq!(observed, reference);
        }
    }
    Ok(())
}

#[test]
fn a_release_timeout_a_menu_and_a_relocation_do_not_extend_a_sprint() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = rig(dir.path())?;
    r.input(&A, walk())?;
    for _ in 0..12 {
        r.step();
    }
    let cost = spent(&r.explorers[&A]);
    assert!((cost - 0.143).abs() < 1e-6);
    r.explorers.get_mut(&A).unwrap().station = Station::Pack;
    for z in [-1., -14.] {
        let feet = [0.5, 116., z];
        r.online.get_mut(&A).unwrap().player.relocate(feet);
        r.input(
            &A,
            Input {
                jump: true,
                ..walk()
            },
        )?;
        r.step();
        assert_eq!(r.online[&A].player.feet, feet);
        assert_eq!(spent(&r.explorers[&A]), cost);
        assert_eq!(r.explorers[&A].journal.jumps, 0);
    }
    Ok(())
}

#[test]
fn waking_and_steering_are_intents_but_not_steps() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = rig(dir.path())?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 116, -2, Block::BedFootNorth);
    layer.world.set(0, 116, -3, Block::BedHeadNorth);
    r.input(
        &A,
        Input {
            command: Some(Command::Use),
            pitch: -0.55,
            ..Default::default()
        },
    )?;
    r.step();
    assert!(r.explorers[&A].interaction.resting());
    r.input(
        &A,
        Input {
            jump: true,
            ..walk()
        },
    )?;
    r.step();
    assert!(!r.explorers[&A].interaction.resting());
    assert_eq!(spent(&r.explorers[&A]), 0.);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for z in -12..=2 {
        layer.world.set(0, 116, z, Block::Rail);
    }
    let fleet = &mut layer.life.fleet;
    let id = fleet
        .launch(
            &mut layer.world,
            VehicleKind::Cart,
            [0, 116, 0],
            [0., 0., -1.],
        )
        .unwrap();
    let ticket = fleet.board(id, layer.life.time).unwrap();
    r.explorers.get_mut(&A).unwrap().mount = Some(Ride::Craft(ticket));
    r.online.get_mut(&A).unwrap().player.relocate(START);
    for _ in 0..12 {
        r.input(
            &A,
            Input {
                jump: true,
                ..walk()
            },
        )?;
        r.step();
    }
    assert!(r.online[&A].player.feet[2] < 0.);
    assert!(r.explorers[&A].mount.is_some());
    assert_eq!(r.explorers[&A].journal.jumps, 0);
    assert_eq!(spent(&r.explorers[&A]), 0.);
    Ok(())
}

#[test]
fn an_active_meal_slows_forward_input_and_only_the_next_tick_can_sprint() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = rig(dir.path())?;
    let a = r.explorers.get_mut(&A).unwrap();
    a.pack.items.belt[0] = Some(Stack::one(366));
    a.vitals.food = 5;
    r.input(
        &A,
        Input {
            command: Some(Command::Eat),
            ..Default::default()
        },
    )?;
    r.step();
    assert!(r.explorers[&A].interaction.eating());
    for _ in 0..32 {
        r.input(&A, walk())?;
        r.step();
    }
    assert_eq!(r.explorers[&A].vitals.food, 11);
    assert!((START[2] - r.online[&A].player.feet[2] - 1.408).abs() < 0.0001);
    assert_eq!(spent(&r.explorers[&A]), 0.);
    r.input(&A, walk())?;
    r.step();
    assert!((spent(&r.explorers[&A]) - 0.0286).abs() < 1e-6);
    Ok(())
}

#[test]
fn an_open_pack_keeps_gravity_and_applies_one_landing_without_walk_or_jump() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = rig(dir.path())?;
    r.explorers.get_mut(&A).unwrap().vitals.food = 10;
    let p = &mut r.online.get_mut(&A).unwrap().player;
    p.relocate([START[0], 120.25, START[2]]);
    r.input(
        &A,
        Input {
            command: Some(Command::Inventory),
            ..Default::default()
        },
    )?;
    r.step();
    let mut predicted = r.online[&A].player;
    let mut impact = 0;
    for t in 1..=22 {
        let input = Input {
            jump: true,
            descend: true,
            ..walk()
        };
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        assert_eq!(r.explorers[&A].station, Station::Pack);
        let before = r.explorers[&A].vitals.health;
        input.step_player(&mut layer.world, &mut predicted, &r.explorers[&A]);
        r.input(&A, input)?;
        r.step();
        let live = r.online[&A].player;
        assert_eq!(predicted.feet, live.feet);
        assert_eq!(live.feet[0], START[0]);
        assert_eq!(live.feet[2], START[2]);
        if before != r.explorers[&A].vitals.health {
            assert_eq!(impact, 0);
            assert!(live.grounded());
            impact = t;
        }
    }
    assert_eq!(r.online[&A].player.feet, START);
    assert!(impact > 0);
    assert_eq!(r.explorers[&A].vitals.health, 19);
    assert_eq!(r.explorers[&A].journal.jumps, 0);
    assert_eq!(spent(&r.explorers[&A]), 0.);
    Ok(())
}

#[test]
fn a_creative_inventory_keeps_a_flying_player_aloft_and_still() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = rig(dir.path())?;
    let a = r.explorers.get_mut(&A).unwrap();
    a.mode = rustcraft_survival::progress::Mode::Creative;
    a.flying = true;
    a.station = Station::Pack;
    let here = [0.5, 119., 0.5];
    r.online.get_mut(&A).unwrap().player.relocate(here);
    for _ in 0..10 {
        r.input(
            &A,
            Input {
                jump: true,
                ..walk()
            },
        )?;
        r.step();
        assert_eq!(r.online[&A].player.feet, here);
        assert!(r.explorers[&A].flying);
    }
    Ok(())
}
