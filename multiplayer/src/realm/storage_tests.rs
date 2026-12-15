use super::*;
use rustcraft_survival::{Slot, Stack, life::Body, progress::Mode};
use rustcraft_voxel::Block;

const SITE: [i32; 3] = [15, 111, 15];
const READER: Id = [1; 32];
const BUILDER: Id = [2; 32];

fn station(game: &mut Realm, block: Block) -> Result<Baseline> {
    let (_, view) = game.join(READER, "Reader".into(), 2)?;
    game.join(BUILDER, "Builder".into(), 2)?;
    for (id, x) in [(READER, 15.5), (BUILDER, 16.5)] {
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 110., 18.5]);
    }
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 14..=17 {
        for z in 14..=20 {
            for y in 109..=114 {
                layer
                    .world
                    .set(x, y, z, if y == 109 { Block::Stone } else { Block::Air });
            }
        }
    }
    layer.life.change(&mut layer.world, SITE, block);
    layer
        .life
        .machines
        .edit(&mut layer.world, SITE, [0., 0., -1.], [0, -1, 0]);
    Ok(view)
}

#[test]
fn host_checkpoint_on_break_keeps_all_nine_stacks_after_two_restarts() -> Result<()> {
    for mode in [Mode::Creative, Mode::Survival] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "33", None)?;
        game.mode = mode;
        station(&mut game, Block::Dispenser)?;
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        for _ in 0..576 {
            assert!(
                layer
                    .life
                    .machines
                    .load_dispenser(&mut layer.world, SITE, 4, 0, 64)
            );
        }
        game.explorers.get_mut(&READER).unwrap().pack.items.belt[0] = Some(Stack::one(278));
        for _ in 0..20 {
            game.input(
                &READER,
                Input {
                    edit: Some(Edit::Mine(SITE)),
                    ..Default::default()
                },
            )?;
            game.step();
            if game.layers[&Dimension::Overworld].life.machines.is_empty() {
                break;
            }
        }
        let verify = |game: &Realm| {
            let drops: Vec<_> = game.layers[&Dimension::Overworld]
                .life
                .entities
                .iter()
                .filter_map(|e| {
                    if let Body::Drop(s) = e.body {
                        Some(s)
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(
                drops.iter().filter(|s| s.id == 4 && s.count == 64).count(),
                9
            );
            assert_eq!(
                drops.iter().filter(|s| s.id == 23).count(),
                usize::from(mode == Mode::Survival)
            );
        };
        verify(&game);
        for _ in 0..2 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "33", None)?;
            verify(&game);
            assert_eq!(
                game.layers
                    .get_mut(&Dimension::Overworld)
                    .unwrap()
                    .world
                    .get(15, 111, 15),
                Block::Air
            );
        }
        let (_, mut baseline) = game.join(READER, "Reader".into(), 2)?;
        for _ in 0..6 {
            game.step();
        }
        verify(&game);
        let frame = game.frame(&READER, &mut baseline)?;
        assert_eq!(
            frame
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(s) if s.id == 4 && s.count == 64))
                .count(),
            9
        );
    }
    Ok(())
}

#[test]
fn second_peer_breaking_a_half_closes_the_first_peers_view_before_the_frame() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "99", None)?;
    game.mode = Mode::Creative;
    let mut view = station(&mut game, Block::Chest)?;
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let mate = [16, 111, 15];
    layer.life.change(&mut layer.world, mate, Block::Chest);
    game.input(
        &READER,
        Input {
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    game.step();
    assert_eq!(game.frame(&READER, &mut view)?.chest.unwrap().len(), 54);
    game.explorers.get_mut(&READER).unwrap().pack.cursor = Some(Stack::one(264));
    game.input(
        &READER,
        Input {
            command: Some(Command::Click(Slot::Chest(27), false)),
            ..Default::default()
        },
    )?;
    game.step();
    assert_eq!(
        game.frame(&READER, &mut view)?.chest.unwrap()[27],
        Some(Stack::one(264))
    );
    game.input(
        &BUILDER,
        Input {
            edit: Some(Edit::Mine(mate)),
            ..Default::default()
        },
    )?;
    game.step();
    let frame = game.frame(&READER, &mut view)?;
    assert!(matches!(frame.explorer.station, Station::Closed));
    assert!(frame.chest.is_none());
    assert_eq!(
        frame
            .entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s.id==264))
            .count(),
        1
    );
    assert_eq!(
        game.layers[&Dimension::Overworld]
            .life
            .chest_view(SITE)
            .unwrap(),
        vec![None; 27]
    );
    Ok(())
}

mod furnaces;
