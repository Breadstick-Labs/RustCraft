use super::*;
use Creature::PolarBear;

#[test]
fn polar_warning_is_shared_and_cub_age_survives_a_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "41", None)?;
    let mut views = join(&mut game)?;
    let adult = pen(&mut game, PolarBear, Block::Air);
    let dim = Dimension::Overworld;
    let life = &mut game.layers.get_mut(&dim).unwrap().life;
    life.entities[0].at[2] = -1.;
    life.entities[0].health = 30;
    life.entity([-1.5, 116., -2.5], Body::Young(PolarBear), 30);
    let cub = life.entities.last().unwrap().id;
    let mut first = None;
    for t in 1..=100 {
        game.online
            .get_mut(&SECOND)
            .unwrap()
            .player
            .relocate([2.5, 116., 1.5]);
        game.step();
        let mut poses = Vec::new();
        for (id, view) in &mut views {
            let frame = game.frame(id, view)?;
            let scene = Frame::from_scene(frame.decode_scene()?)
                .unwrap_or_else(|| panic!("invalid t{t} {:?}", frame.entities));
            let get = |id| scene.entities.iter().find(|e| e.id == id).unwrap();
            assert!(matches!(get(cub).body, Body::Young(PolarBear)));
            assert_eq!(get(cub).bear_stance(), 0);
            assert!(!get(cub).bear_warning());
            poses.push((get(adult).bear_stance(), get(adult).bear_warning()));
        }
        assert_eq!(poses[0], poses[1]);
        if first.is_none() && poses[0].1 {
            assert_eq!(poses[0].0, 1);
            first = Some(t);
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        if first.is_some_and(|start| t == start + 5) {
            assert_eq!(poses[0], (6, true));
            let life = &game.layers[&dim].life;
            let saved = life.entities.iter().find(|e| e.id == cub).unwrap();
            assert_eq!(serde_json::to_value(saved)?["age"], t);
            return Ok(());
        }
    }
    panic!("adult never warned");
}
