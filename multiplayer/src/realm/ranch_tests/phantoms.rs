use super::*;
use rustcraft_survival::life::{FelinePose, MobSignal};

#[test]
fn phantom_dive_and_hidden_feline_reach_both_peers_across_restart() -> Result<()> {
    for kind in [Creature::Cat, Creature::Ocelot] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "42", None)?;
        let mut views = join(&mut game)?;
        let flier = pen(&mut game, Creature::Phantom, Block::Air);
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        let life = &mut layer.life;
        life.set_world_time(18_000);
        life.entities[0].at[1] = 126.;
        // Inside the expanded search box but beyond a 16-block sphere.
        layer.world.set(13, 115, 8, Block::Stone);
        for y in 116..=126 {
            layer.world.set(13, y, 8, Block::Air);
            layer.world.set(7, y, 3, Block::Stone);
        }
        life.entity([13.5, 116., 8.5], Body::Creature(kind), 10);
        let feline = life.entities.last().unwrap().id;
        for t in 1..=21 {
            game.step();
            if t == 12 || t == 15 {
                game.checkpoint().write()?;
                drop(game);
                game = Realm::open(dir.path(), "restored", None)?;
                views = join(&mut game)?;
            }
            if t < 12 {
                continue;
            }
            for (id, view) in &mut views {
                let f = game.frame(id, view)?;
                let scene = Frame::from_scene(f.decode_scene()?)
                    .unwrap_or_else(|| panic!("invalid {kind:?} t{t} {:?}", f.entities));
                let get = |id| scene.entities.iter().find(|e| e.id == id).unwrap();
                assert_eq!(
                    get(feline).feline_pose() == FelinePose::Hiss,
                    kind == Creature::Cat && (13..21).contains(&t),
                    "{kind:?} t{t}"
                );
                assert_eq!(
                    get(flier).mob_signal() == MobSignal::Follow,
                    kind == Creature::Ocelot || t == 12,
                    "{kind:?} t{t}"
                );
            }
        }
    }
    Ok(())
}
