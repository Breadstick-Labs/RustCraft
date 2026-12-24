use super::*;
use rustcraft_survival::{life::Body, progress::Mode};
use rustcraft_voxel::Block;

const VISITOR: Id = [1; 32];
const WITNESS: Id = [2; 32];

fn falling(game: &mut Realm, feet: [f32; 3]) -> Result<()> {
    for (id, name, pos) in [
        (VISITOR, "Visitor", feet),
        (WITNESS, "Witness", [15.5, 111., 18.5]),
    ] {
        game.join(id, name.into(), 2)?;
        game.online.get_mut(&id).unwrap().player.relocate(pos);
    }
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 14..=17 {
        for z in 14..=19 {
            layer.world.set(x, 110, z, Block::Stone);
            for y in 111..=116 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    assert!(
        layer
            .life
            .change(&mut layer.world, [15, 115, 15], Block::Gravel)
    );
    for _ in 0..15 {
        game.step();
    }
    Ok(())
}

fn observe(
    game: &Realm,
    views: &mut [(Id, Baseline); 2],
    moving: usize,
    drops: usize,
    held: usize,
) -> Result<()> {
    for (id, baseline) in views {
        let frame = game.frame(id, baseline)?;
        let frame: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
        let visitor = if *id == VISITOR {
            frame.player.feet
        } else {
            frame.peers[0].feet
        };
        assert_eq!(visitor, game.online[&VISITOR].player.feet);
        assert_eq!(
            frame
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::FallingBlock { id: 13, .. }))
                .count(),
            moving
        );
        assert_eq!(
            frame
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if s.id == 13 => Some(usize::from(s.count)),
                    _ => None,
                })
                .sum::<usize>(),
            drops
        );
        let items = frame.explorer.pack.items;
        let owned = items
            .belt
            .into_iter()
            .chain(items.bag)
            .flatten()
            .filter(|s| s.id == 13)
            .map(|s| usize::from(s.count))
            .sum::<usize>();
        assert_eq!(owned, if *id == VISITOR { held } else { 0 });
    }
    Ok(())
}

#[test]
fn a_step_across_the_seam_on_impact_reaches_both_peers_and_pays_once() -> Result<()> {
    for mode in [Mode::Survival, Mode::Creative] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "77", None)?;
        game.mode = mode;
        falling(&mut game, [16.4, 111., 15.5])?;
        for phase in 0..2 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "77", None)?;
            game.mode = mode;
            let mut views = [
                (VISITOR, game.join(VISITOR, "Visitor".into(), 2)?.1),
                (WITNESS, game.join(WITNESS, "Witness".into(), 2)?.1),
            ];
            if phase == 0 {
                observe(&game, &mut views, 1, 0, 0)?;
                game.input(
                    &VISITOR,
                    Input {
                        movement: [-1, 0],
                        ..Default::default()
                    },
                )?;
                game.step();
                let visitor = &game.online[&VISITOR].player;
                assert!(visitor.overlaps([15, 111, 15].into()));
                assert!(!visitor.obstructed_by_edit(&game.layers[&Dimension::Overworld].world));
                observe(&game, &mut views, 0, 1, 0)?;
            } else {
                observe(&game, &mut views, 0, 1, 0)?;
                for _ in 0..12 {
                    game.step();
                }
                observe(&game, &mut views, 0, 0, 1)?;
                assert_eq!(
                    game.layers
                        .get_mut(&Dimension::Overworld)
                        .unwrap()
                        .world
                        .get(15, 111, 15),
                    Block::Air
                );
            }
        }
    }
    Ok(())
}

#[test]
fn rejoining_after_a_landing_preserves_the_block_and_clears_the_visitor() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "77", None)?;
    falling(&mut game, [15.5, 111., 15.5])?;
    game.leave(&VISITOR);
    game.step();
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "77", None)?;
    let (arrival, _) = game.join(VISITOR, "Visitor".into(), 2)?;
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(layer.world.get(15, 111, 15), Block::Gravel);
    assert!(!arrival.player.obstructed_by_edit(&layer.world));
    assert!(layer.life.entities.is_empty());
    Ok(())
}
