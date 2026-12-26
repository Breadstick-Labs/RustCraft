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
fn first_sprint_preview_after_a_portal_uses_the_arrival_view() -> Result<()> {
    for source_blind in [true, false] {
        let mut world = World::new(79);
        let mut player = Player::at_spawn(&mut world);
        player.relocate([0.5, 119., 0.5]);
        world.set(0, 118, 0, Block::Stone);
        world.set(0, 119, 0, Block::EndPortal);
        let mut actor = Explorer::default();
        actor.owner = 827;
        let mut effect = json!(Life::default());
        effect["afflictions"] = json!({"827":{"blind":4,"dim":0,"tired":0,"shield":0}});
        let blind: Life = serde_json::from_value(effect)?;
        let end = World::with_generator(79, Dimension::End.generator_for(world.generator()));
        let (mut here, there) = if source_blind {
            (blind, Life::default())
        } else {
            (Life::default(), blind)
        };
        let mut slot = super::embedded::SlotState {
            world: &mut world,
            player: &mut player,
            explorer: &mut actor,
            life: &mut here,
            parked: &mut BTreeMap::from([(Dimension::End, end)]),
            other_life: &mut BTreeMap::from([(Dimension::End, there)]),
        };
        let mut driver = slot.open()?;
        assert_eq!(slot.explorer.sprinting(true, 1., false), !source_blind);
        assert_eq!(
            slot.advance(&mut driver).players[0].dimension,
            Dimension::End
        );
        for elapsed in 0..6 {
            let remaining = if source_blind {
                3_u16.saturating_sub(elapsed)
            } else {
                0
            };
            assert_eq!(slot.life.blindness(827), remaining);
            assert_eq!(
                slot.explorer.sprinting(true, 1., false),
                slot.life.blindness(827) == 0
            );
            driver.submit(walk())?;
            let path = driver
                .preview_feet(slot.world, *slot.player, slot.explorer)
                .unwrap();
            slot.advance(&mut driver);
            assert_eq!(slot.player.feet, path);
        }
    }
    Ok(())
}

#[test]
fn spell_blindness_restricts_the_owner_on_host_and_predicted_steps_until_expiry() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = rig(dir.path())?;
    let owner = r.explorers[&A].owner;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let mut saved = json!(&layer.life);
    saved["afflictions"] =
        json!({(owner.to_string()): {"blind":layer.life.time+4,"dim":0,"tired":0,"shield":0}});
    layer.life = serde_json::from_value(saved)?;
    // A slot restored straight into play can preview input before the host ticks.
    let mut actor = r.explorers[&A].clone();
    for (id, allowed) in [(owner, false), (owner + 1, true)] {
        actor.owner = id;
        let mut slot = super::embedded::SlotState {
            world: &mut layer.world,
            player: &mut r.online.get_mut(&A).unwrap().player,
            explorer: &mut actor,
            life: &mut layer.life,
            parked: &mut BTreeMap::new(),
            other_life: &mut BTreeMap::new(),
        };
        slot.open()?;
        assert_eq!(slot.explorer.sprinting(true, 1., false), allowed);
    }
    for t in 0..6 {
        if t == 2 {
            r.checkpoint().write()?;
            drop(r);
            r = Realm::open(dir.path(), "ignored", None)?;
            r.join(A, "Walker".into(), 1)?;
        }
        let frame = r.frame(&A, &mut Baseline::default())?;
        let seen = Frame::from_scene(frame.decode_scene()?).unwrap();
        assert_eq!(seen.elixirs.blindness, 4u16.saturating_sub(t));
        let mut body = seen.player;
        let w = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().world;
        let sprint = walk().step_player(w, &mut body, &seen.explorer);
        assert_eq!(sprint, Some(t >= 4), "prediction tick {t}");
        r.input(&A, walk())?;
        r.step();
        assert_eq!(r.online[&A].player.feet, body.feet, "authority tick {t}");
    }
    Ok(())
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
        assert!((observed[3].1 - 0.2841815).abs() < 1e-6);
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
    assert!((cost - 0.1403025).abs() < 1e-6);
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
    // Allow one second to cross the first half-block from a seated start.
    for _ in 0..20 {
        r.input(
            &A,
            Input {
                jump: true,
                ..walk()
            },
        )?;
        r.step();
    }
    let z = r.online[&A].player.feet[2];
    assert!((-0.3..0.).contains(&z), "seated start ended at {z}");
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
    assert!((START[2] - r.online[&A].player.feet[2] - 1.38144).abs() < 0.0001);
    assert_eq!(spent(&r.explorers[&A]), 0.);
    r.input(&A, walk())?;
    r.step();
    assert!((spent(&r.explorers[&A]) - 0.0280605).abs() < 1e-6);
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

#[tokio::test]
async fn loaded_slot_matches_server_interactions_drops_sleep_and_steering_each_tick() -> Result<()>
{
    for fps in [30, 60, 120, 144] {
        compare_interactions(fps)?;
    }
    Ok(())
}

fn compare_interactions(fps: u32) -> Result<()> {
    use super::embedded::SlotState;
    use rustcraft_survival::Slot::{Belt, CraftResult, Grid};
    for fixture in [
        Block::Furnace,
        Block::Chest,
        Block::CraftingTable,
        Block::BedFootNorth,
        Block::Rail,
    ] {
        let root = tempfile::tempdir()?;
        let mut host = rig(root.path())?;
        let layer = host.layers.get_mut(&Dimension::Overworld).unwrap();
        let cart = fixture == Block::Rail;
        if cart {
            for z in -12..=2 {
                layer.world.set(0, 116, z, Block::Rail);
            }
            let id = layer
                .life
                .fleet
                .launch(
                    &mut layer.world,
                    VehicleKind::Cart,
                    [0, 116, 0],
                    [0., 0., -1.],
                )
                .unwrap();
            let ticket = layer.life.fleet.board(id, layer.life.time).unwrap();
            host.explorers.get_mut(&A).unwrap().mount = Some(Ride::Craft(ticket));
        } else if fixture == Block::BedFootNorth {
            layer.world.set(0, 116, -2, fixture);
            layer.world.set(0, 116, -3, Block::BedHeadNorth);
        } else {
            layer.life.change(&mut layer.world, [0, 117, -2], fixture);
            layer.life.drop_stack(START, Stack::one(264));
            let belt = &mut host.explorers.get_mut(&A).unwrap().pack.items.belt;
            belt[1] = Some(Stack::one(if fixture == Block::Furnace { 15 } else { 17 }));
            belt[2] = Some(Stack::one(263));
        }
        let mut world = World::with_generator(layer.world.seed(), layer.world.generator());
        for pos in layer.world.edited_positions() {
            assert!(world.apply_edits(pos, &layer.world.column_edits(pos).collect::<Vec<_>>()));
        }
        let mut player = host.online[&A].player;
        let mut actor = host.explorers[&A].clone();
        let mut life = layer.life.clone();
        let mut slot = SlotState {
            world: &mut world,
            player: &mut player,
            explorer: &mut actor,
            life: &mut life,
            parked: &mut BTreeMap::new(),
            other_life: &mut BTreeMap::new(),
        };
        let mut driver = slot.open()?;
        let mut commands = 0;
        let mut elapsed = 0.;
        let mut t = 0;
        while t < 32 {
            let dt = if t == 10 { 0.4 } else { 1. / fps as f32 };
            for _ in 0..crate::frame_ticks(&mut elapsed, dt) {
                if t == 1 {
                    driver.start_sharing(root.path(), "127.0.0.1:0".parse()?, 3, vec![])?;
                } else if t == 20 {
                    slot.stop_sharing(&mut driver);
                }
                let input = if cart {
                    Input {
                        jump: true,
                        ..walk()
                    }
                } else {
                    Input {
                        pitch: if fixture == Block::BedFootNorth {
                            -0.55
                        } else {
                            0.
                        },
                        command: match t {
                            0 => Some(Command::Use),
                            1 if fixture == Block::CraftingTable => {
                                Some(Command::Click(Belt(1), false))
                            }
                            2 if fixture == Block::CraftingTable => {
                                Some(Command::Click(Grid(0), false))
                            }
                            3 if fixture == Block::CraftingTable => {
                                Some(Command::SwapBelt(CraftResult, 8))
                            }
                            1 if matches!(fixture, Block::Chest | Block::Furnace) => {
                                Some(Command::QuickMove(Belt(1)))
                            }
                            2 if fixture == Block::Furnace => Some(Command::QuickMove(Belt(2))),
                            4 => Some(Command::Close),
                            _ => None,
                        },
                        jump: t == 4 && fixture == Block::BedFootNorth,
                        ..Default::default()
                    }
                };
                host.input(&A, input)?;
                driver.submit(input)?;
                host.step();
                let receipt = slot.advance(&mut driver);
                assert_eq!(
                    receipt
                        .actions
                        .iter()
                        .filter(|a| a.command.is_some())
                        .count(),
                    usize::from(input.command.is_some())
                );
                commands += receipt
                    .actions
                    .iter()
                    .filter(|a| matches!(a.command, Some(Command::Use)))
                    .count();
                assert_eq!(receipt.tick, host.tick);
                assert_eq!(slot.life.time, host.layers[&Dimension::Overworld].life.time);
                assert_eq!(slot.player.feet, host.online[&A].player.feet);
                let server = &host.explorers[&A];
                assert_eq!(slot.explorer.station, server.station);
                assert_eq!(
                    slot.explorer.interaction.resting(),
                    server.interaction.resting()
                );
                assert_eq!(
                    postcard::to_allocvec(&slot.explorer.pack)?,
                    postcard::to_allocvec(&server.pack)?
                );
                if t == 0 {
                    match fixture {
                        Block::Chest => assert_eq!(server.station, Station::Chest([0, 117, -2])),
                        Block::CraftingTable => {
                            assert_eq!(server.station, Station::Table([0, 117, -2]))
                        }
                        Block::Furnace => {
                            assert_eq!(server.station, Station::Furnace([0, 117, -2]))
                        }
                        Block::BedFootNorth => assert!(server.interaction.resting()),
                        _ => assert!(server.mount.is_some()),
                    }
                }
                if t == 3 {
                    let belt = &slot.explorer.pack.items.belt;
                    match fixture {
                        Block::CraftingTable => assert_eq!(
                            belt[8],
                            Some(Stack {
                                count: 4,
                                ..Stack::one(5)
                            })
                        ),
                        Block::Chest => assert!(belt[1].is_none()),
                        Block::Furnace => assert!(belt[1].is_none() && belt[2].is_none()),
                        _ => {}
                    }
                }
                t += 1;
            }
        }
        assert_eq!(commands, usize::from(!cart));
        if cart {
            assert!(slot.player.feet[2] < 0.);
        } else if fixture != Block::BedFootNorth {
            assert_eq!(
                slot.explorer
                    .pack
                    .items
                    .belt
                    .iter()
                    .flatten()
                    .filter(|v| v.id == 264)
                    .map(|v| v.count as u32)
                    .sum::<u32>(),
                1
            );
        }
    }
    Ok(())
}

#[test]
fn the_first_shelf_landing_emits_one_cue_even_between_draws() -> Result<()> {
    for sneaking in [false, true] {
        let root = tempfile::tempdir()?;
        let mut host = rig(root.path())?;
        let layer = host.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.world.set(0, 115, 0, Block::shelf_mushroom(0, true));
        layer.world.set(0, 115, 1, Block::Stone);
        let player = &mut host.online.get_mut(&A).unwrap().player;
        player.relocate([0.5, 119., 0.5]);
        let mut slot = super::embedded::SlotState {
            world: &mut layer.world,
            player,
            explorer: host.explorers.get_mut(&A).unwrap(),
            life: &mut layer.life,
            parked: &mut BTreeMap::new(),
            other_life: &mut BTreeMap::new(),
        };
        let mut driver = slot.open()?;
        let input = Input {
            descend: sneaking,
            ..Default::default()
        };
        let mut cues = Vec::new();
        for _ in 0..20 {
            driver.submit(input)?;
            let _ = driver.preview_feet(slot.world, *slot.player, slot.explorer);
            let tick = slot.advance(&mut driver);
            cues.extend(tick.effects.shelf_bounce);
            if !cues.is_empty() {
                driver.submit(input)?;
                assert!(slot.advance(&mut driver).effects.shelf_bounce.is_none());
                break;
            }
        }
        assert_eq!(cues, [!sneaking]);
    }
    Ok(())
}

#[test]
fn full_food_heals_on_the_host_and_reaches_the_client() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = rig(dir.path())?;
    let v = &mut realm.explorers.get_mut(&A).unwrap().vitals;
    v.health = 18;
    v.saturation = 12.;
    for tick in 1..=20 {
        realm.step();
        let frame = realm.frame(&A, &mut Baseline::default())?;
        let received: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
        assert_eq!(received.explorer.vitals.health, 18 + tick / 10);
        assert_eq!(spent(&received.explorer), spent(&realm.explorers[&A]));
    }
    Ok(())
}
