use super::*;
use rustcraft_survival::life::Swallowed;

#[test]
fn sulfur_cube_preserves_one_exact_block_across_a_host_restart_and_competing_shears() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    game.mode = Mode::Survival;
    let mut views = join(&mut game)?;
    let cube = pen(&mut game, Creature::SulfurCube, Block::Air);
    game.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .life
        .entities
        .last_mut()
        .unwrap()
        .health = 8;
    let block = Stack {
        id: 35,
        meta: 14,
        count: 1,
    };
    compete(&mut game, block)?;
    for turn in 0..4 {
        if matches!(turn, 1 | 3) {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        if turn == 2 {
            compete(&mut game, Stack::one(359))?;
        }
        for (id, view) in &mut views {
            let raw = game.frame(id, view)?;
            let f = Frame::from_scene(raw.decode_scene()?).expect("valid cube scene");
            let e = f.entities.iter().find(|e| e.id == cube).unwrap();
            assert_eq!(
                Creature::SulfurCube.swallowed(e.fleece),
                (turn < 2).then_some(Swallowed::Wool)
            );
            if turn < 2 {
                check_cost(&f, id, Mode::Survival, block);
            } else {
                assert_eq!(
                    f.explorer.pack.items.belt[0].unwrap().damage(),
                    u16::from(*id == FIRST)
                );
            }
            assert_eq!(
                f.entities
                    .iter()
                    .filter(|e| matches!(e.body,Body::Drop(s) if s==block))
                    .count(),
                usize::from(turn >= 2)
            );
        }
    }
    Ok(())
}
