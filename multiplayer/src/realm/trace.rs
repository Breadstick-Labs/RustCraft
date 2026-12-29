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
