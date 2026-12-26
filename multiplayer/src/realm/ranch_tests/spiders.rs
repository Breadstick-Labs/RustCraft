use super::*;
use rustcraft_survival::life::{Jockey, Weapon};

#[test]
fn spider_passenger_survives_host_restart_and_both_views_release_when_submerged() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let mount = pen(&mut game, Creature::Spider, Block::Air);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.set_world_time(18_000);
    life.entity([0.5, 116.065, -1.5], Body::Creature(Creature::Skeleton), 20);
    let archer = life.entities.last_mut().unwrap();
    archer.kit = archer.kit.with_left_handed(true).with_weapon(Weapon::Bow);
    let rider = archer.id;
    let kit = archer.kit;
    let pair = Jockey { mount, rider };
    let mut disk = serde_json::to_value(&*life)?;
    disk["jockeys"] = serde_json::json!([pair]);
    *life = serde_json::from_value(disk)?;
    assert!(life.valid_horses());
    for step in 0..4 {
        if step == 2 {
            let w = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().world;
            for y in 116..=117 {
                w.set(0, y, -2, Block::Water);
            }
            game.step();
        } else if step != 0 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let scene = Frame::from_scene(f.decode_scene()?).expect("valid spider and archer");
            let archer = scene.entities.iter().find(|e| e.id == rider).unwrap();
            assert_eq!(archer.kit, kit);
            assert_eq!(archer.weapon(), Weapon::Bow);
            assert!(scene.entities.iter().any(|e| e.id == mount));
            if step >= 2 {
                assert!(scene.horses.jockeys.is_empty());
                continue;
            }
            assert_eq!(scene.horses.jockeys, [pair]);
            for invalid in 0..4 {
                let mut bad = f.decode_scene()?;
                let find = |id| bad.frame.entities.iter().position(|e| e.id == id).unwrap();
                let i = find(mount);
                let j = find(rider);
                match invalid {
                    0 => bad.frame.entities[i].body = Body::Creature(Creature::CaveSpider),
                    1 => bad.frame.entities[j].body = Body::Creature(Creature::Parched),
                    2 => bad.frame.entities[j].at[1] += 0.25,
                    _ => bad.frame.horses.jockeys.push(pair),
                }
                assert!(Frame::from_scene(bad).is_none());
            }
        }
    }
    Ok(())
}
