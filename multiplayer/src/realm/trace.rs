//! Opt-in fresh-player fixture for scripts/interaction/bridge.mjs.
use super::{ChunkPos, Explorer, Layer, Player};
use rustcraft_voxel::Block;

pub(super) fn bridge(layer: &mut Layer, player: &mut Player, actor: &mut Explorer, first: bool) {
    if first {
        for x in 13..=17 {
            for z in -4..=4 {
                for y in 116..=123 {
                    let floor = y == 116 || (y == 119 && z != -1);
                    // The lintel stops a sprint on the new block even when
                    // the key release takes another round trip. It leaves
                    // the target face exposed and cannot support the feet.
                    let lintel = [x, y, z] == [15, 121, -2];
                    let block = if floor || lintel {
                        Block::Stone
                    } else {
                        Block::Air
                    };
                    layer.world.set(x, y, z, block);
                }
                layer.revision += 1;
                layer.revisions.insert(ChunkPos::at(x, z), layer.revision);
            }
        }
    }
    // The north runway ends at the corner of four columns. Both players
    // see the south face across a one-cell gap. The first sprints to it.
    // The sprint ends at the sneak limit (z near -0.25). Aim both
    // players at the center of the exposed face from their final stance.
    let (dx, start, forward): (f32, f32, f32) = if first {
        (0., 2.5, 0.75)
    } else {
        (1., 0.4, 1.4)
    };
    player.relocate([15.5 - dx, 120., start]);
    player.yaw = dx.atan2(forward);
    player.pitch = -2.12_f32.atan2(dx.hypot(forward));
    player.slot = 0;
    actor.reset_fall();
    actor.pack.items.belt[0] = rustcraft_survival::placement::pick(Block::Dirt);
}

#[test]
fn a_slow_tap_before_a_standing_placement_survives_one_host_sample() -> anyhow::Result<()> {
    compare_approach(0., true)
}

#[test]
fn turning_after_a_step_keeps_the_step_along_the_bank_and_the_click_across_it() -> anyhow::Result<()>
{
    for direction in [-1., 1.] {
        for sneak in [false, true] {
            compare_approach(direction * std::f32::consts::FRAC_PI_2, sneak)?;
        }
    }
    Ok(())
}

#[cfg(test)]
fn compare_approach(yaw: f32, sneak: bool) -> anyhow::Result<()> {
    use super::{Command, Dimension, Edit, Input, Simulation};
    use rustcraft_survival::progress::Mode;
    use rustcraft_voxel::Generator;

    let site = [15, 119, -1];
    let mut expected = None;
    for split in [true, false] {
        for place in [true, false] {
            let mut game = Simulation::new(61, Generator::CURRENT, Mode::Survival)?;
            let id = [17; 32];
            let (_, mut baseline) = game.join(id, "Builder".into(), 1)?;
            let player = &mut game.online.get_mut(&id).unwrap().player;
            let actor = game.explorers.get_mut(&id).unwrap();
            bridge(
                game.layers.get_mut(&Dimension::Overworld).unwrap(),
                player,
                actor,
                true,
            );
            player.relocate([15.5, 120., -0.2]);
            let idle = Input {
                pitch: player.pitch,
                sprint: true,
                ..Default::default()
            };
            game.input(&id, idle)?;
            game.step();
            // Fill the remaining request window. Finish walking before
            // turning toward the gap and using the standing pick ray.
            for _ in 0..5 {
                game.input(&id, idle)?;
            }
            let approach = Input {
                yaw,
                descend: sneak,
                ..idle
            };
            game.input(
                &id,
                Input {
                    movement: [0, 1],
                    ..approach
                },
            )?;
            if split {
                game.step();
            }
            game.input(&id, approach)?;
            game.input(
                &id,
                Input {
                    command: place.then_some(Command::Use),
                    edit: place.then_some(Edit::Place(site)),
                    ..idle
                },
            )?;
            game.step();
            let frame = game.frame(&id, &mut baseline)?;
            assert_eq!(frame.resolved.through, 9);
            assert_eq!(
                frame.placed().map(|r| (r.sequence, r.cell)),
                place.then_some((9, site))
            );
            assert_eq!(frame.explorer.pack.items.belt[0].is_none(), place);
            assert!(frame.player.grounded());
            assert_eq!(frame.player.yaw, idle.yaw);
            if yaw == 0. {
                assert!(frame.player.feet[2] < -0.2);
            } else {
                assert!((frame.player.feet[0] - 15.5) * yaw > 0.);
                assert!((frame.player.feet[2] + 0.2).abs() < 1e-5);
            }
            let feet = *expected.get_or_insert(frame.player.feet);
            assert_eq!(frame.player.feet, feet);
            game.step();
            assert_eq!(game.online[&id].player.feet, feet);
            assert!(!game.online[&id].player.sneaking);
        }
    }
    Ok(())
}

#[test]
fn a_stationary_placement_precedes_the_next_draws_step() -> anyhow::Result<()> {
    use super::{Command, Edit, Input, World, embedded::SlotState};
    let cell = [15, 119, -1];
    for jump in [false, true] {
        let mut layer = Layer::new(World::new(79), Default::default());
        let mut player = Player::new(79);
        let mut actor = Explorer::default();
        bridge(&mut layer, &mut player, &mut actor, true);
        player.relocate([15.5, 120., -0.2]);
        let idle = Input {
            pitch: player.pitch,
            // Keep the sprint-jump impulse out of the single-stride check.
            sprint: !jump,
            ..Default::default()
        };
        let mut slot = SlotState {
            player: &mut player,
            world: &mut layer.world,
            life: &mut layer.life,
            explorer: &mut actor,
            parked: &mut Default::default(),
            other_life: &mut Default::default(),
        };
        let mut driver = slot.open()?;
        driver.submit(idle)?;
        slot.advance(&mut driver);
        let start = slot.player.feet;
        let serial = driver.submit(Input {
            command: Some(Command::Use),
            edit: Some(Edit::Place(cell)),
            ..idle
        })?;
        slot.world.preview_blocks(&[(cell, Block::Dirt)]);
        let draw = |driver: &mut super::embedded::Embedded, s: &mut SlotState<'_>, time| {
            driver
                .frame_feet(s.world, *s.player, s.explorer, time)
                .unwrap()
        };
        assert_eq!(draw(&mut driver, &mut slot, 1. / 60.), start);
        driver.submit(Input {
            movement: [0, 1],
            jump,
            ..idle
        })?;
        let pending = draw(&mut driver, &mut slot, 2. / 60.);
        driver.submit(idle)?;
        let first = slot.advance(&mut driver);
        let receipt = first
            .effects
            .owner_placement
            .expect("step overtook placement");
        assert_eq!((receipt.cell, receipt.sequence), (cell, serial));
        assert_eq!(slot.world.loaded_cell(cell), Some(Block::Dirt));
        assert!(slot.explorer.pack.items.belt[0].is_none());
        assert_eq!(pending, start);
        assert_eq!(slot.player.feet, start);

        // The whole tap was released before the placement tick.
        let next = draw(&mut driver, &mut slot, 1. / 60.);
        assert!(next[2] < start[2]);
        assert_eq!(next[1] > start[1], jump);
        assert!(slot.advance(&mut driver).actions.is_empty());
        assert_eq!(slot.player.feet[2], next[2]);
        assert_eq!(slot.explorer.journal.jumps, if jump { 1 } else { 0 });
        slot.advance(&mut driver);
        assert_eq!(slot.player.feet[2], next[2]);
    }
    Ok(())
}

#[test]
fn the_last_visible_stride_does_not_let_a_step_overtake_a_second_click() {
    use super::{Command, Input};
    let mut pending = crate::InputBuffer::default();
    let idle = Input::default();
    pending.record_strides(3);
    for slot in [0, 1] {
        pending.submit(Input {
            slot,
            command: Some(Command::Use),
            ..idle
        });
    }
    let step = Input {
        slot: 1,
        movement: [0, 1],
        jump: true,
        ..idle
    };
    pending.submit(step);
    pending.submit(Input { slot: 1, ..idle });
    // The first tick already has all of its movement on screen.
    assert!(pending.sample_for_tick().is_use());
    let second = pending.sample_for_tick();
    assert!(second.is_use());
    assert_eq!(
        (second.slot, second.movement, second.jump),
        (1, [0, 0], false)
    );
    let next = pending.sample_for_tick();
    assert_eq!((next.movement, next.jump), (step.movement, true));
    let stopped = pending.sample_for_tick();
    assert_eq!((stopped.movement, stopped.jump), ([0, 0], false));
}
