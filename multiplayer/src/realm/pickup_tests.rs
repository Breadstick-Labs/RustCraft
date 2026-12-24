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

    // Arrive together. Missing several host ticks must not turn a single
    // transfer into two, even for the client which did not win the race.
    for p in game.online.values_mut() {
        p.player.relocate([16., 111., 0.5]);
    }
    let mut credits = 0;
    for _ in 0..4 {
        game.step();
    }
    for (id, baseline) in &mut clients {
        let f = game.frame(id, baseline)?;
        let frame = Frame::from_scene(f.decode_scene()?).unwrap();
        assert!(
            frame
                .entities
                .iter()
                .all(|e| !matches!(e.body, Body::Drop(s) if s.id == 45))
        );
        let count: u8 = frame
            .explorer
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .filter(|s| s.id == 45)
            .map(|s| s.count)
            .sum();
        credits += count;
        assert_eq!(frame.collections.len(), 1);
        let receipt = frame.collections[0];
        assert_eq!(receipt.local, count == 5);
        assert_eq!(receipt.tick + 3, frame.simulation_clock);
        assert!(
            matches!(receipt.kind, rustcraft_survival::life::Collected::Item {
            entity, stack, complete: true
        } if entity == merged[0].0 && stack.count == 5)
        );
    }
    assert_eq!(credits, 5);
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "77", None)?;
    for (id, mut baseline) in join(&mut game)? {
        assert!(game.frame(&id, &mut baseline)?.collections.is_empty());
    }
    Ok(())
}

#[test]
fn primed_tnt_crosses_a_checkpoint_and_two_players_share_its_crater_once() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "64", None)?;
    join(&mut game)?;
    for (id, x) in [(FIRST, 6.5), (SECOND, 24.5)] {
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 116., 0.5]);
        game.explorers.get_mut(&id).unwrap().pack.items = Default::default();
    }
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 5..=25 {
        for z in -7..=7 {
            layer.world.set(x, 114, z, Block::Bedrock);
            layer.world.set(x, 115, z, Block::Stone);
        }
    }
    let p = [15, 116, 0];
    layer.world.set(15, 116, 0, Block::Tnt);
    assert!(
        layer
            .life
            .machines
            .prime(&mut layer.world, p, layer.life.time)
    );
    for _ in 0..17 {
        game.step();
    }
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "64", None)?;
    let mut clients = join(&mut game)?;
    for _ in 0..83 {
        game.step();
    }
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let mut holes = 0;
    for x in 5..=25 {
        for z in -7..=7 {
            holes += usize::from(layer.world.get(x, 115, z) == Block::Air);
        }
    }
    assert!(holes > 20);
    let observe =
        |game: &Realm, clients: &mut [(Id, Baseline); 2]| -> Result<Vec<(u64, [f32; 3], Stack)>> {
            let mut views = Vec::new();
            for (id, base) in clients {
                let scene = game.frame(id, base)?.decode_scene()?;
                let frame = Frame::from_scene(scene).unwrap();
                assert_eq!(frame.explorer.vitals.health, 20);
                let mut stacks: Vec<_> = frame
                    .entities
                    .into_iter()
                    .filter_map(|e| match e.body {
                        Body::Drop(s) if s.id == 4 => Some((e.id, e.at, s)),
                        _ => None,
                    })
                    .collect();
                stacks.sort_by_key(|s| s.0);
                views.push(stacks);
            }
            assert_eq!(views[0], views[1]);
            Ok(views.pop().unwrap())
        };
    let piles = observe(&game, &mut clients)?;
    assert_eq!(
        piles
            .iter()
            .map(|(_, _, s)| usize::from(s.count))
            .sum::<usize>(),
        holes
    );
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "64", None)?;
    let mut clients = join(&mut game)?;
    assert_eq!(observe(&game, &mut clients)?, piles);
    for (_, at, _) in piles {
        for user in game.online.values_mut() {
            user.player.relocate(at);
        }
        for _ in 0..3 {
            game.step();
        }
    }
    assert!(observe(&game, &mut clients)?.is_empty());
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "64", None)?;
    let mut clients = join(&mut game)?;
    assert!(observe(&game, &mut clients)?.is_empty());
    let mut credited = 0;
    for (id, base) in &mut clients {
        let frame = game.frame(id, base)?;
        let items = frame.explorer.pack.items;
        credited += items
            .belt
            .iter()
            .chain(&items.bag)
            .flatten()
            .filter(|s| s.id == 4)
            .map(|s| usize::from(s.count))
            .sum::<usize>();
    }
    assert_eq!(credited, holes);
    Ok(())
}
