//! A level-only change has to cross the real per-session patch cursor.
use super::*;
use rustcraft_voxel::Block;

#[test]
fn lava_depth_change_reaches_a_live_peer_and_a_fresh_baseline() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "49", None)?;
    let id = [33; 32];
    realm.join(id, "River".into(), 2)?;
    realm
        .online
        .get_mut(&id)
        .unwrap()
        .relocate([8.5, 116., 10.5]);
    let dim = Dimension::Overworld;
    let layer = realm.layers.get_mut(&dim).unwrap();
    layer.life.rules.spawn_monsters = false;
    layer.life.rules.spawn_animals = false;
    for x in 4..=12 {
        for z in 6..=12 {
            for y in 115..=120 {
                let wall =
                    y == 115 || y == 116 && (z == 7 || z == 9 || (z == 8 && (x == 4 || x == 12)));
                layer
                    .world
                    .set(x, y, z, if wall { Block::Stone } else { Block::Air });
            }
        }
    }
    let index = ((116 - layer.world.min_y()) * 256 + 8 * 16 + 8) as u32;
    let depth = |frame: Frame| {
        frame
            .patches
            .iter()
            .find(|p| p.x == 0 && p.z == 0)
            .and_then(|p| p.cells.iter().find(|(i, _)| *i == index))
            .and_then(|&(_, state)| Block::from_state_id(state))
    };
    layer
        .life
        .change(&mut layer.world, [6, 116, 8], Block::Lava);
    for _ in 0..60 {
        realm.step();
    }
    let mut live = Baseline::default();
    assert_eq!(depth(realm.frame(&id, &mut live)?), Some(Block::LavaFlow4));
    assert_eq!(depth(realm.frame(&id, &mut live)?), None);
    let layer = realm.layers.get_mut(&dim).unwrap();
    layer
        .life
        .change(&mut layer.world, [9, 116, 8], Block::Lava);
    for _ in 0..30 {
        realm.step();
    }
    assert_eq!(depth(realm.frame(&id, &mut live)?), Some(Block::LavaFlow2));
    assert_eq!(
        depth(realm.frame(&id, &mut Baseline::default())?),
        Some(Block::LavaFlow2)
    );
    assert_eq!(depth(realm.frame(&id, &mut live)?), None);
    Ok(())
}

#[test]
fn lava_heat_and_immunity_agree_for_host_and_remote_observer() -> Result<()> {
    use rustcraft_survival::life::{Body, Creature};
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "79", None)?;
    let id = [37; 32];
    realm.join(id, "Observer".into(), 2)?;
    let feet = [8.5, 116., 12.5];
    realm.online.get_mut(&id).unwrap().relocate(feet);
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    let mut checks = Vec::new();
    for (x, fluid) in [(6, Block::Lava), (10, Block::LavaFlow6)] {
        for (z, kind) in [(5, Creature::Cow), (9, Creature::Strider)] {
            for (dx, dz) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                layer.world.set(x + dx, 116, z + dz, Block::Stone);
            }
            layer.world.set(x, 115, z, Block::Stone);
            layer.world.set(x, 116, z, fluid);
            layer.world.set(x, 117, z, Block::Air);
            layer.world.set(x, 118, z, Block::Stone);
            layer.life.entity(
                [x as f32 + 0.5, 116., z as f32 + 0.5],
                Body::Creature(kind),
                10,
            );
            checks.push((layer.life.entities.last().unwrap().id, kind));
        }
    }
    realm.step();
    let host = realm.layers[&Dimension::Overworld].life.visible(feet);
    let frame = realm.frame(&id, &mut Baseline::default())?;
    let remote: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
    for list in [&host, &remote.entities] {
        for &(target, kind) in &checks {
            let mob = list.iter().find(|e| e.id == target).unwrap();
            let expected = if kind == Creature::Cow {
                (6, true)
            } else {
                (10, false)
            };
            assert_eq!((mob.health, mob.on_fire()), expected, "{kind:?}");
        }
    }
    Ok(())
}
