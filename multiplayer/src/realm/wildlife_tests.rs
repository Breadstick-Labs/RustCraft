use super::*;
use rustcraft_survival::{
    Stack,
    life::{Body, Creature},
};
use rustcraft_voxel::Block;

#[test]
fn both_clients_see_the_same_herd_follow_food_and_resume_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Pasture", None)?;
    let farmer = [3; 32];
    let visitor = [1; 32];
    let (_, mut a) = realm.join(farmer, "Farmer".into(), 2)?;
    let (_, mut b) = realm.join(visitor, "Visitor".into(), 2)?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in -8..=10 {
        for z in -3..=3 {
            layer.world.set(x, 118, z, Block::Stone);
            for y in 119..=122 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    layer
        .life
        .entity([0.5, 119., 0.5], Body::Creature(Creature::Cow), 10);
    for (id, x) in [(farmer, 8.5), (visitor, -1.5)] {
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 119., 0.5]);
    }
    realm.explorers.get_mut(&farmer).unwrap().pack.items.belt[0] = Some(Stack::one(296));
    for _ in 0..25 {
        realm.step();
    }
    let find_cow = |frame: Frame| {
        frame
            .entities
            .into_iter()
            .find(|e| matches!(e.body, Body::Creature(Creature::Cow)))
            .unwrap()
            .at
    };
    let first = find_cow(realm.frame(&farmer, &mut a)?);
    assert_eq!(first, find_cow(realm.frame(&visitor, &mut b)?));
    assert!(first[0] > 2.5, "the closer observer has no food");
    realm.checkpoint().write()?;
    for _ in 0..15 {
        realm.step();
    }
    let expected = find_cow(realm.frame(&farmer, &mut a)?);
    drop(realm);

    let mut reopened = Realm::open(dir.path(), "ignored on restart", None)?;
    let (_, mut cursor) = reopened.join(farmer, "Farmer".into(), 2)?;
    assert_eq!(find_cow(reopened.frame(&farmer, &mut cursor)?), first);
    for _ in 0..15 {
        reopened.step();
    }
    assert_eq!(find_cow(reopened.frame(&farmer, &mut cursor)?), expected);
    Ok(())
}
