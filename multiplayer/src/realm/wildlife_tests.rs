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

#[test]
fn nearby_parent_survives_a_full_frame_for_both_arrivals_and_after_rejoin() -> Result<()> {
    use rustcraft_survival::progress::Mode;
    for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "77", None)?;
        realm.mode = mode;
        let farmer = [3; 32];
        let visitor = [1; 32];
        let (_, mut a) = realm.join(farmer, "Farmer".into(), 2)?;
        let (_, mut b) = realm.join(visitor, "Visitor".into(), 2)?;
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = false;
        for z in -3..=1 {
            layer.world.set(0, 115, z, Block::Stone);
            for y in 116..=119 {
                layer.world.set(0, y, z, Block::Air);
            }
        }
        for _ in 0..512 {
            layer.life.drop_stack([15.5, 116., 0.5], Stack::one(3));
        }
        layer
            .life
            .entity([0.5, 116., -1.5], Body::Creature(Creature::Cow), 10);
        let cow = layer.life.entities.last().unwrap().id;
        for id in [farmer, visitor] {
            realm
                .online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([0.5, 116., 0.5]);
        }
        realm.explorers.get_mut(&farmer).unwrap().pack.items.belt[0] = Some(Stack::one(296));
        let check = |frame: Frame, ready: bool| -> Result<()> {
            let f: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
            assert_eq!(f.entities.len(), 512);
            assert!(
                f.entities
                    .iter()
                    .any(|e| e.id == cow && matches!(e.body, Body::Creature(Creature::Cow)))
            );
            assert_eq!(f.courting.contains(&cow), ready);
            Ok(())
        };
        check(realm.frame(&farmer, &mut a)?, false)?;
        check(realm.frame(&visitor, &mut b)?, false)?;
        realm.input(
            &farmer,
            Input {
                pitch: -0.4,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        realm.step();
        let frame = realm.frame(&farmer, &mut a)?;
        assert_eq!(
            frame.explorer.pack.items.belt[0].is_some(),
            mode == Mode::Creative
        );
        check(frame, true)?;
        check(realm.frame(&visitor, &mut b)?, true)?;
        realm.checkpoint().write()?;
        drop(realm);
        let mut restored = Realm::open(dir.path(), "ignored", None)?;
        for (id, name) in [(visitor, "Visitor"), (farmer, "Farmer")] {
            let (_, mut baseline) = restored.join(id, name.into(), 2)?;
            check(restored.frame(&id, &mut baseline)?, true)?;
        }
    }
    Ok(())
}
