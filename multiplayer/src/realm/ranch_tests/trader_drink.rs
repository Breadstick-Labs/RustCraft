use super::*;
use rustcraft_survival::life::MobSignal;

#[test]
fn trader_drink_and_concealment_match_across_two_rejoining_views() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let id = pen(&mut game, Creature::WanderingTrader, Block::Stone);
    for milk in [false, true] {
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.set_world_time(if milk { 3000 } else { 15000 });
        for [x, z] in [[-1, -2], [1, -2], [0, -1]] {
            layer.world.set(x, 116, z, Block::Stone);
        }
        for tick in 0..=32 {
            game.step();
            if tick == 17 {
                game.checkpoint().write()?;
                drop(game);
                game = Realm::open(dir.path(), "restored", None)?;
                views = join(&mut game)?;
            }
            if !matches!(tick, 0 | 17 | 18 | 31 | 32) {
                continue;
            }
            for (peer, baseline) in &mut views {
                let f = game.frame(peer, baseline)?;
                let scene = f.decode_scene()?;
                let snapshot = Frame::from_scene(scene).unwrap_or_else(|| {
                    panic!(
                        "invalid snapshot milk {milk} age {tick}, trader {:?}",
                        f.entities.iter().find(|e| e.id == id)
                    )
                });
                let e = snapshot.entities.iter().find(|e| e.id == id).unwrap();
                assert_eq!(
                    snapshot.elixirs.creature(id).invisible,
                    milk != (tick == 32)
                );
                assert_eq!(e.trader_milk(), milk && tick < 32);
                if tick < 32 {
                    assert_eq!(e.mob_signal(), MobSignal::Drink(tick));
                } else {
                    assert!(!matches!(e.mob_signal(), MobSignal::Drink(_)));
                }
                assert!(snapshot.village.trader_offer(e, 0).is_some());
                let mut invalid = f.decode_scene()?;
                let trader = invalid
                    .frame
                    .entities
                    .iter_mut()
                    .find(|e| e.id == id)
                    .unwrap();
                if tick == 32 {
                    trader.set_milk(true);
                } else {
                    trader.form = rustcraft_survival::life::Form::Hanging;
                }
                assert!(Frame::from_scene(invalid).is_none());
            }
        }
    }
    Ok(())
}
