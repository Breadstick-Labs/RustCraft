use super::*;
use rustcraft_survival::life::{Jockey, Weapon};

#[test]
fn both_clients_see_the_same_single_rider_roll_after_reopening() -> Result<()> {
    for (kind, delay, item, drops) in [
        (Creature::ZombieHorse, 0, 40, 1),
        (Creature::ZombieHorse, 3, 40, 0),
        (Creature::Chicken, 0, 2269, 1),
    ] {
        let chicken = kind == Creature::Chicken;
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "25", None)?;
        let mut views = join(&mut game)?;
        let mount = pen(&mut game, kind, Block::Air);
        game.online
            .get_mut(&SECOND)
            .unwrap()
            .player
            .relocate([2.5, 116., 0.5]);
        game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(276));
        let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
        life.set_world_time(18_000);
        if chicken {
            life.entities
                .iter_mut()
                .find(|e| e.id == mount)
                .unwrap()
                .health = 4;
        }
        life.entity(
            [0.5, if chicken { 116.5125 } else { 117.13125 }, -1.5],
            Body::Young(Creature::Zombie),
            1,
        );
        let rider = life.entities.last_mut().unwrap();
        rider.kit = rider.kit.with_weapon(Weapon::IronSpear);
        let seat = Jockey {
            mount,
            rider: rider.id,
        };
        let mut saved = serde_json::to_value(&*life)?;
        saved["jockeys"] = serde_json::json!([seat]);
        if chicken {
            saved["recovery"] = serde_json::json!({"patients":{},"grateful":{},"dizzy":{},"cages":[],"jockey_chickens":[mount]});
        }
        *life = serde_json::from_value(saved)?;
        assert!(life.valid_horses());
        for _ in 0..delay {
            game.step();
        }
        for (id, view) in &mut views {
            let frame = Frame::from_scene(game.frame(id, view)?.decode_scene()?).unwrap();
            assert_eq!(frame.horses.jockeys, [seat]);
        }
        game.input(
            &FIRST,
            Input {
                pitch: if chicken { -0.27 } else { 0.21 },
                command: Some(Command::Attack),
                ..Default::default()
            },
        )?;
        game.step();
        let mut original = None;
        for restart in [false, true] {
            if restart {
                game.checkpoint().write()?;
                drop(game);
                game = Realm::open(dir.path(), "restored", None)?;
                views = join(&mut game)?;
            }
            for (id, view) in &mut views {
                let frame = Frame::from_scene(game.frame(id, view)?.decode_scene()?).unwrap();
                assert!(frame.horses.jockeys.is_empty());
                assert!(frame.entities.iter().any(|e| e.id == mount));
                let ids: Vec<_> = frame
                    .entities
                    .iter()
                    .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(item)))
                    .map(|e| e.id)
                    .collect();
                assert_eq!(ids.len(), drops, "delay {delay}");
                assert_eq!(&ids, original.get_or_insert_with(|| ids.clone()));
                assert_eq!(frame.explorer.journal.kills, u32::from(*id == FIRST));
            }
        }
    }
    Ok(())
}
