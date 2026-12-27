use super::*;

#[test]
fn pasture_voices_reach_both_observers_before_and_after_growth() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "271", None)?;
    let mut views = join(&mut game)?;
    let mut births = Vec::new();
    for (kind, x) in [(Creature::Chicken, -1.), (Creature::Cow, 1.)] {
        for bank in [0, 1] {
            let id = pen(&mut game, kind, Block::Air);
            let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
            let e = life.entities.last_mut().unwrap();
            e.body = Body::Young(kind);
            e.health = if kind == Creature::Cow { 10 } else { 4 };
            e.at = [x, 116., -1. - 2. * f32::from(bank)];
            e.form = rustcraft_survival::life::Form::breed(kind, 2, bank);
            births.push((id, kind, e.form));
        }
    }
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    let mut saved = serde_json::to_value(&*life)?;
    for e in saved["entities"].as_array_mut().unwrap() {
        if births.iter().any(|(id, _, _)| e["id"] == *id) {
            e["age"] = 23_999.into();
        }
    }
    *life = serde_json::from_value(saved)?;
    for step in 0..4 {
        if step == 2 {
            game.step();
        } else if step != 0 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let scene = Frame::from_scene(f.decode_scene()?).unwrap();
            for &(animal, kind, expected) in &births {
                let e = scene.entities.iter().find(|e| e.id == animal).unwrap();
                assert_eq!(e.form, expected);
                assert_eq!(matches!(e.body, Body::Young(k) if k == kind), step < 2);
                assert_eq!(matches!(e.body, Body::Creature(k) if k == kind), step >= 2);
            }
        }
    }
    Ok(())
}
