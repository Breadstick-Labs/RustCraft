use super::*;
use crate::wire::Frame;
use Dimension::{Nether, Overworld};
use rustcraft_survival::{
    Stack,
    life::{Aim, Body, ShotKind},
};

#[test]
fn opposing_wind_charges_exchange_once_and_resume_in_the_other_clients_world() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Headwind", None)?;
    let sides = [([1; 32], Overworld, 8.5, 9.5), ([2; 32], Nether, 9.5, 8.5)];
    for (id, dim, x, _) in sides {
        realm.join(id, format!("Watcher{}", id[0]), 2)?;
        let actor = realm.explorers.get_mut(&id).unwrap();
        actor.journey.dimension = dim;
        actor.pack.items.belt[0] = Some(Stack::one(723));
        let feet = [x, 99., 11.5];
        realm.online.get_mut(&id).unwrap().player.relocate(feet);
        let layer = realm.layers.get_mut(&dim).unwrap();
        let (l, w) = (&mut layer.life, &mut layer.world);
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        for x in 7..=10 {
            for z in 3..=12 {
                w.set(x, 98, z, Block::Stone);
                for y in 99..=102 {
                    w.set(x, y, z, Block::Air);
                }
            }
        }
        l.gates.push(portals::build_gate(w, [8, 99, 8]));
        l.act(
            w,
            actor,
            Aim {
                feet,
                direction: [0., 0., -1.],
                hit: None,
                can_place: false,
                slot: 0,
            },
            false,
            Some(Command::Use),
        );
        assert!(actor.pack.items.belt[0].is_none());
    }
    realm.step();
    realm.step();
    for (_, dim, _, incoming) in sides {
        let live = &realm.layers[&dim].life.entities;
        assert_eq!(live.len(), 1);
        assert!((live[0].at[0] - incoming).abs() < 0.15);
        assert!((live[0].at[2] - 8.5).abs() < 0.15);
    }
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "", None)?;
    for (id, dim, _, incoming) in sides {
        let (player, mut cursor) = realm.join(id, format!("Watcher{}", id[0]), 2)?;
        assert_eq!(player.dimension, dim);
        let frame = realm.frame(&id, &mut cursor)?;
        let received: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
        assert_eq!(received.entities.len(), 1);
        let e = &received.entities[0];
        assert!(matches!(
            e.body,
            Body::Shot {
                kind: ShotKind::WindCharge,
                ..
            }
        ));
        assert!((e.at[0] - incoming).abs() < 0.15);
        assert!((e.at[2] - 8.5).abs() < 0.15);
    }
    realm.step();
    for (_, dim, _, incoming) in sides {
        let live = &realm.layers[&dim].life.entities;
        assert_eq!(live.len(), 1);
        assert!((live[0].at[0] - incoming).abs() < 0.15);
        assert!((live[0].at[2] - 7.).abs() < 0.15);
    }
    Ok(())
}
