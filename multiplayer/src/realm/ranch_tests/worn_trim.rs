use super::*;
use rustcraft_survival::{
    Difficulty,
    life::{
        ArmorMaterial, Explorer, Station,
        villagers::{Origin, Outfit, Profession},
    },
    workshop::Kind,
};

#[test]
fn worn_trim_reaches_both_peers_and_rejects_conflicting_armor_after_restart() -> Result<()> {
    for patient in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "25", None)?;
        let mut views = join(&mut game)?;
        let target = pen(&mut game, Creature::Zombie, Block::Air);
        let mut smith = Explorer::default();
        smith.station = Station::Workshop([0; 3], Kind::Smithing);
        smith.pack.grid.slots[..3].copy_from_slice(&[729, 311, 266].map(|id| Some(Stack::one(id))));
        let armor = smith.workshop().unwrap().result;
        let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
        life.time = 3_600_000;
        life.set_world_time(18_000);
        life.rules.difficulty = Difficulty::Hard;
        if patient {
            life.entities[0].form = rustcraft_survival::life::Form::Infected(Outfit {
                origin: Origin::Savanna,
                profession: Profession::Cleric,
            });
        } else {
            life.equip_raider(2, Creature::Zombie);
        }
        life.drop_stack(life.entities[0].at, armor);
        for id in [FIRST, SECOND] {
            game.online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([0.5, 116., 4.5]);
        }
        for _ in 0..10 {
            game.step();
        }
        let word = armor.worn_appearance();
        for restart in [false, true] {
            if restart {
                game.checkpoint().write()?;
                drop(game);
                game = Realm::open(dir.path(), "restored", None)?;
                views = join(&mut game)?;
            }
            for (id, view) in &mut views {
                let packet = game.frame(id, view)?;
                let frame = Frame::from_scene(packet.decode_scene()?).unwrap();
                let zombie = frame.entities.iter().find(|e| e.id == target).unwrap();
                assert_eq!(
                    zombie.kit.armor(1),
                    ArmorMaterial::Diamond,
                    "patient {patient}"
                );
                assert_eq!(frame.village.armor_trims, [(target, [0, word, 0, 0])]);
                assert_eq!(
                    frame.village.patient(target).map(|p| p.gear[2]),
                    patient.then_some(311)
                );
                for row in [
                    (target, [word, 0, 0, 0]),
                    (target, [0, 311, 0, 0]),
                    (target, [0, word ^ 311 ^ 307, 0, 0]),
                    (target, [0, 0xb000 | 311, 0, 0]),
                    (target + 1, [0, word, 0, 0]),
                ] {
                    let mut forged = packet.decode_scene()?;
                    forged.frame.village.armor_trims[0] = row;
                    assert!(Frame::from_scene(forged).is_none());
                }
                if patient {
                    let mut stale = packet.decode_scene()?;
                    stale.frame.village.patients[0].gear[2] = 307;
                    assert!(Frame::from_scene(stale).is_none());
                    let mut missing = packet.decode_scene()?;
                    missing.frame.village.patients.clear();
                    assert!(Frame::from_scene(missing).is_none());
                }
            }
        }
    }
    Ok(())
}
