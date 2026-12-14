use super::{Dimension, Realm};
use rustcraft_voxel::{
    Block, ChunkPos, Generator, HEIGHT, WIDTH, World, lighting::ColumnLight, millwater,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

fn digest(world: &mut World, pos: ChunkPos) -> [u8; 32] {
    let center = world.column(pos).clone();
    let ring = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ]
    .map(|(dx, dz)| {
        world
            .column(ChunkPos {
                x: pos.x + dx,
                z: pos.z + dz,
            })
            .clone()
    });
    let light = ColumnLight::build(&center, ring.each_ref().map(Some));
    let mut hash = Sha256::new();
    for y in 0..HEIGHT {
        for z in 0..WIDTH {
            for x in 0..WIDTH {
                hash.update(center.get(x, y, z).state_id().to_le_bytes());
            }
        }
    }
    hash.update(light.center());
    hash.finalize().into()
}

#[test]
fn reverse_traversal_preserves_signed_borders_water_lighting_and_landmarks() {
    let positions = [
        (-1, -1),
        (0, 0),
        (1, -1),
        (1, 0),
        (2, -2),
        (2, -1),
        (2, 0),
        (2, 1),
        (3, 0),
        (4, 0),
        (4, -1),
    ]
    .map(|(x, z)| ChunkPos { x, z });
    for seed in [64, 9472, u64::MAX, 0] {
        let mut world = World::new(seed);
        let first: BTreeMap<_, _> = positions
            .iter()
            .map(|&p| (p, digest(&mut world, p)))
            .collect();
        let folder = tempfile::tempdir().unwrap();
        let mut host = Realm::open(folder.path(), &(seed as i64).to_string(), None).unwrap();
        let (arrival, _) = host.join([6; 32], "Hiker".into(), 2).unwrap();
        assert_eq!(
            (arrival.seed, arrival.generator),
            (seed, Generator::Millwater)
        );
        let reverse = &mut host.layers.get_mut(&Dimension::Overworld).unwrap().world;
        for p in positions.into_iter().rev() {
            assert_eq!(digest(reverse, p), first[&p], "seed={seed} {p:?}");
        }
        let mut combined = Sha256::new();
        for hash in first.values() {
            combined.update(hash);
        }
        println!("seed {seed}: {:x}", combined.finalize());
        let h = millwater::deck(seed);
        assert_eq!(world.get(42, h, 0), Block::Water);
        assert_eq!(world.get(42, h + 1, 0), Block::Stone);
        assert_eq!(world.get(71, h + 2, 0), Block::Air);
        assert!(world.light_at([72, h + 2, 0], 0) > 0);
    }
}

const A: [u8; 32] = [11; 32];
const B: [u8; 32] = [42; 32];
const OVER: Dimension = Dimension::Overworld;

fn contest(realm: &mut Realm) -> anyhow::Result<[u8; 32]> {
    use rustcraft_survival::life::{Command, mill::Notice};
    let mut before = Vec::new();
    for id in [A, B] {
        before.push((id, realm.explorers[&id].pack.items.clone()));
        realm.input(
            &id,
            crate::Input {
                pitch: -0.51,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
    }
    // Both edges have arrived before the next simulation tick.
    realm.step();
    let mill = realm.layers[&OVER].life.mill.as_ref().unwrap();
    let mut winners = Vec::new();
    for (id, mut items) in before {
        let a = &realm.explorers[&id];
        if mill.last_buyer == Some(a.owner) {
            items.belt[0].as_mut().unwrap().count -= 2;
            assert!(
                items
                    .insert(rustcraft_survival::Stack {
                        id: 297,
                        count: 2,
                        meta: 0
                    })
                    .is_none()
            );
            winners.push(id);
            assert!(matches!(a.trail.notice, Some((Notice::Sold, _))));
        } else {
            assert!(matches!(a.trail.notice, Some((Notice::Empty, _))));
        }
        assert_eq!(items, a.pack.items);
    }
    assert_eq!(winners.len(), 1);
    assert_eq!(mill.stock, 0);
    Ok(winners[0])
}

#[test]
fn one_basket_per_race_and_a_mid_delivery_checkpoint_preserves_the_wharf() -> anyhow::Result<()> {
    use rustcraft_survival::{Stack, life::mill::Status};
    let folder = tempfile::tempdir()?;
    let mut realm = Realm::open(folder.path(), "64", None)?;
    realm
        .layers
        .get_mut(&OVER)
        .unwrap()
        .life
        .rules
        .spawn_monsters = false;
    let y = (millwater::deck(64) + 1) as f32;
    for id in [A, B] {
        realm.join(id, format!("Owner{}", id[0]), 2)?;
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([26.5, y, 0.5]);
        realm.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(Stack {
            id: 124,
            count: 6,
            meta: 0,
        });
    }
    let winner = contest(&mut realm)?;
    let other = if winner == A { B } else { A };
    let inventories = [A, B].map(|id| realm.explorers[&id].pack.items.clone());
    realm.leave(&winner);
    for _ in 0..320 {
        realm.step();
        if realm.layers[&OVER].life.mill.as_ref().unwrap().carrying {
            break;
        }
    }
    let mill = realm.layers[&OVER].life.mill.clone().unwrap();
    assert!(
        mill.carrying && mill.status == Status::Returning,
        "{mill:?}"
    );
    assert!(mill.appointment.is_some() && mill.herd.iter().all(Option::is_some));
    let subjects = mill
        .herd
        .into_iter()
        .chain([mill.trader])
        .flatten()
        .map(|id| {
            let e = realm.layers[&OVER]
                .life
                .entities
                .iter()
                .find(|e| e.id == id)
                .unwrap();
            (id, e.at, e.fleece, e.health)
        })
        .collect::<Vec<_>>();
    println!(
        "Loaded basket on tick {}, appointment {:?}",
        realm.tick, mill.appointment
    );
    let elsewhere = [960.5, 119., -512.5];
    realm
        .online
        .get_mut(&other)
        .unwrap()
        .player
        .relocate(elsewhere);
    for _ in 0..60 {
        realm.step();
    }
    assert!(
        realm.layers[&OVER]
            .world
            .loaded(ChunkPos::at(26, -2))
            .is_none()
    );
    realm.leave(&other);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(folder.path(), "different", None)?;
    let (_, mut view) = realm.join(other, "Returning".into(), 2)?;
    assert!(realm.frame(&other, &mut view)?.explorer.trail.lead);
    realm.join(winner, "Buyer".into(), 2)?;
    assert_eq!(realm.layers[&OVER].life.mill.as_ref(), Some(&mill));
    for (id, at, fleece, health) in subjects {
        let e = realm.layers[&OVER]
            .life
            .entities
            .iter()
            .find(|e| e.id == id)
            .unwrap();
        assert_eq!((e.at, e.fleece, e.health), (at, fleece, health));
    }
    for (id, items) in [A, B].into_iter().zip(inventories) {
        assert_eq!(items, realm.explorers[&id].pack.items);
    }
    realm
        .online
        .get_mut(&other)
        .unwrap()
        .player
        .relocate([26.5, y, 0.5]);
    for _ in 0..200 {
        realm.step();
        if realm.layers[&OVER].life.mill.as_ref().unwrap().stock == 1 {
            break;
        }
    }
    println!("Basket delivered on tick {}", realm.tick);
    contest(&mut realm)?;
    Ok(())
}
