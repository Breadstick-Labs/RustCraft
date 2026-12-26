use super::*;
use rustcraft_survival::{Difficulty, life::ArmorMaterial};

#[test]
fn copper_plate_preserves_both_peers_equipment_and_one_roll_after_restart() -> Result<()> {
    // Same loadout. The kill tick changes the independent piece rolls.
    for (delay, expected) in [(0, &[][..]), (2, &[726, 728][..])] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "25", None)?;
        let mut views = join(&mut game)?;
        let target = pen(&mut game, Creature::Zombie, Block::Air);
        game.online
            .get_mut(&SECOND)
            .unwrap()
            .player
            .relocate([2.5, 116., 0.5]);
        let armor = [725, 726, 727, 728].map(|id| {
            Some(Stack {
                meta: 11 | (2 << 13),
                ..Stack::one(id)
            })
        });
        game.explorers.get_mut(&SECOND).unwrap().gear.armor = armor;
        game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(276));
        let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
        life.time = 3_600_000 + delay;
        life.set_world_time(18_000);
        life.rules.difficulty = Difficulty::Hard;
        life.entities[0].health = 1;
        life.equip_raider(416, Creature::Zombie);
        for (id, view) in &mut views {
            let frame = Frame::from_scene(game.frame(id, view)?.decode_scene()?).unwrap();
            let zombie = frame.entities.iter().find(|e| e.id == target).unwrap();
            assert!((0..4).all(|slot| zombie.kit.armor(slot) == ArmorMaterial::Copper));
        }
        game.input(
            &FIRST,
            Input {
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
                assert_eq!(frame.explorer.journal.kills, u32::from(*id == FIRST));
                if *id == SECOND {
                    assert_eq!(frame.explorer.gear.armor, armor);
                } else {
                    assert_eq!(frame.peers[0].armor, [725, 726, 727, 728]);
                }
                let mut pieces: Vec<_> = frame
                    .entities
                    .iter()
                    .filter_map(|e| match e.body {
                        Body::Drop(s) if (725..=728).contains(&s.id) => Some((s.id, e.id, s)),
                        _ => None,
                    })
                    .collect();
                pieces.sort_by_key(|p| p.0);
                assert_eq!(pieces.iter().map(|p| p.0).collect::<Vec<_>>(), expected);
                assert!(pieces.iter().all(|p| p.2.valid()
                    && p.2.damage() > 0
                    && p.2.spells() != Default::default()));
                assert_eq!(&pieces, original.get_or_insert_with(|| pieces.clone()));
            }
        }
    }
    Ok(())
}
