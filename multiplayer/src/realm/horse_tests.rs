//! Exercise a real QUIC rider and a late-joining WebSocket observer. A
//! shapes-only client must still receive exactly its negotiated frame.
use super::*;
use crate::{
    EQUESTRIAN_PROTOCOL, Request, SHAPE_PROTOCOL, Welcome,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use ed25519_dalek::SigningKey;
use futures_util::{SinkExt, StreamExt};
use rustcraft_survival::{
    Slot, Stack,
    life::{Body, Creature, Ride},
};
use rustcraft_voxel::Block;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

const FEET: [f32; 3] = [0.5, 116., 2.5];
const MOUNT: [f32; 3] = [0.5, 116., -0.5];

pub(super) async fn join(
    host: &RunningHost,
    key: u8,
    name: &str,
    version: u32,
) -> Result<browser::Browser> {
    let mut req = format!("ws://{}", host.web_address.unwrap()).into_client_request()?;
    req.headers_mut()
        .insert("Origin", "https://rustcraft.breadsticklabs.com".parse()?);
    let (socket, _) = connect_async(req).await?;
    let (web, greeting) = browser::authenticate_version(
        socket,
        &SigningKey::from_bytes(&[key; 32]),
        name,
        "",
        version,
    )
    .await?;
    assert!(matches!(greeting, Welcome::Ready(_)));
    Ok(web)
}

async fn exchange(web: &mut browser::Browser, input: Input, horses: bool) -> Result<Frame> {
    web.send(Message::Binary(
        postcard::to_allocvec(&Request { input, chat: None })?.into(),
    ))
    .await?;
    let bytes = web
        .next()
        .await
        .context("missing horse frame")??
        .into_data();
    if horses {
        Frame::with_horses(postcard::from_bytes(&bytes)?).context("invalid horse scene")
    } else {
        let (tuple, tail) = postcard::take_from_bytes(&bytes)?;
        assert!(tail.is_empty());
        Frame::with_emeralds(tuple).context("invalid older scene")
    }
}

fn use_slot(slot: u8) -> Input {
    Input {
        command: Some(Command::Use),
        slot,
        pitch: -0.28,
        ..Default::default()
    }
}

// Raise a tame horse with public actions. Compress the wait for trust by
// running the ordinary server simulation without transport delays here.
fn yard(realm: &mut Realm) -> u64 {
    let (&key, p) = realm.online.iter_mut().next().unwrap();
    p.relocate(FEET);
    let actor = realm.explorers.get_mut(&key).unwrap();
    actor.reset_fall();
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    let (w, l) = (&mut layer.world, &mut layer.life);
    l.rules.spawn_monsters = false;
    for x in -4..=4 {
        for z in -26..=5 {
            w.set(x, 115, z, Block::Stone);
            for y in 116..=123 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    let mut aim = Aim {
        feet: FEET,
        direction: [0., -0.28, -0.96],
        hit: Some(([0, 115, -1], [0, 116, -1])),
        slot: 0,
        can_place: true,
    };
    actor.pack.items.belt[0] = Some(Stack {
        meta: 100,
        ..Stack::one(383)
    });
    l.act(w, actor, aim, false, Some(Command::Use));
    let id = l.entities.last().unwrap().id;
    l.rules.spawn_animals = false;
    aim.hit = None;
    actor.pack.items.belt[0] = Some(Stack {
        count: 10,
        ..Stack::one(322)
    });
    for _ in 0..10 {
        l.act(w, actor, aim, false, Some(Command::Use));
    }
    assert!(actor.pack.items.belt[0].is_none());
    aim.feet = l
        .act(w, actor, aim, false, Some(Command::Use))
        .teleport
        .unwrap();
    for _ in 0..2200 {
        l.tick(w, &[aim.feet]);
        aim.feet = l.act(w, actor, aim, false, None).teleport.unwrap();
        if l.horse_view(aim.feet, &l.visible(aim.feet), actor, [])
            .animal(id)
            .unwrap()
            .tame
        {
            break;
        }
    }
    assert!(
        l.horse_view(aim.feet, &l.visible(aim.feet), actor, [])
            .animal(id)
            .unwrap()
            .tame
    );
    l.depart(actor, aim.feet);
    l.entities.iter_mut().find(|e| e.id == id).unwrap().at = MOUNT;
    actor.pack.items.belt[0] = Some(Stack::one(329));
    actor.pack.items.belt[1] = Some(Stack {
        meta: 0x244b38,
        ..Stack::one(512)
    });
    id
}

// Armor requires the newer inventory, while a completed gold nugget is
// available on older clients. Re-check the shared furnace on each command.
async fn reclaim_gold(
    host: &RunningHost,
    guest: &mut browser::Browser,
    old: &mut browser::Browser,
) -> Result<()> {
    let feet = [3.5, 116., 1.5];
    host.with_realm(|realm| {
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        layer
            .life
            .change(&mut layer.world, [3, 117, 0], Block::Furnace);
        for p in realm.online.values_mut() {
            p.relocate(feet);
        }
    })
    .await;
    assert!(host.console("give Older 418 1").await.is_err());
    host.console("give Guest 418 1").await?;
    host.console("give Guest 263 1").await?;
    let input = |c| Input {
        command: Some(c),
        ..Default::default()
    };
    for (peer, current) in [(&mut *guest, true), (&mut *old, false)] {
        let opened = exchange(peer, input(Command::Use), current).await?;
        assert!(opened.furnace.is_some());
    }
    for slot in [0, 1] {
        exchange(guest, input(Command::QuickMove(Slot::Belt(slot))), true).await?;
    }
    let denied = exchange(old, input(Command::QuickMove(Slot::SmeltInput)), false).await?;
    assert_eq!(denied.furnace.unwrap().input, Some(Stack::one(418)));
    assert_eq!(denied.explorer.pack.items.belt[0], None);
    host.with_realm(|realm| {
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        for _ in 0..200 {
            layer.life.tick(&mut layer.world, &[feet]);
        }
    })
    .await;
    let got = exchange(old, input(Command::QuickMove(Slot::SmeltResult)), false).await?;
    assert_eq!(got.furnace.unwrap().output, None);
    assert_eq!(got.explorer.pack.items.belt[0], Some(Stack::one(371)));
    let duplicate = exchange(guest, input(Command::QuickMove(Slot::SmeltResult)), true).await?;
    assert_eq!(duplicate.explorer.pack.items.belt[0], None);
    Ok(())
}

#[tokio::test]
async fn rider_guest_and_previous_client_share_one_horse_without_sharing_controls() -> Result<()> {
    assert_eq!(
        crate::previous_protocol(EQUESTRIAN_PROTOCOL),
        Some(SHAPE_PROTOCOL)
    );
    let root = tempfile::tempdir()?;
    // Exercise historical admission on the last world revision that all
    // three clients understand. Fresh villages also require the new saw.
    let map = root.path().join("pasture.rcvox");
    World::with_generator(79, rustcraft_voxel::Generator::EmeraldHighlands).save(&map)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        seed: "79".into(),
        folder: root.path().join("pasture"),
        import: Some(map),
        capacity: 4,
        code: String::new(),
        name: "Pasture".into(),
        lan: false,
    };
    let start = |config| {
        RunningHost::start_with_web(
            config,
            Default::default(),
            true,
            Default::default(),
            Some("127.0.0.1:0".parse().unwrap()),
        )
    };
    let host = start(config.clone()).await?;
    let (mut rider, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Rider",
        root.path(),
    )
    .await?;
    let id = host.with_realm(yard).await;
    for slot in [0, 1, 2] {
        let f = rider.exchange(use_slot(slot)).await?;
        assert!(
            f.explorer.pack.items.belt[slot as usize].is_none(),
            "hand {slot}"
        );
        if slot == 2 {
            assert!(matches!(f.explorer.mount,Some(Ride::Horse(i)) if i==id));
        }
    }
    let mut guest = join(&host, 33, "Guest", EQUESTRIAN_PROTOCOL).await?;
    let mut old = join(&host, 34, "Older", SHAPE_PROTOCOL).await?;
    host.with_realm(|realm| {
        for (id, p) in &mut realm.online {
            if p.name != "Rider" {
                p.relocate(FEET);
                realm.explorers.get_mut(id).unwrap().reset_fall();
            }
        }
    })
    .await;
    let f = exchange(&mut guest, use_slot(0), true).await?;
    assert!(f.explorer.mount.is_none());
    let seen = f.horses.animal(id).unwrap();
    assert!(seen.tame);
    assert_eq!(seen.tack.saddle, Some(Stack::one(329)));
    assert_eq!(seen.tack.armor.unwrap().meta, 0x244b38);
    assert_eq!(f.peers[seen.rider.unwrap() as usize - 1].name, "Rider");
    let hidden = exchange(&mut old, use_slot(0), false).await?;
    assert!(hidden.explorer.mount.is_none());
    assert!(hidden.entities.iter().all(|e| !matches!(
        e.body,
        Body::Creature(Creature::Horse) | Body::Young(Creature::Horse)
    )));
    for _ in 0..6 {
        rider
            .exchange(Input {
                movement: [0, 1],
                ..Default::default()
            })
            .await?;
    }
    let f = rider.exchange(Input::default()).await?;
    assert!(f.player.feet[2] < MOUNT[2] - 1.);
    let spot = f.entities.iter().find(|e| e.id == id).unwrap().at;
    let g = exchange(&mut guest, Input::default(), true).await?;
    assert_eq!(g.entities.iter().find(|e| e.id == id).unwrap().at, spot);
    let exit = rider
        .exchange(Input {
            descend: true,
            ..Default::default()
        })
        .await?;
    assert!(exit.explorer.mount.is_none());
    assert_eq!(exit.player.feet[1], 116.);
    host.with_realm(|r| {
        let p = r.online.values_mut().find(|p| p.name == "Rider").unwrap();
        p.relocate([spot[0], 116., spot[2] + 3.]);
    })
    .await;
    assert!(
        matches!(rider.exchange(use_slot(0)).await?.explorer.mount,Some(Ride::Horse(i)) if i==id)
    );
    drop(rider);
    for _ in 0..50 {
        if exchange(&mut guest, Input::default(), true)
            .await?
            .horses
            .animal(id)
            .unwrap()
            .rider
            .is_none()
        {
            break;
        }
    }
    assert!(
        exchange(&mut guest, Input::default(), true)
            .await?
            .horses
            .animal(id)
            .unwrap()
            .rider
            .is_none()
    );
    reclaim_gold(&host, &mut guest, &mut old).await?;
    drop(guest);
    drop(old);
    host.shutdown().await?;
    let host = start(Config {
        import: None,
        ..config
    })
    .await?;
    let (mut rider, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Rider",
        root.path(),
    )
    .await?;
    let f = rider.exchange(Input::default()).await?;
    assert!(f.explorer.mount.is_none());
    assert_eq!(f.horses.animal(id).unwrap().tack, seen.tack);
    drop(rider);
    host.shutdown().await
}
