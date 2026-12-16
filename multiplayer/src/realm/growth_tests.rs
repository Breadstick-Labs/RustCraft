//! Growth uses live bodies. An offline visitor can return after the tree grows.
use super::*;
use rustcraft_survival::Stack;
use rustcraft_voxel::Block;

#[test]
fn fertilizer_respects_the_chunk_seam_and_a_returning_visitor_gets_safe_footing() -> Result<()> {
    const A: Id = [1; 32];
    const B: Id = [2; 32];
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "Field", None)?;
    r.join(A, "Farmer".into(), 2)?;
    r.join(B, "Visitor".into(), 2)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 12..=19 {
        for z in -3..=4 {
            layer.world.set(x, 115, z, Block::Grass);
            for y in 116..=124 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    layer.world.set(15, 116, 0, Block::SpruceSapling);
    let dose = Stack {
        meta: 15,
        ..Stack::one(351)
    };
    r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(dose);
    r.online
        .get_mut(&A)
        .unwrap()
        .player
        .relocate([15.5, 116., 3.5]);
    r.online
        .get_mut(&B)
        .unwrap()
        .player
        .relocate([16.15, 116., 0.5]);
    let use_dose = Input {
        pitch: -0.4,
        command: Some(Command::Use),
        ..Default::default()
    };
    r.input(&A, use_dose)?;
    r.step();
    assert_eq!(r.explorers[&A].pack.items.belt[0], Some(dose));
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(layer.world.get(15, 116, 0), Block::SpruceSapling);
    assert_eq!(layer.world.get(15, 115, 0), Block::Grass);
    r.leave(&B);
    r.input(&A, use_dose)?;
    r.step();
    assert!(r.explorers[&A].pack.items.belt[0].is_none());
    assert_eq!(r.explorers[&A].journal.used[&351], 1);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "Field", None)?;
    let (back, _) = r.join(B, "Visitor".into(), 2)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    assert_eq!(layer.world.get(15, 116, 0), Block::SpruceLog);
    assert!(!back.player.obstructed_by_edit(&layer.world));
    assert_ne!(back.player.feet, [16.15, 116., 0.5]);
    r.input(
        &B,
        Input {
            movement: [1, 0],
            ..Default::default()
        },
    )?;
    r.step();
    assert!(r.online[&B].player.feet[0] > back.player.feet[0]);
    Ok(())
}
