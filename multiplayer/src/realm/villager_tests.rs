//! Real QUIC and WebSocket peers must see the same public role, spend the
//! same stock and keep their purchases after leaving and rejoining.
use super::*;
use crate::{
    Request, Welcome,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use ed25519_dalek::SigningKey;
use rustcraft_survival::{
    Stack,
    life::{Body, Creature, Entity, villagers::Profession},
};
use rustcraft_voxel::Block;

fn worker(frame: &Frame) -> &Entity {
    frame
        .entities
        .iter()
        .find(|e| {
            e.villager()
                .is_some_and(|v| v.profession == Profession::Farmer)
        })
        .expect("farmer at the counter")
}

async fn connect(
    host: &RunningHost,
    folder: &std::path::Path,
) -> Result<(Client, browser::Browser)> {
    let (c, _) =
        Client::connect(Target::direct(host.address, String::new()), "Buyer", folder).await?;
    let (web, welcome) = browser::join(
        &format!("ws://{}", host.web_address.unwrap()),
        &SigningKey::from_bytes(&[19; 32]),
        "Visitor",
        "",
    )
    .await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    Ok((c, web))
}

async fn open(cfg: Config) -> Result<RunningHost> {
    RunningHost::start_with_web(
        cfg,
        Default::default(),
        true,
        Default::default(),
        Some("127.0.0.1:0".parse()?),
    )
    .await
}

async fn browser_frame(web: &mut browser::Browser, buy: bool) -> Result<Frame> {
    browser::exchange(
        web,
        Request {
            input: Input {
                command: buy.then_some(Command::Use),
                pitch: -0.22,
                ..Default::default()
            },
            chat: None,
        },
    )
    .await
}

#[tokio::test]
async fn villager_stock_is_shared_on_both_transports_and_survives_a_host_restart() -> Result<()> {
    market(388).await?;
    market(371).await
}

async fn market(currency: u16) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let import = dir.path().join("uplands.rcvox");
    if currency == 371 {
        World::with_generator(64, rustcraft_voxel::Generator::Uplands).save(&import)?;
    }
    let cfg = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        seed: "64".into(),
        folder: dir.path().join("market"),
        import: (currency == 371).then_some(import),
        capacity: 2,
        code: String::new(),
        name: "Market".into(),
        lan: false,
    };
    let host = open(cfg.clone()).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let coins = |count| {
        Some(Stack {
            count,
            ..Stack::one(currency)
        })
    };
    let goods = |count| {
        Some(Stack {
            count,
            ..Stack::one(297)
        })
    };
    host.with_realm(|realm| {
        for (id, user) in &mut realm.online {
            user.relocate(if user.name == "Visitor" {
                [0.5, 116., 1.5]
            } else {
                [0.5, 116., 0.5]
            });
            let pack = &mut realm.explorers.get_mut(id).unwrap().pack.items;
            *pack = Default::default();
            pack.belt[0] = coins(8);
        }
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        for x in -3..=5 {
            for z in -4..=3 {
                layer.world.set(x, 115, z, Block::Stone);
                for y in 116..=120 {
                    layer.world.set(x, y, z, Block::Air);
                }
            }
        }
        layer
            .world
            .set(1, 116, -2, Block::from_launch_id(86).unwrap());
        layer
            .world
            .set(1, 117, -2, Block::from_launch_id(58).unwrap());
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = false;
        layer.life.set_world_time(2500);
        layer
            .life
            .entity([0.5, 116., -1.5], Body::Creature(Creature::Villager), 20);
    })
    .await;
    let frame = buyer.exchange(Input::default()).await?;
    let farmer = worker(&frame);
    let peer = browser_frame(&mut visitor, false).await?;
    assert_eq!(
        (worker(&peer).id, worker(&peer).fleece),
        (farmer.id, farmer.fleece)
    );
    let buy = Input {
        command: Some(Command::Use),
        pitch: -0.22,
        ..Default::default()
    };
    for n in 1..=6 {
        let buyer_view = buyer.exchange(buy).await?;
        assert!(!worker(&buyer_view).sold_out());
        let peer_view = browser_frame(&mut visitor, true).await?;
        assert_eq!(worker(&peer_view).sold_out(), n == 6);
        for f in [&buyer_view, &peer_view] {
            assert_eq!(f.explorer.pack.items.belt[0], coins(8 - n));
            assert_eq!(f.explorer.pack.items.belt[1], goods(6 * n));
        }
    }
    let denied = buyer.exchange(buy).await?;
    assert!(worker(&denied).sold_out());
    assert_eq!(denied.explorer.pack.items.belt[0], coins(2));
    drop((buyer, visitor));
    host.shutdown().await?;
    let host = open(cfg).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let native = buyer.exchange(buy).await?;
    let web = browser_frame(&mut visitor, true).await?;
    for f in [native, web] {
        assert_eq!(f.explorer.journey.home_emeralds, currency == 388);
        assert_eq!(worker(&f).id, farmer.id);
        assert_eq!(worker(&f).villager(), farmer.villager());
        assert!(worker(&f).sold_out());
        assert_eq!(f.explorer.pack.items.belt[0], coins(2));
        assert_eq!(f.explorer.pack.items.belt[1], goods(36));
    }
    host.console("time set 5600").await?;
    let mut fresh = false;
    for _ in 0..30 {
        if !worker(&buyer.exchange(Input::default()).await?).sold_out() {
            fresh = true;
            break;
        }
    }
    assert!(fresh);
    let purchase = browser_frame(&mut visitor, true).await?;
    assert_eq!(purchase.explorer.pack.items.belt[0], coins(1));
    assert_eq!(purchase.explorer.pack.items.belt[1], goods(42));
    drop((buyer, visitor));
    host.shutdown().await
}
