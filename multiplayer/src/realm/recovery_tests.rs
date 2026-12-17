//! Exercise the negotiated village frame with independent QUIC and WebSocket
//! identities. The host is the only participant that can credit a rescue.
use super::*;
use crate::{
    Request, SCENE_PROTOCOL, VILLAGE_PROTOCOL, Welcome,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use ed25519_dalek::SigningKey;
use futures_util::{SinkExt, StreamExt};
use rustcraft_survival::{
    Stack,
    life::{
        Body, Creature,
        villagers::{Origin, Outfit, Profession},
    },
};
use rustcraft_voxel::Block;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

async fn exchange(web: &mut browser::Browser, input: Input) -> Result<Frame> {
    let request = Request { input, chat: None };
    web.send(Message::Binary(postcard::to_allocvec(&request)?.into()))
        .await?;
    let bytes = web
        .next()
        .await
        .context("missing village frame")??
        .into_data();
    let (tuple, tail) = postcard::take_from_bytes(&bytes)?;
    assert!(tail.is_empty());
    Frame::with_village(tuple).context("Invalid village view")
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
    let mut req = format!("ws://{}", host.web_address.unwrap()).into_client_request()?;
    req.headers_mut()
        .insert("Origin", "https://rustcraft.breadsticklabs.com".parse()?);
    let (socket, _) = connect_async(req).await?;
    let key = SigningKey::from_bytes(&[44; 32]);
    let (web, welcome) =
        browser::authenticate_version(socket, &key, "Bystander", "", VILLAGE_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    Ok((host, native, web))
}

#[tokio::test]
async fn village_recovery_crosses_transports_and_restarts_without_sharing_the_discount()
-> Result<()> {
    assert_eq!(
        crate::previous_protocol(VILLAGE_PROTOCOL),
        Some(SCENE_PROTOCOL)
    );
    let dir = tempfile::tempdir()?;
    // This peer negotiates a historical extension on a compatible save.
    let course = dir.path().join("uplands.rcvox");
    World::with_generator(64, rustcraft_voxel::Generator::Uplands).save(&course)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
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
            patient.fleece = outfit.code();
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
    let base: Frame = postcard::from_bytes(&postcard::to_allocvec(&rival)?)?;
    assert!(base.village.patients.is_empty());
    assert_eq!(
        base.entities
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
    assert!(peer.village.patient(id).unwrap().remaining < left);
    // Advance the full loaded countdown through the public world step.
    host.with_realm(|realm| {
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        for _ in 0..left {
            layer.life.tick(&mut layer.world, &[feet]);
        }
    })
    .await;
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
