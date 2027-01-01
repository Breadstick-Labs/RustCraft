use super::{Dimension, Realm};
use rustcraft_voxel::{
    Block, ChunkPos, Generator, HEIGHT, WIDTH, World, lighting::ColumnLight, millwater,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
struct ColumnDigest {
    terrain: [u8; 32],
    light: [u8; 32],
}

fn digest(world: &mut World, pos: ChunkPos) -> ColumnDigest {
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
    ColumnDigest {
        terrain: hash.finalize().into(),
        light: Sha256::digest(light.center()).into(),
    }
}

#[test]
fn reverse_traversal_preserves_signed_borders_water_lighting_and_landmarks() {
    let positions = [
        (-1, -1),
        (0, 0),
        (1, -1),
        (1, 0),
        (2, -2),
        (1, -1),
        (2, -1),
        (4, 0),
        (2, 0),
        (2, 1),
        (3, 0),
        (4, 0),
        (4, -1),
    ]
    .map(|(x, z)| ChunkPos { x, z });
    // Keep released state IDs separate from the derived light at each seam.
    // A new layout needs a new generation ID. Sky through cacti (9472) and
    // ice (0) changes the lighting alone, including water below the ice.
    for (seed, expected_terrain, expected_light) in [
        (
            64,
            "cebc704ce12099c27f6aa42f7032c6670d00a90aa8e78fe975331144d401bb64",
            "ea4c98264c720f860a75a9ac8ade1cd079a817e59b99cfcad7c62170f320515b",
        ),
        (
            9472,
            "24f1ad1b04f38c520577f36eeb4748583f5ae82e4a367857d9dbe3944363ffe8",
            "7cca4328b28bd870ca9ab6caf1827884ca3b42ec346834dcb11f95c26bb11d3a",
        ),
        (
            u64::MAX,
            "0aa44eb3ea79fdef0fef7dcf2bd5c5b2aa1792c53afb2ad7a9d8846894f644ab",
            "3e3ede50a41fad671cfbea1d6e731d6afeab5c1f79ccff387f32830f832331f3",
        ),
        (
            0,
            "bfb3b3d61a1df923e5c3283a745cc047ce44f8d8cb0149fbe30ed16412df7073",
            "5586a8fbefdb25255d8070f0d7bdf68f3e735204771bb79ab9e3e9a0e8957235",
        ),
    ] {
        let mut world = World::with_generator(seed, Generator::Millwater);
        let first: BTreeMap<_, _> = positions
            .iter()
            .map(|&p| (p, digest(&mut world, p)))
            .collect();
        let folder = tempfile::tempdir().unwrap();
        let legacy = folder.path().join("millwater.rcvox");
        world.save(&legacy).unwrap();
        let mut host = Realm::open(folder.path(), "", Some(&legacy)).unwrap();
        let (arrival, _) = host.join([6; 32], "Hiker".into(), 2).unwrap();
        assert_eq!(
            (arrival.seed, arrival.generator),
            (seed, Generator::Millwater)
        );
        let reverse = &mut host.layers.get_mut(&Dimension::Overworld).unwrap().world;
        for p in positions.into_iter().rev() {
            assert_eq!(digest(reverse, p), first[&p], "seed={seed} {p:?}");
        }
        let mut terrain = Sha256::new();
        let mut light = Sha256::new();
        for column in first.values() {
            terrain.update(column.terrain);
            light.update(column.light);
        }
        let terrain = hex::encode(terrain.finalize());
        let light = hex::encode(light.finalize());
        assert_eq!(terrain, expected_terrain, "terrain at seed {seed}");
        assert_eq!(light, expected_light, "light at seed {seed}");
        println!("seed {seed} terrain {terrain} light {light}");
        let h = millwater::deck(seed);
        assert_eq!(world.get(42, h, 0), Block::Water);
        assert_eq!(world.get(42, h + 1, 0), Block::Stone);
        assert_eq!(world.get(71, h + 2, 0), Block::Air);
        assert!(world.light_at([72, h + 2, 0], 0) > 0);
    }
}

#[test]
fn new_hosts_and_solo_agree_on_uplands_when_explored_in_reverse() -> anyhow::Result<()> {
    let positions = [
        (-21, -10),
        (-7, 6),
        (-7, 7),
        (-1, -1),
        (0, 0),
        (1, -1),
        (2, -1),
        (4, 0),
        (8, 5),
        (105, 174), // Mason house on the Studio seed.
        (9, 18),
        (41, -3),
    ]
    .map(|(x, z)| ChunkPos { x, z });
    for seed in [15, 64, 9472, u64::MAX, 0, 3905553] {
        for (structures, generator) in [(true, Generator::CURRENT), (false, Generator::WILDERNESS)]
        {
            let mut solo = World::with_generator(seed, generator);
            let first: BTreeMap<_, _> = positions
                .iter()
                .map(|&p| (p, digest(&mut solo, p)))
                .collect();
            let folder = tempfile::tempdir()?;
            let mut host = Realm::open_with_rules(
                folder.path(),
                &(seed as i64).to_string(),
                None,
                Default::default(),
                structures,
            )?;
            let (arrival, _) = host.join([6; 32], "Hiker".into(), 2)?;
            assert_eq!((arrival.seed, arrival.generator), (seed, generator));
            let hosted = &mut host.layers.get_mut(&Dimension::Overworld).unwrap().world;
            if seed == 3905553 {
                assert_eq!(
                    hosted.get(1683, 67, 2797).launch_id() == Block::Stonecutter.launch_id(),
                    structures
                );
            }
            for (x, z) in [(26, -2), (72, 0), (74, 0)] {
                for y in 0..HEIGHT as i32 {
                    assert!(!hosted.get(x, y, z).is_legacy_millwater());
                }
            }
            for pos in positions.into_iter().rev() {
                assert_eq!(
                    digest(hosted, pos),
                    first[&pos],
                    "{generator:?} seed {seed} {pos:?}"
                );
            }
        }
    }
    Ok(())
}

const A: [u8; 32] = [11; 32];
const B: [u8; 32] = [42; 32];
const OVER: Dimension = Dimension::Overworld;

// Use a pre-removal world to exercise the compatibility path, including
// first-time travel across previously unexplored chunks after a restart.
fn legacy_realm(folder: &std::path::Path) -> anyhow::Result<Realm> {
    let path = folder.join("landmarks.rcvox");
    World::with_generator(64, Generator::Landmarks).save(&path)?;
    Realm::open(folder, "64", Some(&path))
}

fn contest(realm: &mut Realm, order: [[u8; 32]; 2]) -> anyhow::Result<[u8; 32]> {
    use rustcraft_survival::life::{Command, trail::Notice};
    let mut before = Vec::new();
    for id in order {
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
            items.belt[0] = items.belt[0].filter(|stack| stack.count != 0);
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
    let mut realm = legacy_realm(folder.path())?;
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
    let winner = contest(&mut realm, [A, B])?;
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
    assert!(mill.carrying);
    assert_eq!(mill.status, Status::Returning);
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
            (id, e.at, e.form, e.health)
        })
        .collect::<Vec<_>>();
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
    assert!(realm.frame(&other, &mut view)?.explorer.trail.has_lead());
    realm.join(winner, "Buyer".into(), 2)?;
    assert_eq!(realm.layers[&OVER].life.mill.as_ref(), Some(&mill));
    for (id, at, form, health) in subjects {
        let e = realm.layers[&OVER]
            .life
            .entities
            .iter()
            .find(|e| e.id == id)
            .unwrap();
        assert_eq!((e.at, e.form, e.health), (at, form, health));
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
    contest(&mut realm, [A, B])?;
    Ok(())
}

#[test]
fn exactly_two_reeds_race_before_and_after_relocating_during_return() -> anyhow::Result<()> {
    use rustcraft_survival::Stack;
    let folder = tempfile::tempdir()?;
    let mut realm = legacy_realm(folder.path())?;
    realm
        .layers
        .get_mut(&OVER)
        .unwrap()
        .life
        .rules
        .spawn_monsters = false;
    let y = millwater::deck(64) + 1;
    for id in [A, B] {
        realm.join(id, format!("Guest{}", id[0]), 2)?;
    }
    let reeds = Some(Stack {
        id: 124,
        count: 2,
        meta: 0,
    });
    for (desk, ids) in [(26, [A, B]), (27, [B, A])] {
        for id in ids {
            let a = realm.explorers.get_mut(&id).unwrap();
            a.pack.items.belt.fill(Some(Stack::one(1)));
            a.pack.items.bag.fill(Some(Stack::one(1)));
            a.pack.items.belt[0] = reeds;
            realm
                .online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([desk as f32 + 0.5, y as f32, 0.5]);
        }
        // A full pack can accept this basket only after both reeds leave
        // the selected slot. Reverse the request order on the second visit.
        contest(&mut realm, ids)?;
        assert_eq!(
            realm.layers[&OVER].life.mill.as_ref().unwrap().counter,
            Some([desk, y, -2])
        );
        realm.step();
        assert!(ids.iter().all(|id| realm.explorers[id].trail.has_lead()));
        if desk == 26 {
            for _ in 0..320 {
                realm.step();
                if realm.layers[&OVER].life.mill.as_ref().unwrap().carrying {
                    break;
                }
            }
            let layer = realm.layers.get_mut(&OVER).unwrap();
            assert!(layer.life.mill.as_ref().unwrap().carrying);
            assert!(layer.world.set(26, y, -2, Block::Air));
            assert!(layer.world.set(27, y, -2, Block::MillCounter));
        }
        let mill = realm.layers[&OVER].life.mill.clone().unwrap();
        let packs = ids.map(|id| realm.explorers[&id].pack.items.clone());
        for id in ids {
            realm.leave(&id);
        }
        realm.checkpoint().write()?;
        drop(realm);
        realm = Realm::open(folder.path(), "alternate", None)?;
        for (id, expected) in ids.into_iter().zip(packs) {
            let (_, mut view) = realm.join(id, format!("Guest{}", id[0]), 2)?;
            let frame = realm.frame(&id, &mut view)?;
            assert!(frame.explorer.trail.has_lead());
            assert_eq!(frame.explorer.pack.items, expected);
        }
        assert_eq!(realm.layers[&OVER].life.mill.as_ref(), Some(&mill));
        if desk == 26 {
            for _ in 0..240 {
                realm.step();
                if realm.layers[&OVER].life.mill.as_ref().unwrap().stock == 1 {
                    break;
                }
            }
            let m = realm.layers[&OVER].life.mill.as_ref().unwrap();
            assert_eq!(
                (m.counter, m.stock, m.carrying),
                (Some([27, y, -2]), 1, false)
            );
        }
    }
    Ok(())
}

fn follow_inlet(realm: &mut Realm, id: [u8; 32]) -> anyhow::Result<()> {
    use rustcraft_survival::life::trail::Stage;
    let start = realm.tick;
    let mut jump = false;
    let mut air = 300;
    for _ in 0..640 {
        let before = realm.online[&id].player.feet[0];
        realm.input(
            &id,
            crate::Input {
                movement: [0, 1],
                yaw: std::f32::consts::FRAC_PI_2,
                jump,
                ..Default::default()
            },
        )?;
        realm.step();
        let x = realm.online[&id].player.feet[0];
        air = air.min(realm.explorers[&id].vitals.air);
        jump = x - before < 0.01 && !(39.0..45.0).contains(&x);
        if x >= 71.3 {
            realm.input(&id, crate::Input::default())?;
            realm.step();
            assert!((1..300).contains(&air));
            assert_eq!(realm.explorers[&id].trail.stage, Stage::Landed);
            println!(
                "Owner {} reached the hall in {} ticks, minimum air {air}",
                id[0],
                realm.tick - start
            );
            return Ok(());
        }
    }
    panic!("stopped at {:?}", realm.online[&id].player.feet)
}

fn use_at(realm: &mut Realm, id: [u8; 32], [x, z]: [i32; 2]) -> anyhow::Result<()> {
    let eye = realm.online[&id].player.eye();
    let dx = x as f32 + 0.5 - eye.x;
    let dz = z as f32 + 0.5 - eye.z;
    let dy = millwater::deck(64) as f32 + 1.5 - eye.y;
    realm.input(
        &id,
        crate::Input {
            yaw: dx.atan2(-dz),
            pitch: dy.atan2(dx.hypot(dz)),
            command: Some(rustcraft_survival::life::Command::Use),
            ..Default::default()
        },
    )?;
    realm.step();
    Ok(())
}

#[test]
fn a_late_traveler_can_choose_the_other_seal_after_two_reconnections() -> anyhow::Result<()> {
    use millwater::{COFFER, COUNTER, SUN, TIDE};
    use rustcraft_survival::{
        Stack,
        life::trail::{Reward, Stage},
    };
    let folder = tempfile::tempdir()?;
    let mut realm = legacy_realm(folder.path())?;
    realm
        .layers
        .get_mut(&OVER)
        .unwrap()
        .life
        .rules
        .spawn_monsters = false;
    realm.join(A, "Hiker".into(), 2)?;
    realm.online.get_mut(&A).unwrap().player.relocate([
        26.5,
        (millwater::deck(64) + 1) as f32,
        0.5,
    ]);
    realm.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(Stack {
        id: 124,
        count: 2,
        meta: 0,
    });
    use_at(&mut realm, A, COUNTER)?;
    follow_inlet(&mut realm, A)?;
    use_at(&mut realm, A, TIDE)?;
    let edit_y = millwater::deck(64) + 8;
    realm
        .layers
        .get_mut(&OVER)
        .unwrap()
        .world
        .set(79, edit_y, 3, Block::BlueWool);
    assert_eq!(
        realm.explorers[&A].trail.stage,
        Stage::Chosen(Reward::Waylamp)
    );
    realm.leave(&A);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(folder.path(), "fresh", None)?;
    let (_, mut a) = realm.join(A, "Returning".into(), 2)?;
    let (_, mut b) = realm.join(B, "Hiker".into(), 2)?;
    realm.step();
    assert_eq!(realm.frame(&B, &mut b)?.explorer.trail.stage, Stage::Clue);
    assert_eq!(
        realm.frame(&A, &mut a)?.explorer.trail.stage,
        Stage::Chosen(Reward::Waylamp)
    );
    use_at(&mut realm, A, COFFER)?;
    let received = realm.frame(&A, &mut a)?.explorer;
    assert_eq!(received.trail.stage, Stage::Claimed(Reward::Waylamp));
    assert_eq!(received.pack.items.belt[1], Some(Stack::one(126)));
    realm.leave(&A);
    follow_inlet(&mut realm, B)?;
    use_at(&mut realm, B, SUN)?;
    realm.leave(&B);
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(folder.path(), "fresh", None)?;
    let (_, mut a) = realm.join(A, "Hiker".into(), 2)?;
    let (_, mut b) = realm.join(B, "Returning".into(), 2)?;
    let world = &mut realm.layers.get_mut(&OVER).unwrap().world;
    assert_eq!(world.generator(), Generator::Landmarks);
    assert_eq!(world.get(79, edit_y, 3), Block::BlueWool);
    let mut old = World::with_generator(64, Generator::Landmarks);
    let boundary = ChunkPos::at(80, 3);
    assert_eq!(digest(world, boundary), digest(&mut old, boundary));
    assert_eq!(
        realm.explorers[&A].pack.items.belt[1],
        Some(Stack::one(126))
    );
    for _ in 0..3 {
        use_at(&mut realm, A, COFFER)?;
        use_at(&mut realm, B, COFFER)?;
    }
    let other = realm.frame(&B, &mut b)?.explorer;
    assert_eq!(other.trail.stage, Stage::Claimed(Reward::Dayglass));
    assert_eq!(
        other.pack.items.belt[0],
        Some(Stack {
            id: 127,
            count: 4,
            meta: 0
        })
    );
    assert_eq!(other.pack.items.belt.iter().flatten().count(), 1);
    use_at(&mut realm, A, SUN)?;
    let home = realm.frame(&A, &mut a)?;
    assert_eq!(home.explorer.pack.items, received.pack.items);
    assert!(home.player.feet[0] < 33.);
    assert_eq!(
        realm.layers[&OVER].life.mill.as_ref().unwrap().last_buyer,
        Some(received.owner)
    );
    Ok(())
}

#[test]
fn two_players_feed_the_pen_once_and_see_the_same_lamb_after_restart() -> anyhow::Result<()> {
    use rustcraft_survival::{
        Stack,
        life::{Body, Command, Creature, Feedback, Station},
    };
    let folder = tempfile::tempdir()?;
    let mut realm = legacy_realm(folder.path())?;
    realm
        .layers
        .get_mut(&OVER)
        .unwrap()
        .life
        .rules
        .spawn_monsters = false;
    let y = (millwater::deck(64) + 1) as f32;
    let feed = crate::Input {
        yaw: std::f32::consts::PI,
        pitch: -0.43,
        command: Some(Command::Use),
        ..Default::default()
    };
    let repeat = crate::Input {
        command: Some(Command::RepeatUse),
        ..feed
    };
    // The two queued commands retain their distinct meanings even if both
    // arrive before the first wildlife step has populated the sheep pen.
    for (id, x) in [(A, 24.5), (B, 27.5)] {
        realm.join(id, format!("Farmer{}", id[0]), 2)?;
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, y, 6.5]);
        realm.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(Stack {
            count: 4,
            ..Stack::one(124)
        });
        for input in [feed, repeat] {
            realm.input(&id, postcard::from_bytes(&postcard::to_allocvec(&input)?)?)?;
        }
    }
    realm.step();
    for id in [A, B] {
        let actor = &realm.explorers[&id];
        assert_eq!(
            actor.interaction.message(realm.layers[&OVER].life.time),
            Some(Feedback::Fed)
        );
    }
    let mut views = BTreeMap::new();
    for tick in 1..=50 {
        if tick == 26 {
            for id in [A, B] {
                realm.leave(&id);
            }
            realm.checkpoint().write()?;
            drop(realm);
            realm = Realm::open(folder.path(), "64", None)?;
            for id in [B, A] {
                let (_, view) = realm.join(id, format!("Farmer{}", id[0]), 2)?;
                views.insert(id, view);
            }
        }
        if matches!(tick, 4 | 8 | 26) {
            for id in [A, B] {
                realm.input(&id, repeat)?;
            }
        }
        realm.step();
        if tick == 26 {
            for (id, view) in &mut views {
                let f = realm.frame(id, view)?;
                let packet: crate::Frame = postcard::from_bytes(&postcard::to_allocvec(&f)?)?;
                assert_eq!(packet.courting.len(), 2);
                assert!(packet.courting.windows(2).all(|pair| pair[0] < pair[1]));
                for ready in packet.courting {
                    assert!(packet.entities.iter().any(
                        |e| e.id == ready && matches!(e.body, Body::Creature(Creature::Sheep))
                    ));
                }
            }
        }
        let life = &realm.layers[&OVER].life;
        assert_eq!(
            life.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Young(Creature::Sheep)))
                .count(),
            usize::from(tick == 50)
        );
        for id in [A, B] {
            let a = &realm.explorers[&id];
            assert_eq!(a.pack.items.belt[0].unwrap().count, 3);
            assert_eq!(a.journal.used[&124], 1);
            assert!(matches!(a.station, Station::Closed));
        }
    }
    let mut seen = Vec::new();
    for (id, mut view) in views {
        let frame = realm.frame(&id, &mut view)?;
        let frame: crate::Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
        assert_eq!(
            frame.interaction.message(frame.simulation_clock),
            Some(Feedback::Born)
        );
        assert!(frame.courting.is_empty());
        seen.push(
            frame
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Young(Creature::Sheep)))
                .unwrap()
                .id,
        );
    }
    assert_eq!(seen[0], seen[1]);
    assert_eq!(realm.layers[&OVER].life.mill.as_ref().unwrap().stock, 1);
    Ok(())
}
