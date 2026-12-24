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

fn merchant_counter(realm: &mut Realm) -> u64 {
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    for x in -3..=3 {
        for z in -4..=3 {
            layer.world.set(x, 115, z, Block::Stone);
            for y in 116..=120 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    // The window is above the counter. Nobody can push the seller
    // out of range between the final two requests.
    for p in [
        [0, 116, -3],
        [-1, 116, -2],
        [1, 116, -2],
        [0, 116, -1],
        [0, 118, -2],
    ] {
        layer.world.set(p[0], p[1], p[2], Block::Stone);
    }
    let life = &mut layer.life;
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.set_world_time(2500);
    life.entity(
        [0.5, 116., -1.5],
        Body::Creature(Creature::WanderingTrader),
        20,
    );
    let e = life.entities.last().unwrap();

    let id = e.id;
    for user in realm.online.values_mut() {
        user.relocate(if user.name == "Visitor" {
            [0.5, 116., 1.5]
        } else {
            [0.5, 116., 0.5]
        });
    }
    id
}

fn visitors(folder: &std::path::Path) -> Config {
    Config {
        bind: ([127, 0, 0, 1], 0).into(),
        advertised: None,
        directory: None,
        seed: "64".into(),
        folder: folder.join("visitors"),
        import: None,
        capacity: 2,
        code: String::new(),
        name: "Visitors".into(),
        lan: false,
    }
}

#[tokio::test]
async fn travellers_share_one_board_and_keep_the_last_sale_across_a_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let cfg = visitors(dir.path());
    let host = open(cfg.clone()).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let (id, slot, offer) = host
        .with_realm(|realm| {
            let id = merchant_counter(realm);
            let life = &realm.layers[&Dimension::Overworld].life;
            let e = life.entities.iter().find(|e| e.id == id).unwrap();
            let view = life.village_view(e.at, 0, std::slice::from_ref(e));
            let (slot, offer) = (4..=8)
                .map(|s| (s, view.trader_offer(e, s).unwrap()))
                .min_by_key(|(_, o)| o.stock)
                .unwrap();
            for id in realm.online.keys() {
                let pack = &mut realm.explorers.get_mut(id).unwrap().pack.items;
                *pack = Default::default();
                pack.belt[slot] = Some(Stack {
                    count: 64,
                    ..offer.cost
                });
            }
            (e.id, slot, offer)
        })
        .await;
    let look = Input {
        slot: slot as u8,
        pitch: -0.22,
        ..Default::default()
    };
    let buy = Input {
        command: Some(Command::Use),
        ..look
    };
    let request = |input| Request { input, chat: None };
    let check = |frame: &Frame, sales: u8, closed: bool| {
        let e = frame.entities.iter().find(|e| e.id == id).unwrap();
        let quote = frame.village.trader_offer(e, slot).unwrap();
        assert_eq!(quote.sold_out, closed);
        assert_eq!(quote.goods, offer.goods);
        assert_eq!(quote.cost, offer.cost);
        let items = &frame.explorer.pack.items;
        assert_eq!(
            items.belt[slot].unwrap().count,
            64 - sales * offer.cost.count
        );
        let gained: u16 = items
            .belt
            .iter()
            .chain(&items.bag)
            .flatten()
            .filter(|s| s.id == quote.goods.id && s.meta == quote.goods.meta)
            .map(|s| u16::from(s.count))
            .sum();
        assert_eq!(gained, u16::from(sales) * u16::from(offer.goods.count));
    };
    let native = buyer.exchange(look).await?;
    let web = browser::exchange(&mut visitor, request(look)).await?;
    check(&native, 0, false);
    check(&web, 0, false);
    assert_eq!(native.village.traders, web.village.traders);
    for defect in 0..3 {
        let mut scene = native.decode_scene()?;
        let rows = &mut scene.frame.village.traders;
        match defect {
            0 => rows[0].id = u64::MAX,
            1 => rows[0].sold_out = 512,
            _ => rows.push(rows[0]),
        }
        assert!(Frame::from_scene(scene).is_none());
    }
    let mut paid = [0u8; 2];
    for sale in 1..=offer.stock {
        let peer = usize::from(sale % 2 == 0);
        let frame = if peer == 0 {
            buyer.exchange(buy).await?
        } else {
            browser::exchange(&mut visitor, request(buy)).await?
        };
        paid[peer] += 1;
        check(&frame, paid[peer], sale == offer.stock);
    }
    check(&buyer.exchange(buy).await?, paid[0], true);
    check(
        &browser::exchange(&mut visitor, request(buy)).await?,
        paid[1],
        true,
    );
    drop((buyer, visitor));
    host.shutdown().await?;
    let host = open(cfg).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    check(&buyer.exchange(buy).await?, paid[0], true);
    check(
        &browser::exchange(&mut visitor, request(buy)).await?,
        paid[1],
        true,
    );
    drop((buyer, visitor));
    host.shutdown().await
}

#[tokio::test]
async fn a_named_wanderer_survives_both_transports_and_a_restart() -> Result<()> {
    use rustcraft_survival::{Slot, life::Station, stonecutting, workshop};
    let dir = tempfile::tempdir()?;
    let cfg = visitors(dir.path());
    let host = open(cfg.clone()).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let id = host
        .with_realm(|realm| {
            let id = merchant_counter(realm);
            let block = [1, 116, 0];
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            layer.world.set(block[0], block[1], block[2], Block::Anvil);
            for (key, user) in &realm.online {
                let a = realm.explorers.get_mut(key).unwrap();
                a.pack.items = Default::default();
                if user.name == "Buyer" {
                    a.gear.levels = 2;
                    a.pack.items.belt[1] = Some(Stack::one(421));
                }
            }
            id
        })
        .await;
    let look = Input {
        pitch: -0.22,
        ..Default::default()
    };
    let command = |c| Input {
        command: Some(c),
        ..look
    };
    let name = "雲の旅人";
    let open_anvil = buyer
        .exchange(Input {
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: -0.81,
            ..command(Command::Use)
        })
        .await?;
    assert_eq!(
        open_anvil.explorer.station,
        Station::Workshop([1, 116, 0], workshop::Kind::Anvil)
    );
    let preview = buyer
        .exchange(command(Command::QuickMove(Slot::Belt(1))))
        .await?;
    let take = preview
        .explorer
        .tag_offer(name)
        .unwrap()
        .command(stonecutting::Target::Slot(Slot::Belt(0)));
    let item = buyer.exchange(command(take)).await?;
    let tag = item.explorer.pack.items.belt[0].unwrap();
    assert_eq!(item.explorer.books.tag_name(tag), Some(name));
    assert_eq!(item.explorer.gear.levels, 1);
    let other = browser_frame(&mut visitor, false).await?;
    assert!(other.explorer.books.tag_name(tag).is_none());
    assert!(other.village.name_for(id).is_none());
    let repeat = buyer.exchange(command(take)).await?;
    assert_eq!(repeat.explorer.gear.levels, 1);
    buyer.exchange(command(Command::Close)).await?;
    let named = buyer.exchange(command(Command::Use)).await?;
    assert_eq!(named.village.name_for(id), Some(name));
    assert!(named.explorer.pack.items.belt[0].is_none());
    assert!(named.explorer.books.tag_name(tag).is_none());
    assert_eq!(
        browser_frame(&mut visitor, false).await?.village.names,
        named.village.names
    );
    for defect in 0..5 {
        let mut scene = named.decode_scene()?;
        let view = &mut scene.frame.village.names;
        match defect {
            0 => view[0].0 = u64::MAX,
            1 => view[0].1 = "hidden\ntext".into(),
            2 => view.push(view[0].clone()),
            3 => {
                scene
                    .frame
                    .entities
                    .iter_mut()
                    .find(|e| e.id == id)
                    .unwrap()
                    .health = 0
            }
            _ => {
                scene
                    .frame
                    .entities
                    .iter_mut()
                    .find(|e| e.id == id)
                    .unwrap()
                    .body = Body::Drop(Stack::one(1))
            }
        }
        assert!(Frame::from_scene(scene).is_none());
    }
    drop((buyer, visitor));
    host.shutdown().await?;
    let host = open(cfg).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let after = buyer.exchange(look).await?;
    assert_eq!(after.village.name_for(id), Some(name));
    assert_eq!(after.explorer.gear.levels, 1);
    assert!(after.explorer.pack.items.belt[0].is_none());
    assert_eq!(
        browser_frame(&mut visitor, false).await?.village.names,
        after.village.names
    );
    drop((buyer, visitor));
    host.shutdown().await
}

#[tokio::test]
async fn allay_reference_item_can_change_hands_across_clients_and_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let cfg = visitors(dir.path());
    let host = open(cfg.clone()).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let wool = Stack {
        id: 35,
        meta: 6,
        count: 3,
    };
    let one = Stack { count: 1, ..wool };
    let id = host
        .with_realm(|realm| {
            let id = merchant_counter(realm);
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            for [x, y, z] in [[0, 116, -2], [-1, 117, -2], [1, 117, -2], [0, 117, -3]] {
                layer.world.set(x, y, z, Block::Stone);
            }
            let actor = layer.life.entities.iter_mut().find(|e| e.id == id).unwrap();
            actor.at[1] = 117.;
            actor.body = Body::Creature(Creature::Allay);
            for (key, user) in &realm.online {
                let a = realm.explorers.get_mut(key).unwrap();
                a.pack.items = Default::default();
                if user.name == "Buyer" {
                    a.pack.items.belt[0] = Some(wool);
                }
            }
            id
        })
        .await;
    let gift = Input {
        pitch: -0.12,
        command: Some(Command::Use),
        ..Default::default()
    };
    let look = Input {
        command: None,
        ..gift
    };
    // The flying target can move by more than its half width between
    // presses. Reacquire from each player's last frame, including on rejoin.
    let aim = |view: Frame| {
        let [x, y, z] = view.entities.iter().find(|e| e.id == id).unwrap().at;
        let eye = view.player.eye();
        let (dx, dz) = (x - eye.x, z - eye.z);
        Input {
            yaw: dx.atan2(-dz),
            pitch: (y + 0.3 - eye.y).atan2(dx.hypot(dz)),
            ..gift
        }
    };
    let send = aim(buyer.exchange(look).await?);
    let native = buyer.exchange(send).await?;
    let web = browser::exchange(
        &mut visitor,
        Request {
            input: look,
            chat: None,
        },
    )
    .await?;
    assert_eq!(
        native.explorer.pack.items.belt[0],
        Some(Stack { count: 2, ..wool })
    );
    assert_eq!(web.explorer.pack.items.belt[0], None);
    assert_eq!(native.village.allay_item(id), Some(one));
    assert_eq!(native.village.allay_items, web.village.allay_items);
    for defect in 0..9 {
        let mut scene = web.decode_scene()?;
        let items = &mut scene.frame.village.allay_items;
        let e = scene
            .frame
            .entities
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap();
        match defect {
            0 => items[0].0 = u64::MAX,
            1 => items[0].1 = wool,
            2 => items.push(items[0]),
            3 => e.health = 0,
            4 => e.body = Body::Drop(one),
            5 => e.fleece &= !1,
            6 => e.fleece |= 128,
            7 => items.clear(),
            _ => {
                items.clear();
                e.fleece = 2;
            }
        }
        assert!(Frame::from_scene(scene).is_none(), "{defect}");
    }
    drop((buyer, visitor));
    host.shutdown().await?;
    let host = open(cfg).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    assert_eq!(
        buyer.exchange(look).await?.village.allay_item(id),
        Some(one)
    );
    let take = aim(browser_frame(&mut visitor, false).await?);
    let back = browser::exchange(
        &mut visitor,
        Request {
            input: take,
            chat: None,
        },
    )
    .await?;
    assert_eq!(back.explorer.pack.items.belt[0], Some(one));
    assert!(back.village.allay_item(id).is_none());
    let native = buyer.exchange(look).await?;
    assert_eq!(
        native.explorer.pack.items.belt[0],
        Some(Stack { count: 2, ..wool })
    );
    assert!(native.village.allay_item(id).is_none());
    drop((buyer, visitor));
    host.shutdown().await
}
