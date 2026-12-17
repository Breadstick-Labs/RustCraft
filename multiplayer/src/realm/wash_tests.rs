use super::*;
use rustcraft_survival::{Stack, life::Body};
use rustcraft_voxel::Block;

const POUR: Id = [1; 32];
const BUILD: Id = [2; 32];
const CELL: [i32; 3] = [15, 116, 0];

fn clients(game: &mut Realm) -> Result<[Baseline; 2]> {
    Ok([
        game.join(POUR, "Farmer".into(), 2)?.1,
        game.join(BUILD, "Builder".into(), 2)?.1,
    ])
}

fn click(game: &mut Realm, id: Id, yaw: f32, drop: f32, slot: u8) -> Result<()> {
    game.input(
        &id,
        Input {
            yaw,
            pitch: (-drop).atan2(3.),
            slot,
            command: Some(Command::Use),
            ..Default::default()
        },
    )
}

fn observe(game: &Realm, views: &mut [Baseline; 2], expected: &[u16]) -> Result<()> {
    for (id, view) in [POUR, BUILD].into_iter().zip(views) {
        let data = postcard::to_allocvec(&game.frame(&id, view)?)?;
        let frame: Frame = postcard::from_bytes(&data)?;
        let mut drops = frame
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect::<Vec<_>>();
        drops.sort_by_key(|s| s.id);
        assert_eq!(
            drops,
            expected.iter().copied().map(Stack::one).collect::<Vec<_>>()
        );
        assert_eq!(frame.explorer.pack.items, game.explorers[&id].pack.items);
        if game.tick == 2 {
            assert!(
                frame
                    .patches
                    .iter()
                    .flat_map(|p| &p.cells)
                    .any(|&(_, id)| id == Block::DispenserEast.state_id())
            );
        }
    }
    Ok(())
}

#[test]
fn pouring_and_rebuilding_in_one_step_preserves_both_inventories_and_the_new_outlet() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "185", None)?;
    let mut views = clients(&mut game)?;
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_monsters = false;
    layer.life.rules.spawn_animals = false;
    for x in 11..=19 {
        for z in -2..=4 {
            layer.world.set(x, 115, z, Block::Stone);
        }
    }
    let lever = [15, 116, 1];
    for (p, block) in [(CELL, Block::StoneButton), (lever, Block::Lever)] {
        layer.life.change(&mut layer.world, p, block);
        layer
            .life
            .machines
            .edit(&mut layer.world, p, [1., 0., 0.], [0, -1, 0]);
    }
    assert!(layer.life.machines.interact(&mut layer.world, CELL, 0));
    // Aim past the button's narrow face at the floor. The second ray
    // crosses the newly poured water and places an outlet facing east.
    game.online
        .get_mut(&POUR)
        .unwrap()
        .player
        .relocate([15.15, 116., 3.5]);
    game.online
        .get_mut(&BUILD)
        .unwrap()
        .player
        .relocate([12.5, 116., 0.5]);
    game.explorers.get_mut(&POUR).unwrap().pack.items.belt[0] = Some(Stack::one(326));
    let builder = &mut game.explorers.get_mut(&BUILD).unwrap().pack.items;
    builder.belt[0] = Some(Stack::one(23));
    builder.belt[1] = Some(Stack::one(264));
    game.step();
    assert_eq!(
        game.layers[&Dimension::Overworld]
            .life
            .machines
            .signal(CELL),
        15
    );
    click(&mut game, POUR, 0., 1.62, 0)?;
    click(&mut game, BUILD, std::f32::consts::FRAC_PI_2, 1.62, 0)?;
    game.step();
    assert_eq!(
        game.explorers[&POUR].pack.items.belt[0],
        Some(Stack::one(325))
    );
    assert!(game.explorers[&BUILD].pack.items.belt[0].is_none());
    assert_eq!(
        game.layers[&Dimension::Overworld]
            .life
            .machines
            .signal(CELL),
        0
    );
    observe(&game, &mut views, &[77])?;
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "185", None)?;
    let mut views = clients(&mut game)?;
    observe(&game, &mut views, &[77])?;
    click(&mut game, BUILD, std::f32::consts::FRAC_PI_2, 1.12, 1)?;
    game.step();
    assert!(game.explorers[&BUILD].pack.items.belt[1].is_none());
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(layer.world.get(15, 116, 0), Block::DispenserEast);
    assert!(
        layer
            .life
            .machines
            .interact(&mut layer.world, lever, layer.life.time)
    );
    for _ in 0..5 {
        game.step();
    }
    observe(&game, &mut views, &[77, 264])?;
    assert!(
        game.layers[&Dimension::Overworld]
            .life
            .entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s.id==264) && e.at[0] > 16.)
    );
    for (id, x) in [(POUR, 14.25), (BUILD, 17.5)] {
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 116., 0.5]);
    }
    for _ in 0..16 {
        game.step();
    }
    observe(&game, &mut views, &[])?;
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "185", None)?;
    let mut views = clients(&mut game)?;
    game.step();
    observe(&game, &mut views, &[])?;
    for (id, expected) in [(POUR, vec![77, 325]), (BUILD, vec![264])] {
        let items = &game.explorers[&id].pack.items;
        let mut all = items
            .belt
            .iter()
            .chain(&items.bag)
            .flatten()
            .copied()
            .collect::<Vec<_>>();
        all.sort_by_key(|s| s.id);
        assert_eq!(
            all,
            expected.into_iter().map(Stack::one).collect::<Vec<_>>()
        );
    }
    Ok(())
}
