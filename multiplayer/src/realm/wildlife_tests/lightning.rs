use super::*;
use rustcraft_survival::{Difficulty, environment::Lightning, life::villagers::Profession};

#[test]
fn lightning_ends_the_same_market_for_both_visitors_across_restart() -> Result<()> {
    let guests = [([2; 32], "West"), ([4; 32], "East")];
    for difficulty in [Difficulty::Normal, Difficulty::Peaceful] {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "39", None)?;
        for ((key, name), x) in guests.into_iter().zip([5.5, 11.5]) {
            realm.join(key, name.into(), 2)?;
            realm
                .online
                .get_mut(&key)
                .unwrap()
                .player
                .relocate([x, 116., 8.5]);
        }
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.set_world_time(6000);
        layer.life.rules.difficulty = difficulty;
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = true;
        for x in 4..=12 {
            for z in 4..=12 {
                layer.world.set(x, 115, z, Block::Stone);
                for y in 116..=119 {
                    layer.world.set(x, y, z, Block::Air);
                }
            }
        }
        layer.world.set(9, 116, 6, Block::Composter);
        layer
            .life
            .entity([8.5, 116., 6.5], Body::Creature(Creature::Villager), 20);
        let id = layer.life.entities.last().unwrap().id;
        realm.step();

        for phase in 0..=2 {
            if phase == 1 {
                let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
                layer.life.environment.lightning = Some(Lightning {
                    at: [8, 116, 6],
                    tick: layer.life.time + 1,
                });
                realm.step();
            } else if phase == 2 {
                realm.checkpoint().write()?;
                drop(realm);
                realm = Realm::open(dir.path(), "ignored", None)?;
                for (key, name) in guests.into_iter().rev() {
                    realm.join(key, name.into(), 2)?;
                }
            }
            let converted = phase != 0 && difficulty == Difficulty::Normal;
            for (key, _) in guests {
                let frame = realm.frame(&key, &mut Baseline::default())?;
                let peer: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
                let mut seen = peer.entities.iter().filter(|e| e.id == id);
                let e = seen.next().unwrap();
                assert!(seen.next().is_none());
                assert_eq!(
                    peer.village.farmers.iter().any(|row| row.id == id),
                    !converted
                );
                if converted {
                    assert!(matches!(e.body, Body::Creature(Creature::Witch)));
                    assert_eq!(e.health, 26);
                } else {
                    assert_eq!(e.villager().unwrap().profession, Profession::Farmer);
                    assert_eq!(e.health, if phase == 0 { 20 } else { 15 });
                }
            }
        }
    }
    Ok(())
}
