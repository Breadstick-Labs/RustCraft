use super::*;
use rustcraft_survival::{Stack, life::Body, progress::Mode};
use rustcraft_voxel::Block;

const DRIVER: Id = [10; 32];
const WITNESS: Id = [11; 32];
const BASE: [i32; 3] = [15, 111, 15];
const HEAD: [i32; 3] = [16, 111, 15];
const SWITCH: [i32; 3] = [14, 111, 15];
const FEET: [f32; 3] = [16.5, 111., 15.5];
const SHIFTED: [f32; 3] = [17.5, 111., 15.5];

fn rig(game: &mut Realm) -> Result<Baseline> {
    game.join(DRIVER, "Driver".into(), 2)?;
    let (_, baseline) = game.join(WITNESS, "Witness".into(), 2)?;
    game.online.get_mut(&DRIVER).unwrap().player.relocate(FEET);
    game.online
        .get_mut(&WITNESS)
        .unwrap()
        .player
        .relocate([16.5, 111., 18.5]);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_monsters = false;
    layer.life.rules.spawn_animals = false;
    for x in 13..=21 {
        for z in 14..=20 {
            for y in 110..=114 {
                layer
                    .world
                    .set(x, y, z, if y == 110 { Block::Stone } else { Block::Air });
            }
        }
    }
    for (at, b) in [(SWITCH, Block::Lever), (BASE, Block::StickyPiston)] {
        layer.life.change(&mut layer.world, at, b);
        layer
            .life
            .machines
            .edit(&mut layer.world, at, [1., 0., 0.], [0, -1, 0]);
    }
    assert!(layer.life.machines.interact(&mut layer.world, SWITCH, 0));
    Ok(baseline)
}

fn observe(game: &Realm, view: &mut Baseline, world: &mut World) -> Result<[f32; 3]> {
    let frame = game.frame(&WITNESS, view)?;
    let packet = postcard::to_allocvec(&frame)?;
    let frame: Frame = postcard::from_bytes(&packet)?;
    for patch in frame.patches {
        let cells: Vec<_> = patch
            .cells
            .into_iter()
            .map(|(id, b)| (id, Block::from_state_id(b).unwrap()))
            .collect();
        assert!(world.apply_edits(
            ChunkPos {
                x: patch.x,
                z: patch.z
            },
            &cells
        ));
    }
    Ok(frame.peers[0].feet)
}

#[test]
fn a_returning_player_clears_a_stroke_that_happened_while_offline() -> Result<()> {
    for stop in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "53", None)?;
        rig(&mut game)?;
        game.leave(&DRIVER);
        if stop {
            game.layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .world
                .set(17, 111, 15, Block::Bedrock);
        }
        game.step();
        game.checkpoint().write()?;
        drop(game);
        let mut game = Realm::open(dir.path(), "53", None)?;
        let (back, _) = game.join(DRIVER, "Driver".into(), 2)?;
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        assert!(!back.player.obstructed_by_edit(&layer.world));
        assert_ne!(back.player.feet, FEET);
        if stop {
            assert!(back.player.feet[0] < 17.);
            assert_eq!(layer.world.get(17, 111, 15), Block::Bedrock);
        } else {
            assert_eq!(back.player.feet, SHIFTED);
        }
        assert_eq!(layer.world.get(16, 111, 15), Block::PistonHeadEast);
    }
    Ok(())
}

#[test]
fn both_peers_see_the_stroke_before_checkpoint_and_can_walk_after_rejoining() -> Result<()> {
    for mode in [Mode::Survival, Mode::Creative] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "53", None)?;
        game.mode = mode;
        let mut view = rig(&mut game)?;
        let mut remote = World::new(53);
        game.step();
        assert_eq!(game.online[&DRIVER].player.feet, SHIFTED);
        assert_eq!(observe(&game, &mut view, &mut remote)?, SHIFTED);
        assert_eq!(remote.get(16, 111, 15), Block::PistonHeadEast);
        assert_eq!(remote.get(15, 111, 15).launch_id(), 29);
        game.checkpoint().write()?;
        drop(game);
        let mut game = Realm::open(dir.path(), "53", None)?;
        game.mode = mode;
        let (arrival, _) = game.join(DRIVER, "Driver".into(), 2)?;
        assert_eq!(arrival.player.feet, SHIFTED);
        let (_, mut view) = game.join(WITNESS, "Witness".into(), 2)?;
        assert_eq!(observe(&game, &mut view, &mut remote)?, SHIFTED);
        for _ in 0..5 {
            game.input(
                &DRIVER,
                Input {
                    movement: [0, 1],
                    yaw: std::f32::consts::FRAC_PI_2,
                    ..Default::default()
                },
            )?;
            game.step();
        }
        let feet = game.online[&DRIVER].player.feet;
        assert!(feet[0] > SHIFTED[0] + 0.7);
        assert_eq!(observe(&game, &mut view, &mut remote)?, feet);
    }
    Ok(())
}

#[test]
fn breaking_the_visible_head_replicates_both_columns_and_one_survival_drop() -> Result<()> {
    for mode in [Mode::Survival, Mode::Creative] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "53", None)?;
        game.mode = mode;
        let mut view = rig(&mut game)?;
        let mut remote = World::new(53);
        game.step();
        observe(&game, &mut view, &mut remote)?;
        game.online
            .get_mut(&DRIVER)
            .unwrap()
            .player
            .relocate([19.5, 111., 15.5]);
        game.explorers.get_mut(&DRIVER).unwrap().pack.items.belt[0] = Some(Stack::one(278));
        // Relocation clears footing. Mine the head at the grounded rate
        // for the sticky piston it belongs to, across the chunk boundary.
        let swings = if mode == Mode::Survival {
            game.step();
            assert!(game.online[&DRIVER].player.grounded());
            rustcraft_survival::harvest(29, 278, false, true)
                .unwrap()
                .ticks
        } else {
            1
        };
        for swing in 1..=swings {
            game.input(
                &DRIVER,
                Input {
                    yaw: -std::f32::consts::FRAC_PI_2,
                    pitch: (-0.75f32).atan2(3.),
                    edit: Some(Edit::Mine(HEAD)),
                    ..Default::default()
                },
            )?;
            game.step();
            if swing < swings {
                observe(&game, &mut view, &mut remote)?;
                assert_eq!(remote.get(15, 111, 15), Block::StickyPistonEast);
                assert_eq!(remote.get(16, 111, 15), Block::PistonHeadEast);
            }
        }
        observe(&game, &mut view, &mut remote)?;
        for x in [15, 16] {
            assert_eq!(remote.get(x, 111, 15), Block::Air);
        }
        let layer = &game.layers[&Dimension::Overworld];
        let drops: Vec<_> = layer
            .life
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect();
        if mode == Mode::Survival {
            assert_eq!(drops, [Stack::one(29)]);
        } else {
            assert!(drops.is_empty());
        }
        assert_eq!(layer.life.machines.signal(BASE), 0);
    }
    Ok(())
}
