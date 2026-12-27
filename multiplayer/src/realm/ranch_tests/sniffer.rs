use super::*;
use Creature::Sniffer;

#[test]
fn both_observers_see_one_snifflet_and_the_same_adult_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "41", None)?;
    let mut views = join(&mut game)?;
    for id in [FIRST, SECOND] {
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([8.5, 116., 9.5]);
    }
    let dim = Dimension::Overworld;
    let layer = game.layers.get_mut(&dim).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 5..=11 {
        for z in 3..=10 {
            layer.world.set(x, 115, z, Block::MossBlock);
            for y in 116..=119 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    layer
        .life
        .change(&mut layer.world, [8, 116, 6], Block::SnifferEgg2);
    // Start two active ticks from hatching. Two viewers must not count twice.
    let mut state = serde_json::to_value(&layer.life)?;
    state["environment"]["incubation"][0][1]["remaining"] = 2.into();
    layer.life = serde_json::from_value(state)?;
    let mut born = None;
    for tick in 1..=5 {
        if tick == 3 {
            let life = &mut game.layers.get_mut(&dim).unwrap().life;
            let mut state = serde_json::to_value(&*life)?;
            state["entities"][0]["age"] = 47_998.into();
            *life = serde_json::from_value(state)?;
        }
        if matches!(tick, 2 | 3 | 5) {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
            game.layers.get_mut(&dim).unwrap().world.get(8, 116, 6);
        }
        game.step();
        for (id, view) in &mut views {
            let frame = game.frame(id, view)?;
            let scene = Frame::from_scene(frame.decode_scene()?).unwrap();
            let mut herd = scene
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Young(Sniffer) | Body::Creature(Sniffer)));
            if tick == 1 {
                assert!(herd.next().is_none());
                continue;
            }
            let animal = herd.next().unwrap();
            assert_eq!(animal.id, *born.get_or_insert(animal.id));
            assert_eq!(matches!(animal.body, Body::Young(Sniffer)), tick < 4);
            assert!(herd.next().is_none());
        }
    }
    Ok(())
}
