use super::*;
use rustcraft_survival::{environment::Weather, life::PandaPose};

#[test]
fn panda_weather_cues_match_both_peers_and_the_saved_phenotype() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let panda = pen(&mut game, Creature::Panda, Block::Air);
    let key = panda.to_string();
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let e = layer.life.entities.last_mut().unwrap();
    e.paint(2);
    e.health = 20;

    let mut saved = serde_json::to_value(&layer.life)?;
    let genes = serde_json::json!(["Worried", "Brown"]);
    saved["families"]["pandas"][&key] = genes.clone();
    layer.life = serde_json::from_value(saved)?;
    game.step();
    for t in 1..=4 {
        if t == 2 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
        assert_eq!(
            serde_json::to_value(&*life)?["families"]["pandas"][&key],
            genes
        );
        if t != 2 {
            life.environment.weather = if t == 3 {
                Weather::Clear
            } else {
                Weather::Thunder
            };
        }
        game.step();
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let scene = Frame::from_scene(f.decode_scene()?)
                .unwrap_or_else(|| panic!("invalid at {t} id {id:?}"));
            let e = scene.entities.iter().find(|e| e.id == panda).unwrap();
            assert_eq!((e.form.coat(), e.health), (2, 20));
            assert_eq!(
                e.panda_pose(),
                (t != 3).then_some(PandaPose::Hiding),
                "t={t} id={id:?}"
            );
            assert!(!e.seated());
        }
    }
    Ok(())
}
