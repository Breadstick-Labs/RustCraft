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
    life::{ActorView, Body, Creature, villagers::Profession},
};
use rustcraft_voxel::Block;

fn worker(frame: &Frame) -> &ActorView {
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
        (worker(&peer).id, worker(&peer).form),
        (farmer.id, farmer.form)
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

fn market_window(realm: &mut Realm) {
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
    for user in realm.online.values_mut() {
        user.relocate(if user.name == "Visitor" {
            [0.5, 116., 1.5]
        } else {
            [0.5, 116., 0.5]
        });
    }
}

fn merchant_counter(realm: &mut Realm, kind: Creature) -> u64 {
    market_window(realm);
    let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.entity([0.5, 116., -1.5], Body::Creature(kind), 20);
    life.entities.last().unwrap().id
}

// Let the scheduler create the party, links and visitor clocks together.
// Keep the two escorts beside the window and out of the buyers' sight line.
fn escorted_counter(realm: &mut Realm) -> u64 {
    use rustcraft_voxel::Column;
    let mut world = World::new(7);
    for x in -2..=1 {
        for z in -1..=0 {
            world.install(ChunkPos { x, z }, Column::empty_for(world.generator()));
        }
    }
    for x in -24..=24 {
        for z in -10..=10 {
            world.set(x, 115, z, Block::Stone);
        }
    }
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    let life = &mut layer.life;
    life.rules.spawn_animals = true;
    life.rules.spawn_monsters = false;
    life.time = 11_807_999;
    life.tick(&mut world, &[[0.5, 116., 0.5]]);
    let mut trader = None;
    let mut sides = [-2, 2].into_iter();
    for e in &mut life.entities {
        match e.body {
            Body::Creature(Creature::WanderingTrader) => {
                trader = Some(e.id);
                e.at = [0.5, 116., -1.5];
            }
            Body::Creature(Creature::TraderLlama) => {
                let x = sides.next().unwrap();
                e.at = [x as f32 + 0.5, 116., -1.5];
            }
            _ => {}
        }
    }
    assert!(sides.next().is_none());
    market_window(realm);
    let world = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
    for x in [-2, 2] {
        for (dx, dz) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
            world.set(x + dx, 116, -2 + dz, Block::Stone);
        }
        world.set(x, 118, -2, Block::Stone);
    }
    trader.unwrap()
}

fn check_escorts(frame: &Frame) {
    let trader = frame.village.traders[0].id;
    let [x, y, z] = frame.entities.iter().find(|e| e.id == trader).unwrap().at;
    let llamas = frame
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Creature::TraderLlama)));
    assert_eq!(llamas.count(), 2);
    assert_eq!(frame.leads.len(), 2);
    assert_ne!(frame.leads[0].from, frame.leads[1].from);
    for link in &frame.leads {
        assert!(!link.local && !link.knot);
        assert_eq!(link.to, [x, y + 1.05, z]);
    }
}

fn visitors(folder: &std::path::Path) -> Config {
    Config {
        bind: ([127, 0, 0, 1], 0).into(),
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
async fn browsing_is_exclusive_and_relative_to_each_travellers_view() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let host = open(visitors(dir.path())).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let offer = host
        .with_realm(|realm| {
            let id = escorted_counter(realm);
            let life = &realm.layers[&Dimension::Overworld].life;
            let e = life.entities.iter().find(|e| e.id == id).unwrap();
            let view = life.village_view(e.at, 0, &life.visible(e.at));
            let offer = view.trader_offer(e, 0).unwrap();
            for id in realm.online.keys() {
                let pack = &mut realm.explorers.get_mut(id).unwrap().pack.items;
                *pack = Default::default();
                pack.belt[0] = Some(offer.cost);
            }
            offer
        })
        .await;
    let open = Input {
        pitch: -0.22,
        slot: 1,
        command: Some(Command::Use),
        ..Default::default()
    };
    let buy = Input { slot: 0, ..open };
    let request = |input| Request { input, chat: None };
    let check = |frame: &Frame, customer: Option<bool>, payment: Stack| {
        check_escorts(frame);
        assert_eq!(frame.village.traders[0].browsing, customer);
        assert_eq!(frame.explorer.pack.items.belt[0], Some(payment));
    };
    check(&buyer.exchange(open).await?, Some(true), offer.cost);
    // Both visitors remain in range while the first one studies the board.
    // An open session must pause all three clocks, even without packets.
    host.with_realm(|realm| {
        let clocks = |r: &Realm| {
            serde_json::to_value(&r.layers[&Dimension::Overworld].life).unwrap()
                ["families"]["visitors"].clone()
        };
        let initial = clocks(realm);
        assert_eq!(initial.as_object().unwrap().len(), 3);
        for _ in 0..120 {
            realm.step();
        }
        assert_eq!(clocks(realm), initial);
    })
    .await;
    check(
        &browser::exchange(&mut visitor, request(open)).await?,
        Some(false),
        offer.cost,
    );
    check(
        &browser::exchange(&mut visitor, request(buy)).await?,
        Some(false),
        offer.cost,
    );
    check(
        &buyer
            .exchange(Input {
                command: None,
                ..buy
            })
            .await?,
        Some(true),
        offer.cost,
    );
    check(&buyer.exchange(open).await?, None, offer.cost);
    check(
        &browser::exchange(&mut visitor, request(open)).await?,
        Some(true),
        offer.cost,
    );
    check(&buyer.exchange(buy).await?, Some(false), offer.cost);
    check(
        &browser::exchange(&mut visitor, request(buy)).await?,
        Some(true),
        offer.goods,
    );
    drop(visitor);
    for _ in 0..32 {
        let frame = buyer
            .exchange(Input {
                command: None,
                ..open
            })
            .await?;
        if frame.village.traders[0].browsing.is_none() {
            check(&buyer.exchange(open).await?, Some(true), offer.cost);
            drop(buyer);
            return host.shutdown().await;
        }
    }
    panic!("disconnected browser retained the counter")
}

#[tokio::test]
async fn travellers_share_one_board_and_keep_the_last_sale_across_a_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let cfg = visitors(dir.path());
    let host = open(cfg.clone()).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let (id, slot, offer) = host
        .with_realm(|realm| {
            let id = escorted_counter(realm);
            let life = &realm.layers[&Dimension::Overworld].life;
            let e = life.entities.iter().find(|e| e.id == id).unwrap();
            let view = life.village_view(e.at, 0, &life.visible(e.at));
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
        check_escorts(frame);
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
    // Skip the rest of the visit, preserving the sold-out stock. Advance
    // the two final ticks under the host lock so network delay cannot race expiry.
    host.with_realm(|realm| {
        let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
        let mut data = serde_json::to_value(&*life).unwrap();
        let party = data["families"]["visitors"].as_object_mut().unwrap();
        assert_eq!(party.len(), 3);
        for (actor, timer) in party {
            *timer = if actor == &id.to_string() { 2 } else { 1 }.into();
        }
        *life = serde_json::from_value(data).unwrap();
        realm.step();
        let life = &realm.layers[&Dimension::Overworld].life;
        assert!(life.entities.iter().any(|e| e.id == id));
        assert!(
            !life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Creature::TraderLlama)))
        );
        assert!(
            !life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(s) if s.id == 420))
        );
        realm.step();
    })
    .await;
    for (frame, sales) in [
        buyer.exchange(buy).await?,
        browser::exchange(&mut visitor, request(buy)).await?,
    ]
    .into_iter()
    .zip(paid)
    {
        assert_eq!(
            frame.explorer.pack.items.belt[slot].unwrap().count,
            64 - sales * offer.cost.count
        );
        assert!(frame.village.traders.is_empty());
        assert!(frame.leads.is_empty());
        let pack = &frame.explorer.pack.items;
        assert!(
            !pack
                .belt
                .iter()
                .chain(&pack.bag)
                .flatten()
                .any(|s| s.id == 420)
        );
        assert!(
            !frame
                .entities
                .iter()
                .any(|e| e.id == id || matches!(e.body, Body::Drop(s) if s.id == 420))
        );
    }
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
            let id = merchant_counter(realm, Creature::WanderingTrader);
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
            let id = merchant_counter(realm, Creature::WanderingTrader);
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
            5 => e.set_allay(Default::default()),
            6 => e.form = rustcraft_survival::life::Form::Captain,
            7 => items.clear(),
            _ => {
                items.clear();
                e.set_allay(rustcraft_survival::life::AllayPose {
                    delivering: true,
                    ..Default::default()
                });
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

#[tokio::test]
async fn dedicated_posts_share_stock_and_keep_enchantments_on_both_transports() -> Result<()> {
    for (post, item) in [(Block::Grindstone, 267), (Block::Lectern, 403)] {
        let dir = tempfile::tempdir()?;
        let cfg = visitors(dir.path());
        let host = open(cfg.clone()).await?;
        let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
        let id = host
            .with_realm(|realm| {
                let id = merchant_counter(realm, Creature::Villager);
                let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
                layer.world.set(1, 116, -2, post);
                layer.life.rules.advance_time = false;
                for (key, user) in &realm.online {
                    let items = &mut realm.explorers.get_mut(key).unwrap().pack.items;
                    *items = Default::default();
                    items.belt[0] = Some(Stack {
                        count: 64,
                        ..Stack::one(388)
                    });
                    if item == 403 && user.name == "Buyer" {
                        items.bag[0] = Some(Stack::one(340));
                    }
                }
                id
            })
            .await;
        let quote = |f: &Frame| {
            let e = f.entities.iter().find(|e| e.id == id).unwrap();
            f.village.market_offer(e, 0, Some(Stack::one(388))).unwrap()
        };
        let native = buyer.exchange(Input::default()).await?;
        let web = browser_frame(&mut visitor, false).await?;
        let deal = quote(&native);
        assert_eq!(deal.goods.id, item);
        assert_ne!(deal.goods.spells().0, 0);
        assert_eq!(deal, quote(&web));
        let mut invalid = native.decode_scene()?;
        invalid.frame.village.farmers[0] =
            serde_json::from_value(serde_json::json!({"id":id,"level":1,"sold_out":4_096}))?;
        assert!(Frame::from_scene(invalid).is_none());
        let buy = Input {
            command: Some(Command::Use),
            pitch: -0.22,
            ..Default::default()
        };
        let check = |frame: &Frame, n: u8, closed: bool, premium: u8| {
            let current = quote(frame);
            assert_eq!(current.sold_out, closed);
            assert_eq!(current.goods, deal.goods);
            assert_eq!(
                current.cost,
                Stack {
                    count: deal.cost.count + premium,
                    ..deal.cost
                }
            );
            let items = &frame.explorer.pack.items;
            assert_eq!(
                items.belt[0].unwrap().count,
                64 - n * deal.cost.count - premium
            );
            assert_eq!(
                items
                    .belt
                    .iter()
                    .chain(&items.bag)
                    .flatten()
                    .filter(|&&s| s == deal.goods)
                    .count(),
                usize::from(n)
            );
            assert!(items.bag[0].is_none());
        };
        check(&buyer.exchange(buy).await?, 1, false, 0);
        let sword = item == 267;
        // The second reader has no plain book. The two smith customers take all three swords.
        check(
            &browser_frame(&mut visitor, true).await?,
            u8::from(sword),
            false,
            0,
        );
        check(&buyer.exchange(buy).await?, 1 + u8::from(sword), sword, 0);
        check(
            &browser_frame(&mut visitor, true).await?,
            u8::from(sword),
            sword,
            0,
        );
        drop((buyer, visitor));
        host.shutdown().await?;
        let host = open(cfg).await?;
        let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
        check(&buyer.exchange(buy).await?, 1 + u8::from(sword), sword, 0);
        check(
            &browser_frame(&mut visitor, true).await?,
            u8::from(sword),
            sword,
            0,
        );
        if sword {
            host.console("time set 5600").await?;
            for _ in 0..30 {
                if !quote(&buyer.exchange(Input::default()).await?).sold_out {
                    break;
                }
            }
            // Full demand on the three original swords raises just the next
            // sword from seven to eleven. Neither customer has three buys.
            assert_eq!(deal.cost.count, 7);
            check(&browser_frame(&mut visitor, true).await?, 2, false, 4);
        }
        drop((buyer, visitor));
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn cleric_promotion_keeps_previous_stock_and_the_same_quote_for_both_customers() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let cfg = visitors(dir.path());
    let host = open(cfg.clone()).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let id = host
        .with_realm(|realm| {
            let id = merchant_counter(realm, Creature::Villager);
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            layer.world.set(1, 116, -2, Block::BrewingStand);
            layer.life.rules.advance_time = false;
            for (key, user) in &realm.online {
                let items = &mut realm.explorers.get_mut(key).unwrap().pack.items;
                *items = Default::default();
                if user.name == "Buyer" {
                    items.belt[0] = Some(Stack {
                        count: 32,
                        ..Stack::one(367)
                    });
                } else {
                    items.belt[..2].fill(Some(Stack::one(388)));
                }
            }
            id
        })
        .await;
    let quote = |f: &Frame, slot| {
        let e = f.entities.iter().find(|e| e.id == id).unwrap();
        f.village
            .market_offer(e, slot, Some(Stack::one(388)))
            .unwrap()
    };
    assert_eq!(
        quote(&buyer.exchange(Input::default()).await?, 0).goods.id,
        331
    );
    // Reopen the original two-counter shop, one lot of flesh from promotion.
    host.with_realm(|realm| {
        let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
        let mut saved = serde_json::to_value(&*life).unwrap();
        let c = &mut saved["careers"][id.to_string()];
        c["experience"] = 8.into();
        c["traded"] = true.into();
        c["produce"] = serde_json::json!([15, 12]);
        *life = serde_json::from_value(saved).unwrap();
    })
    .await;
    let web = browser_frame(&mut visitor, true).await?;
    let old = quote(&web, 0);
    assert!(old.sold_out);
    assert_eq!(old.goods.id, 331);
    assert_eq!(quote(&web, 8), old);
    assert_eq!(
        web.explorer.pack.items.belt[..2],
        [Some(Stack::one(388)); 2]
    );
    let buy = Input {
        command: Some(Command::Use),
        pitch: -0.22,
        ..Default::default()
    };
    let promoted = buyer.exchange(buy).await?;
    assert_eq!(promoted.explorer.pack.items.belt[0], Some(Stack::one(388)));
    let lapis = quote(&promoted, 1);
    assert_eq!(lapis.goods, Stack::one(775));
    assert!(!lapis.sold_out);
    let check = |f: &Frame| {
        assert_eq!(quote(f, 0), old);
        assert_eq!(quote(f, 8), old);
        assert_eq!(quote(f, 1), lapis);
        let e = f.entities.iter().find(|e| e.id == id).unwrap();
        assert!(
            f.village
                .market_offer(e, 0, Some(Stack::one(367)))
                .unwrap()
                .sold_out
        );
    };
    check(&promoted);
    check(&browser_frame(&mut visitor, false).await?);
    let paid = browser::exchange(
        &mut visitor,
        Request {
            input: Input { slot: 1, ..buy },
            chat: None,
        },
    )
    .await?;
    check(&paid);
    assert_eq!(
        paid.explorer.pack.items.belt[..2],
        [Some(Stack::one(388)), Some(lapis.goods)]
    );
    drop((buyer, visitor));
    host.shutdown().await?;
    let host = open(cfg).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let again = buyer.exchange(buy).await?;
    check(&again);
    assert_eq!(again.explorer.pack.items.belt[0], Some(Stack::one(388)));
    let web = browser_frame(&mut visitor, true).await?;
    check(&web);
    assert_eq!(
        web.explorer.pack.items.belt[..2],
        paid.explorer.pack.items.belt[..2]
    );
    drop((buyer, visitor));
    host.shutdown().await?;
    Ok(())
}

#[tokio::test]
async fn both_clients_see_the_last_enchanted_piece_leave_the_master_market() -> Result<()> {
    for (post, item, tag, rows, index) in [
        (Block::BlastFurnaceEast, 311, "armorer", 18, 17),
        (Block::SmithingTable, 278, "toolsmith", 16, 15),
        (Block::FletchingTable, 261, "fletcher", 12, 8),
    ] {
        let dir = tempfile::tempdir()?;
        let host = open(visitors(dir.path())).await?;
        let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
        let id = host
            .with_realm(|realm| {
                let id = merchant_counter(realm, Creature::Villager);
                let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
                layer.world.set(1, 116, -2, post);
                layer.life.rules.advance_time = false;
                id
            })
            .await;
        buyer.exchange(Input::default()).await?;
        host.with_realm(|realm| {
            let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
            let mut saved = serde_json::to_value(&*life).unwrap();
            let c = &mut saved["careers"][id.to_string()];
            c["experience"] = 250.into();
            c["traded"] = true.into();
            let mut used = vec![0; rows];
            used[index] = 2;
            c["produce"] = serde_json::json!({(tag):used});
            *life = serde_json::from_value(saved).unwrap();
        })
        .await;
        let quote = |f: &Frame| {
            let e = f.entities.iter().find(|e| e.id == id).unwrap();
            (0..9)
                .find_map(|s| {
                    let q = f.village.market_offer(e, s, Some(Stack::one(388)))?;
                    (q.goods.id == item && q.stock == 3).then_some((s, q))
                })
                .unwrap()
        };
        let (slot, deal) = quote(&buyer.exchange(Input::default()).await?);
        assert_eq!(
            quote(&browser_frame(&mut visitor, false).await?),
            (slot, deal)
        );
        assert!(!deal.sold_out && deal.goods.spells().0 != 0);
        host.with_realm(|realm| {
            for key in realm.online.keys() {
                let items = &mut realm.explorers.get_mut(key).unwrap().pack.items;
                *items = Default::default();
                items.belt[slot] = Some(deal.cost);
            }
        })
        .await;
        let input = Input {
            command: Some(Command::Use),
            pitch: -0.22,
            slot: slot as u8,
            ..Default::default()
        };
        let native = buyer.exchange(input).await?;
        let web = browser::exchange(&mut visitor, Request { input, chat: None }).await?;
        let mut closed = deal;
        closed.sold_out = true;
        assert_eq!(quote(&native), (slot, closed));
        assert_eq!(quote(&web), (slot, closed));
        assert!(native.explorer.pack.items.belt.contains(&Some(deal.goods)));
        assert_eq!(web.explorer.pack.items.belt[slot], Some(deal.cost));
        if item == 311 {
            let mut bad = native.decode_scene()?;
            bad.frame.village.farmers[0] =
                serde_json::from_value(serde_json::json!({"id":id,"level":5,"sold_out":1024}))?;
            assert!(Frame::from_scene(bad).is_none());
        }
        drop((buyer, visitor));
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn cartographer_unlocks_the_same_local_banners_for_two_customers() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let cfg = visitors(dir.path());
    let host = open(cfg.clone()).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    let id = host
        .with_realm(|realm| {
            let id = merchant_counter(realm, Creature::Villager);
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            layer.world.set(1, 116, -2, Block::CartographyTable);
            layer.life.rules.advance_time = false;
            for key in realm.online.keys() {
                let items = &mut realm.explorers.get_mut(key).unwrap().pack.items;
                *items = Default::default();
                items.belt[0] = Some(Stack::one(345));
                items.belt[1] = Some(Stack {
                    count: 2,
                    ..Stack::one(388)
                });
            }
            id
        })
        .await;
    buyer.exchange(Input::default()).await?;
    host.with_realm(|realm| {
        let life = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().life;
        let mut save = serde_json::to_value(&*life).unwrap();
        let c = &mut save["careers"][id.to_string()];
        c["traded"] = true.into();
        c["experience"] = 130.into();
        c["produce"]["cartographer"] = serde_json::json!([0, 12, 0, 11, 0, 0]);
        *life = serde_json::from_value(save).unwrap();
    })
    .await;
    let sale = |f: &Frame, slot| {
        let e = f.entities.iter().find(|e| e.id == id).unwrap();
        f.village.market_offer(e, slot, Some(Stack::one(388)))
    };
    let before = browser_frame(&mut visitor, false).await?;
    let map = sale(&before, 0).unwrap();
    assert_eq!(map.goods, Stack::one(358));
    assert!(map.sold_out);
    assert!(sale(&before, 1).is_none());
    let buy = Input {
        command: Some(Command::Use),
        pitch: -0.22,
        ..Default::default()
    };
    let promoted = buyer.exchange(buy).await?;
    let paid_in = &promoted.explorer.pack.items.belt;
    assert_eq!(paid_in[0], None);
    assert_eq!(
        paid_in[1],
        Some(Stack {
            count: 3,
            ..Stack::one(388)
        })
    );
    let banners = [1, 2].map(|i| sale(&promoted, i).unwrap());
    assert_ne!(banners[0].goods, banners[1].goods);
    let charts = [3, 4].map(|i| sale(&promoted, i).unwrap());
    assert!(matches!(charts[0].goods.id, 826 | 827 | 829..=833));
    assert_eq!(charts[1].goods.id, 824);
    assert!(
        charts
            .iter()
            .all(|q| q.ingredient == Some(Stack::one(345)) && q.goods.meta == 0)
    );
    let check = |f: &Frame| {
        let e = f.entities.iter().find(|e| e.id == id).unwrap();
        assert!(
            f.village
                .market_offer(e, 0, Some(Stack::one(345)))
                .unwrap()
                .sold_out
        );
        assert_eq!(sale(f, 0), Some(map));
        assert_eq!([1, 2].map(|i| sale(f, i).unwrap()), banners);
        assert_eq!([3, 4].map(|i| sale(f, i).unwrap()), charts);
    };
    let refused = browser_frame(&mut visitor, true).await?;
    assert_eq!(refused.explorer.pack.items.belt[0], Some(Stack::one(345)));
    check(&refused);
    let paid = browser::exchange(
        &mut visitor,
        Request {
            input: Input { slot: 1, ..buy },
            chat: None,
        },
    )
    .await?;
    assert!((4257..=4272).contains(&banners[0].goods.id));
    assert_eq!(paid.explorer.pack.items.belt[1], Some(banners[0].goods));
    drop((buyer, visitor));
    host.shutdown().await?;
    let host = open(cfg).await?;
    let (mut buyer, mut visitor) = connect(&host, dir.path()).await?;
    check(&buyer.exchange(Input::default()).await?);
    let saved = browser_frame(&mut visitor, false).await?;
    check(&saved);
    assert_eq!(
        saved.explorer.pack.items.belt,
        paid.explorer.pack.items.belt
    );
    drop((buyer, visitor));
    host.shutdown().await?;
    Ok(())
}

mod paging;
mod prices;
