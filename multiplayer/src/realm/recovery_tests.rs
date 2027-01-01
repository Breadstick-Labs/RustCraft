//! Exercise the village rescue with independent QUIC and WebSocket
//! identities. The host is the only participant that can credit a rescue.
use super::*;
use crate::{
    Request,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{
    Stack,
    life::{
        Body, CageView, Creature, SpawnSpec,
        villagers::{Origin, Outfit, Profession},
    },
};
use rustcraft_voxel::Block;

async fn exchange(web: &mut browser::Browser, input: Input) -> Result<Frame> {
    browser::exchange(web, Request { input, chat: None }).await
}

async fn clients(
    config: Config,
    path: &std::path::Path,
) -> Result<(RunningHost, Client, browser::Browser)> {
    let host = RunningHost::start_with_web(
        config,
        Default::default(),
        true,
        Default::default(),
        Some("127.0.0.1:0".parse()?),
    )
    .await?;
    let (native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Healer", path).await?;
    let web = horse_tests::join(&host, 44, "Bystander").await?;
    Ok((host, native, web))
}

#[tokio::test]
async fn village_recovery_crosses_transports_and_restarts_without_sharing_the_discount()
-> Result<()> {
    let dir = tempfile::tempdir()?;
    let course = dir.path().join("uplands.rcvox");
    World::with_generator(64, rustcraft_voxel::Generator::Uplands).save(&course)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        seed: "64".into(),
        folder: dir.path().join("hospital"),
        import: Some(course),
        capacity: 3,
        code: String::new(),
        name: "Clinic".into(),
        lan: false,
    };
    let (host, mut native, mut web) = clients(config.clone(), dir.path()).await?;
    let outfit = Outfit {
        origin: Origin::Desert,
        profession: Profession::Librarian,
    };
    let feet = [0.5, 116., 0.5];
    let id = host
        .with_realm(|realm| {
            for (id, user) in &mut realm.online {
                user.relocate(if user.name == "Healer" {
                    feet
                } else {
                    [0.5, 116., 1.5]
                });
                let hand = &mut realm.explorers.get_mut(id).unwrap().pack.items;
                *hand = Default::default();
                hand.belt[0] = Some(Stack::one(322));
                hand.belt[1] = Some(Stack {
                    meta: 16392,
                    ..Stack::one(373)
                });
            }
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            let (w, l) = (&mut layer.world, &mut layer.life);
            for x in -3..=3 {
                for z in -4..=3 {
                    w.set(x, 115, z, Block::Stone);
                    for y in 116..=120 {
                        w.set(x, y, z, Block::Air);
                    }
                }
            }
            for (x, z) in [(0, -3), (-1, -2), (1, -2), (0, -1)] {
                for y in 116..=if z == -1 { 116 } else { 118 } {
                    w.set(x, y, z, Block::Stone);
                }
            }
            l.rules.spawn_animals = false;
            l.rules.spawn_monsters = false;
            l.set_world_time(14500);
            l.entity([0.5, 116., -1.5], Body::Creature(Creature::Zombie), 20);
            let patient = l.entities.last_mut().unwrap();
            patient.form = rustcraft_survival::life::Form::Infected(outfit);
            patient.id
        })
        .await;
    assert_eq!(
        host.console("give Healer 383:27 64").await?,
        "Gave 64 of item 383:27"
    );
    let cast = Input {
        slot: 1,
        pitch: -0.18,
        command: Some(Command::Use),
        ..Default::default()
    };
    let thrown = native.exchange(cast).await?;
    assert!(thrown.explorer.pack.items.belt[1].is_none());
    let mut weak = false;
    for _ in 0..15 {
        let f = exchange(&mut web, Input::default()).await?;
        if f.village.patient(id).unwrap().weak {
            weak = true;
            break;
        }
    }
    assert!(weak);
    let feed = Input {
        slot: 0,
        pitch: -0.18,
        command: Some(Command::Use),
        ..Default::default()
    };
    let paid = native.exchange(feed).await?;
    assert!(paid.explorer.pack.items.belt[0].is_none());
    let first = paid.village.patient(id).unwrap().remaining;
    assert!((3600..=6000).contains(&first));
    let rival = exchange(&mut web, feed).await?;
    assert_eq!(rival.explorer.pack.items.belt[0], Some(Stack::one(322)));
    assert!(rival.village.patient(id).unwrap().remaining < first);
    let received = Frame::from_scene(rival.decode_scene()?).unwrap();
    assert_eq!(received.village, rival.village);
    for row in [(u64::MAX, 666, 0), (id, 666, 0)] {
        let mut forged = rival.decode_scene()?;
        forged.frame.village.equipment = vec![row];
        assert!(forged.frame.village.valid());
        assert!(Frame::from_scene(forged).is_none());
    }
    assert_eq!(
        received
            .entities
            .iter()
            .find(|e| e.id == id)
            .unwrap()
            .zombie_villager(),
        Some(outfit)
    );
    drop((native, web));
    host.shutdown().await?;
    let (host, mut native, mut web) = clients(config, dir.path()).await?;
    let hand = Input {
        slot: 2,
        ..Default::default()
    };
    let after = native.exchange(hand).await?;
    assert_eq!(
        after.explorer.pack.items.belt[2],
        Some(Stack {
            id: 383,
            meta: 27,
            count: 64
        })
    );
    let left = after.village.patient(id).unwrap().remaining;
    assert!((1..first).contains(&left));
    let peer = exchange(&mut web, Input::default()).await?;
    let mut remaining = peer.village.patient(id).unwrap().remaining;
    assert!(remaining < left);
    // Run the entire countdown through the public world step. Give both
    // clients regular turns, even on a debug build where several thousand
    // ticks in one critical section can outlast the connection deadline.
    loop {
        let steps = remaining.min(256);
        host.with_realm(|realm| {
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            for _ in 0..steps {
                layer.life.tick(&mut layer.world, &[feet]);
            }
        })
        .await;
        if steps == remaining {
            break;
        }
        let healer = native.exchange(hand).await?;
        let witness = exchange(&mut web, Input::default()).await?;
        let Some(patient) = witness.village.patient(id) else {
            break;
        };
        let intermediate = healer.village.patient(id).unwrap().remaining;
        assert!(intermediate < remaining && patient.remaining < intermediate);
        assert_eq!(witness.explorer.pack.items.belt[0], Some(Stack::one(322)));
        remaining = patient.remaining;
    }
    let recovered = native.exchange(Input::default()).await?;
    let peer = exchange(&mut web, Input::default()).await?;
    for f in [&recovered, &peer] {
        assert!(f.village.patient(id).is_none());
        assert!(f.village.dizzy.contains(&id));
        assert!(
            f.entities
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .villager()
                .is_some()
        );
    }
    assert!(recovered.village.grateful.contains(&id));
    assert!(!peer.village.grateful.contains(&id));
    // One legal space remains. The existing stack is topped up, no other
    // metadata is overwritten, and a full inventory accepts nothing.
    host.with_realm(|realm| {
        let (player, _) = realm
            .online
            .iter()
            .find(|(_, p)| p.name == "Healer")
            .unwrap();
        let inventory = &mut realm.explorers.get_mut(player).unwrap().pack.items;
        let other = Some(Stack {
            count: 64,
            meta: 54,
            ..Stack::one(383)
        });
        inventory.belt.fill(other);
        inventory.bag.fill(other);
        inventory.belt[2] = Some(Stack {
            count: 63,
            meta: 27,
            ..Stack::one(383)
        });
    })
    .await;
    assert_eq!(
        host.console("give Healer 383:27 64").await?,
        "Gave 1 of item 383:27"
    );
    assert_eq!(
        host.console("give Healer 383:27").await?,
        "Gave 0 of item 383:27"
    );
    let inventory = native.exchange(Input::default()).await?.explorer.pack.items;
    assert_eq!(inventory.belt[2].unwrap().count, 64);
    assert_eq!(inventory.belt[2].unwrap().meta, 27);
    assert_eq!(inventory.bag[0].unwrap().meta, 54);
    drop(web);
    host.shutdown().await
}

#[tokio::test]
async fn both_transports_follow_same_block_cage_changes_and_a_host_restart() -> Result<()> {
    let eggs = [
        (132, Creature::Armadillo),
        (133, Creature::Ocelot),
        (134, Creature::PolarBear),
        (142, Creature::Piglin),
        (143, Creature::PiglinBrute),
        (144, Creature::Hoglin),
        (145, Creature::Zoglin),
        (146, Creature::WitherSkeleton),
        (147, Creature::Strider),
        (148, Creature::Husk),
        (149, Creature::Stray),
        (150, Creature::Bogged),
        (151, Creature::Parched),
        (152, Creature::Frostbite),
        (153, Creature::Drowned),
        (154, Creature::Phantom),
        (155, Creature::Pillager),
        (156, Creature::Vindicator),
        (157, Creature::Evoker),
        (158, Creature::Ravager),
        (159, Creature::Witch),
        (160, Creature::Vex),
        (161, Creature::Breeze),
        (162, Creature::CopperGolem),
        (163, Creature::IronGolem),
        (164, Creature::Creaking),
        (165, Creature::SulfurCube),
        (166, Creature::Allay),
        (167, Creature::Sniffer),
        (168, Creature::Warden),
        (169, Creature::Endermite),
        (170, Creature::Shulker),
        (171, Creature::Frog),
        (172, Creature::Frog),
        (173, Creature::Turtle),
        (174, Creature::Axolotl),
        (175, Creature::Dolphin),
        (176, Creature::Nautilus),
        (177, Creature::ZombieNautilus),
        (178, Creature::Guardian),
        (179, Creature::ElderGuardian),
        (180, Creature::Donkey),
        (181, Creature::Mule),
        (182, Creature::Llama),
        (183, Creature::TraderLlama),
        (184, Creature::WanderingTrader),
        (185, Creature::Camel),
        (186, Creature::CamelHusk),
        (187, Creature::SkeletonHorse),
        (188, Creature::ZombieHorse),
        (189, Creature::HappyGhast),
        (190, Creature::Wither),
        (192, Creature::LanternMoth),
    ];
    for batch in eggs.chunks(9) {
        assigned_cage_batch(batch, false).await?;
    }
    Ok(())
}

#[tokio::test]
async fn both_transports_follow_a_retargeted_ominous_trial_and_late_join() -> Result<()> {
    assigned_cage_batch(
        &[
            (51, Creature::Skeleton),
            (168, Creature::Warden),
            (51, Creature::Skeleton),
        ],
        true,
    )
    .await
}

async fn assigned_cage_batch(eggs: &[(u64, Creature)], trial: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let course = dir.path().join("field.rcvox");
    World::with_generator(64, rustcraft_voxel::Generator::Uplands).save(&course)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        seed: "64".into(),
        folder: dir.path().join("field"),
        import: Some(course),
        capacity: 3,
        code: String::new(),
        name: "Field".into(),
        lan: false,
    };
    let cage = [0, 116, -2];
    let (host, mut native, mut web) = clients(config.clone(), dir.path()).await?;
    host.with_realm(|realm| {
        for (id, user) in &mut realm.online {
            user.relocate(if user.name == "Healer" {
                [0.5, 116., 0.5]
            } else {
                [2.5, 116., 0.5]
            });
            let hand = &mut realm.explorers.get_mut(id).unwrap().pack.items;
            *hand = Default::default();
            for (slot, (meta, _)) in eggs.iter().copied().enumerate() {
                hand.belt[slot] = Some(Stack {
                    meta,
                    ..Stack::one(383)
                });
            }
        }
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = false;
        for x in -3..=4 {
            for z in -4..=3 {
                layer.world.set(x, 115, z, Block::Grass);
                for y in 116..=120 {
                    layer.world.set(x, y, z, Block::Air);
                }
            }
        }
        layer.world.set(
            cage[0],
            cage[1],
            cage[2],
            if trial {
                Block::TrialSpawner.trial_pose(true, 0)
            } else {
                Block::EmptySpawner
            },
        );
    })
    .await;
    for (slot, (meta, species)) in eggs.iter().copied().enumerate() {
        let action = Input {
            slot: slot as u8,
            pitch: -0.5,
            command: Some(Command::Use),
            ..Default::default()
        };
        let first = native.exchange(action).await?;
        assert!(first.explorer.pack.items.belt[slot].is_none());
        let peer = exchange(&mut web, Input::default()).await?;
        let occupant = if meta == 172 {
            SpawnSpec::Young(species)
        } else {
            SpawnSpec::Adult(species)
        };
        let expected = CageView {
            cell: cage,
            occupant,
        };
        host.with_realm(|r| {
            let w = &r.layers[&Dimension::Overworld].world;
            let expected = if trial {
                Block::EmptySpawner.trial_pose(true, 1)
            } else {
                Block::EmptySpawner
            };
            assert_eq!(w.edited_block(cage), Some(expected));
        })
        .await;
        for f in [&first, &peer] {
            assert_eq!(f.cages, [expected], "egg {meta}");
            assert_eq!(Frame::from_scene(f.decode_scene()?).unwrap().cages, f.cages);
        }
        for rows in [
            vec![CageView {
                cell: [0, i32::MAX, 0],
                occupant,
            }],
            vec![expected, expected],
            vec![CageView {
                cell: cage,
                occupant: SpawnSpec::Young(Creature::Cow),
            }],
            vec![expected; CageView::LIMIT + 1],
        ] {
            let mut forged = peer.decode_scene()?;
            forged.frame.cages = rows;
            assert!(Frame::from_scene(forged).is_none());
        }
    }
    let moth = if eggs.last().unwrap().1 == Creature::LanternMoth {
        host.with_realm(|r| {
            r.layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .life
                .rules
                .spawn_animals = true;
        })
        .await;
        assert_eq!(
            host.console("give Healer 383:192").await?,
            "Gave 1 of item 383:192"
        );
        let granted = native.exchange(Input::default()).await?;
        assert_eq!(
            granted.explorer.pack.items.belt[0],
            Stack::checked(383, 192, 1)
        );
        let born = native
            .exchange(Input {
                yaw: -std::f32::consts::FRAC_PI_2,
                pitch: -0.6,
                command: Some(Command::Use),
                ..Default::default()
            })
            .await?;
        let moth = |e: &rustcraft_survival::life::ActorView| {
            matches!(e.body, Body::Creature(Creature::LanternMoth))
        };
        assert!(born.explorer.pack.items.belt[0].is_none());
        let id = born
            .entities
            .iter()
            .find(|e| moth(e))
            .expect("moth hatched")
            .id;
        let remote = exchange(&mut web, Input::default()).await?;
        assert!(remote.entities.iter().any(|e| e.id == id && moth(e)));
        assert_eq!(remote.cages, born.cages);
        Some(id)
    } else {
        None
    };
    drop((native, web));
    host.shutdown().await?;
    let (host, mut native, mut web) = clients(config, dir.path()).await?;
    for frame in [
        native.exchange(Input::default()).await?,
        exchange(&mut web, Input::default()).await?,
    ] {
        let last = eggs.last().unwrap();
        let occupant = if last.0 == 172 {
            SpawnSpec::Young(last.1)
        } else {
            SpawnSpec::Adult(last.1)
        };
        assert_eq!(
            frame.cages,
            [CageView {
                cell: cage,
                occupant
            }]
        );
        if let Some(id) = moth {
            assert!(
                frame
                    .entities
                    .iter()
                    .any(|e| e.id == id && matches!(e.body, Body::Creature(Creature::LanternMoth)))
            );
        }
    }
    drop((native, web));
    host.shutdown().await
}

#[tokio::test]
async fn summoned_dragon_and_cage_cross_both_transports_and_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let course = dir.path().join("field.rcvox");
    World::with_generator(64, rustcraft_voxel::Generator::Uplands).save(&course)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        seed: "64".into(),
        folder: dir.path().join("field"),
        import: Some(course),
        capacity: 3,
        code: String::new(),
        name: "Field".into(),
        lan: false,
    };
    let cage = [0, 116, -2];
    let (host, mut native, mut web) = clients(config.clone(), dir.path()).await?;
    host.with_realm(|realm| {
        for (id, user) in &mut realm.online {
            user.relocate(if user.name == "Healer" {
                [0.5, 116., 0.5]
            } else {
                [2.5, 116., 0.5]
            });
            let hand = &mut realm.explorers.get_mut(id).unwrap().pack.items;
            *hand = Default::default();
            hand.belt[0] = Some(Stack {
                meta: 191,
                count: 2,
                ..Stack::one(383)
            });
        }
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = true;
        for x in -3..=4 {
            for z in -4..=3 {
                layer.world.set(x, 115, z, Block::Grass);
                for y in 116..=120 {
                    layer.world.set(x, y, z, Block::Air);
                }
            }
        }
        layer
            .world
            .set(cage[0], cage[1], cage[2], Block::EmptySpawner);
    })
    .await;
    let first = native
        .exchange(Input {
            pitch: -0.5,
            command: Some(Command::Use),
            ..Default::default()
        })
        .await?;
    assert_eq!(
        first.cages,
        [CageView {
            cell: cage,
            occupant: SpawnSpec::Dragon
        }]
    );
    assert!(first.encounter.summons.is_empty());
    assert_eq!(first.explorer.pack.items.belt[0].unwrap().count, 1);
    // The other player occupies the first landing cell. Aim at the
    // opposite side for a clear shot without moving either observer.
    let blocked = native
        .exchange(Input {
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: -0.6,
            command: Some(Command::Use),
            ..Default::default()
        })
        .await?;
    assert!(blocked.encounter.summons.is_empty());
    assert_eq!(blocked.explorer.pack.items.belt[0].unwrap().count, 1);
    let after = native
        .exchange(Input {
            yaw: -std::f32::consts::FRAC_PI_2,
            pitch: -0.6,
            command: Some(Command::Use),
            ..Default::default()
        })
        .await?;
    let check = |frame: &Frame| -> Result<()> {
        assert!(frame.encounter.dragon.is_none());
        assert_eq!(
            frame.cages,
            [CageView {
                cell: cage,
                occupant: SpawnSpec::Dragon
            }]
        );
        assert!(!frame.encounter.summons.is_empty());
        assert_eq!(frame.encounter.summons[0].health, 200);
        let scene = Frame::from_scene(frame.decode_scene()?).unwrap();
        assert_eq!(
            scene.cages,
            [CageView {
                cell: cage,
                occupant: SpawnSpec::Dragon
            }]
        );
        assert_eq!(scene.encounter.summons.len(), frame.encounter.summons.len());
        Ok(())
    };
    assert!(after.explorer.pack.items.belt[0].is_none());
    check(&after)?;
    check(&exchange(&mut web, Input::default()).await?)?;
    drop((native, web));
    host.shutdown().await?;
    let (host, mut native, mut web) = clients(config, dir.path()).await?;
    for frame in [
        native.exchange(Input::default()).await?,
        exchange(&mut web, Input::default()).await?,
    ] {
        check(&frame)?;
    }
    drop((native, web));
    host.shutdown().await
}
