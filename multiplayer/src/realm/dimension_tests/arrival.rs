//! A guest can change the pad while another is still on the home side.
use super::*;
use rustcraft_voxel::{ChunkPos, World, realms::END_ARRIVAL};

#[test]
fn delayed_arrival_repairs_the_pad_for_both_peers_after_a_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Delayed crossing", None)?;
    let (a, b) = ([41; 32], [42; 32]);
    realm.join(a, "Builder".into(), 2)?;
    realm.join(b, "Visitor".into(), 2)?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    for x in 0..=3 {
        layer.world.set(x, 118, 0, Block::Stone);
    }
    layer.world.set(0, 119, 0, Block::EndPortal);
    realm
        .online
        .get_mut(&a)
        .unwrap()
        .player
        .relocate([0.5, 119., 0.5]);
    realm
        .online
        .get_mut(&b)
        .unwrap()
        .player
        .relocate([3.5, 119., 0.5]);
    realm.step();
    let [x, y, z] = END_ARRIVAL;
    let pad = [x, y - 1, z];
    let builder = realm.online.get_mut(&a).unwrap();
    assert_eq!(builder.player.feet, [100.5, 50., 0.5]);
    builder.player.relocate([102.5, 50., 0.5]);
    let layer = realm.layers.get_mut(&Dimension::End).unwrap();
    assert!(layer.life.change(&mut layer.world, pad, Block::Air));
    assert!(
        layer
            .life
            .change(&mut layer.world, [x, y, z + 1], Block::Bookshelf)
    );
    realm.step();
    realm.checkpoint().write()?;
    drop(realm);

    let mut realm = Realm::open(dir.path(), "Other", None)?;
    let (info, mut left) = realm.join(a, "Builder".into(), 2)?;
    let (_, mut right) = realm.join(b, "Visitor".into(), 2)?;
    let mut worlds = [
        World::with_generator(info.seed, Generator::End),
        World::with_generator(info.seed, Generator::End),
    ];
    let apply = |world: &mut World, patch: crate::wire::Patch| {
        let edits = patch
            .cells
            .into_iter()
            .map(|(idx, s)| (idx, Block::from_state_id(s).unwrap()))
            .collect::<Vec<_>>();
        assert!(world.apply_edits(
            ChunkPos {
                x: patch.x,
                z: patch.z
            },
            &edits
        ));
    };
    for patch in realm.frame(&a, &mut left)?.patches {
        apply(&mut worlds[0], patch);
    }
    assert_eq!(worlds[0].get(x, y - 1, z), Block::Air);
    assert_eq!(realm.frame(&b, &mut right)?.generator, Generator::CURRENT);
    realm
        .online
        .get_mut(&b)
        .unwrap()
        .player
        .relocate([0.5, 119., 0.5]);
    realm.step();
    for (i, (id, cursor)) in [(a, &mut left), (b, &mut right)].into_iter().enumerate() {
        let frame = realm.frame(&id, cursor)?;
        assert_eq!(frame.generator, Generator::End);
        assert_eq!(frame.peers.len(), 1);
        for patch in frame.patches {
            apply(&mut worlds[i], patch);
        }
        assert_eq!(worlds[i].get(x, y - 1, z), Block::Obsidian);
        assert_eq!(worlds[i].get(x, y, z + 1), Block::Bookshelf);
    }
    for _ in 0..40 {
        realm.step();
    }
    let guest = realm.frame(&b, &mut right)?;
    assert_eq!(guest.player.feet, [100.5, 50., 0.5]);
    assert!(guest.player.grounded());
    assert_eq!(guest.explorer.vitals.health, 20);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "Other", None)?;
    let layer = realm.layers.get_mut(&Dimension::End).unwrap();
    assert_eq!(layer.world.get(x, y - 1, z), Block::Obsidian);
    assert_eq!(layer.world.get(x, y, z + 1), Block::Bookshelf);
    Ok(())
}
