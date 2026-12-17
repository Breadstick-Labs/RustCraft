use super::*;
use rustcraft_survival::{Stack, life::Body};
use rustcraft_voxel::Block;

const FIRST: Id = [1; 32];
const SECOND: Id = [2; 32];

fn join(game: &mut Realm) -> Result<[(Id, Baseline); 2]> {
    Ok([
        (FIRST, game.join(FIRST, "First".into(), 2)?.1),
        (SECOND, game.join(SECOND, "Second".into(), 2)?.1),
    ])
}

fn piles(game: &Realm, clients: &mut [(Id, Baseline); 2]) -> Result<Vec<(u64, u8)>> {
    let mut views = Vec::new();
    for (id, baseline) in clients {
        let packet = postcard::to_allocvec(&game.frame(id, baseline)?)?;
        let frame: Frame = postcard::from_bytes(&packet)?;
        views.push(
            frame
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if s.id == 45 => Some((e.id, s.count)),
                    _ => None,
                })
                .collect::<Vec<_>>(),
        );
    }
    assert_eq!(views[0], views[1]);
    Ok(views.pop().unwrap())
}

#[test]
fn five_drops_across_a_chunk_seam_replicate_as_one_pile_and_survive_reload() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "77", None)?;
    let mut clients = join(&mut game)?;
    for (id, x) in [(FIRST, 13.), (SECOND, 19.)] {
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 111., 0.5]);
    }
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 11..=21 {
        for z in -1..=1 {
            layer.world.set(x, 110, z, Block::Stone);
            for y in 111..=115 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    for i in -2..=2 {
        layer
            .life
            .drop_stack([16. + i as f32 * 0.09, 111.6, 0.5], Stack::one(45));
    }
    for tick in 0..=40 {
        let stacks = piles(&game, &mut clients)?;
        assert_eq!(stacks.iter().map(|s| s.1).sum::<u8>(), 5);
        if tick == 0 {
            assert_eq!(stacks.len(), 5);
        }
        if tick == 40 {
            break;
        }
        game.step();
    }
    let merged = piles(&game, &mut clients)?;
    assert!(matches!(merged.as_slice(), [(_, 5)]), "{merged:?}");
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "77", None)?;
    let mut clients = join(&mut game)?;
    assert_eq!(piles(&game, &mut clients)?, merged);
    Ok(())
}
