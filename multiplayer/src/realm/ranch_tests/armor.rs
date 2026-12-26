use super::*;

#[test]
fn both_peers_see_the_same_armored_wounds_and_one_kill_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "12", None)?;
    let mut views = join(&mut game)?;
    let target = pen(&mut game, Creature::Zombie, Block::Stone);
    game.online
        .get_mut(&SECOND)
        .unwrap()
        .player
        .relocate([2.5, 116., 0.5]);
    game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(272));
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.set_world_time(18_000);
    layer.life.entities[0].health = 20;
    for x in -1..=1 {
        for z in -3..=-1 {
            for y in 116..=118 {
                if x != 0 || z == -3 || y == 118 || (y == 116 && z == -1) {
                    layer.world.set(x, y, z, Block::Stone);
                }
            }
        }
    }
    for (turn, hp) in [16, 11, 6, 1, 0].into_iter().enumerate() {
        for _ in 0..if turn == 0 { 30 } else { 12 } {
            game.step();
        }
        game.input(
            &FIRST,
            Input {
                command: Some(Command::Attack),
                pitch: -0.08,
                ..Default::default()
            },
        )?;
        game.step();
        if turn == 1 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (peer, view) in &mut views {
            let f = Frame::from_scene(game.frame(peer, view)?.decode_scene()?)
                .unwrap_or_else(|| panic!("invalid frame at strike {} for {peer:?}", turn + 1));
            assert_eq!(
                f.entities
                    .iter()
                    .find(|e| e.id == target)
                    .map_or(0, |e| e.health),
                hp,
                "strike {}",
                turn + 1
            );
            assert_eq!(
                f.explorer.journal.kills,
                u32::from(*peer == FIRST && hp == 0)
            );
        }
    }
    Ok(())
}
