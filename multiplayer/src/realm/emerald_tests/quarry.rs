//! Exercise mixed readers on an older compatible landscape, then reload
//! the authoritative edits as a quarry-aware browser client.
use super::*;
use crate::{QUARRY_PROTOCOL, TIMBER_PROTOCOL, WALL_PROTOCOL};
use rustcraft_survival::ItemSet;

async fn reply(web: &mut browser::Browser, version: u32, input: Input) -> Result<Frame> {
    browser::exchange_version(web, Request { input, chat: None }, version).await
}

#[tokio::test]
async fn quarry_edits_keep_their_real_state_beside_read_only_substitutes() -> Result<()> {
    assert_eq!(QUARRY_PROTOCOL, TIMBER_PROTOCOL | (1 << 20));
    assert_eq!(
        crate::previous_protocol(QUARRY_PROTOCOL),
        Some(TIMBER_PROTOCOL)
    );
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut w = World::with_generator(51, Generator::MasonVillages);
    let pairs = [
        (Block::QuartzPillarX, Block::Stone),
        (Block::WetUpperCalciteSlab, Block::WetUpperSlab),
        (
            Block::WetUpperPolishedBlackstoneStairsEast,
            Block::WetUpperCobbleStairsEast,
        ),
        (Block::WetDeepslateTileWall, Block::WetCobblestoneWall),
        (Block::RedSand, Block::Sand),
        (Block::PolishedBlackstonePressurePlate, Block::StonePlate),
    ];
    for x in -1..=9 {
        for z in -1..=6 {
            for y in 114..=119 {
                w.set(x, y, z, if y == 114 { Block::Stone } else { Block::Air });
            }
        }
    }
    let pos = |i: usize| [i as i32, 116, 0];
    for (i, &(real, _)) in pairs.iter().enumerate() {
        let [x, y, z] = pos(i);
        w.set(x, y - 1, z, Block::Stone);
        w.set(x, y, z, real);
    }
    let host = start(root, Some(w), Mode::Creative).await?;
    let (mut old, welcome) = join(&host, WALL_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut current, _) =
        Client::connect(Target::direct(host.address, String::new()), "Miner", root).await?;
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|r| {
        assert!(r.give(id, Stack::one(560)).is_err());
        for (&key, p) in &mut r.online {
            p.relocate([if key == id { 0.5 } else { 5.5 }, 115., 3.5]);
            let actor = r.explorers.get_mut(&key).unwrap();
            actor.reset_fall();
            actor.pack.items.belt[0] = Some(Stack::one(if key == id { 4 } else { 178 }));
        }
    })
    .await;
    let first = reply(&mut old, WALL_PROTOCOL, Input::default()).await?;
    assert_eq!(first.explorer.item_set, ItemSet::Walls);
    let real = current.exchange(Input::default()).await?;
    assert_eq!(real.explorer.item_set, ItemSet::Current);
    for (i, &(b, proxy)) in pairs.iter().enumerate() {
        assert_eq!(patch(&first, pos(i)), Some(proxy.state_id()), "old {b:?}");
        assert_eq!(patch(&real, pos(i)), Some(b.state_id()), "current {b:?}");
    }
    for action in [
        Command::PickBlock,
        Command::CreativeSlot(
            creative::search("Nether Quartz")
                .find(|(_, s, _)| s.id == 560)
                .unwrap()
                .0,
        ),
    ] {
        let f = reply(
            &mut old,
            WALL_PROTOCOL,
            Input {
                pitch: -0.1,
                ..command(action)
            },
        )
        .await?;
        assert_eq!(f.explorer.pack.items.belt[0], Some(Stack::one(4)));
    }
    reply(
        &mut old,
        WALL_PROTOCOL,
        Input {
            pitch: -0.1,
            edit: Some(crate::Edit::Mine(pos(0))),
            ..Default::default()
        },
    )
    .await?;
    host.with_realm(|r| {
        assert_eq!(
            r.layers[&Dimension::Overworld].world.loaded_block(pos(0)),
            Some(Block::QuartzPillarX)
        );
    })
    .await;
    drop((old, current));
    host.shutdown().await?;
    let resumed = start(root, None, Mode::Creative).await?;
    let (mut web, welcome) = join(&resumed, QUARRY_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let f = reply(&mut web, QUARRY_PROTOCOL, Input::default()).await?;
    assert_eq!(f.explorer.item_set, ItemSet::Current);
    for (i, &(b, _)) in pairs.iter().enumerate() {
        assert_eq!(patch(&f, pos(i)), Some(b.state_id()), "resumed {b:?}");
    }
    drop(web);
    resumed.shutdown().await
}

#[tokio::test]
async fn quarry_mounted_controls_refuse_prior_readers_before_a_join() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut w = World::with_generator(9, Generator::MasonVillages);
    w.set(16, 115, -17, Block::Stone);
    w.set(16, 116, -17, Block::PolishedBlackstoneButton);
    let host = start(dir.path(), Some(w), Mode::Survival).await?;
    let (_, welcome) = join(&host, WALL_PROTOCOL).await?;
    assert!(matches!(welcome,Welcome::Rejected(s) if s.contains("mounted blackstone buttons")));
    assert!(host.player_names().await.is_empty());
    host.shutdown().await
}

#[tokio::test]
async fn quarry_generation_requires_an_upgraded_reader_even_before_any_edit() -> Result<()> {
    for generator in [Generator::Quarry, Generator::QuarryWilderness] {
        let dir = tempfile::tempdir()?;
        let host = start(
            dir.path(),
            Some(World::with_generator(60, generator)),
            Mode::Survival,
        )
        .await?;
        let (_, welcome) = join(&host, TIMBER_PROTOCOL).await?;
        assert!(matches!(welcome,Welcome::Rejected(s) if s.contains("quarry terrain")));
        assert!(host.player_names().await.is_empty());
        let (mut web, welcome) = join(&host, QUARRY_PROTOCOL).await?;
        assert!(matches!(welcome,Welcome::Ready(a) if a.generator==generator));
        assert_eq!(
            reply(&mut web, QUARRY_PROTOCOL, Input::default())
                .await?
                .generator,
            generator
        );
        drop(web);
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn mason_orders_reach_only_negotiated_web_and_native_scenes() -> Result<()> {
    use rustcraft_survival::life::{
        Creature,
        villagers::{Origin, Outfit, Profession},
    };
    use serde_json::json;
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut w = World::with_generator(70, Generator::MasonVillages);
    for x in -6..=6 {
        for z in -5..=5 {
            w.set(x, 113, z, Block::Stone);
        }
    }
    let host = start(root, Some(w), Mode::Survival).await?;
    let (mut old, _) = Client::connect_version(
        Target::direct(host.address, String::new()),
        &root.join("old"),
        TIMBER_PROTOCOL,
    )
    .await?;
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Stone", root).await?;
    let (mut web, welcome) = join(&host, QUARRY_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    host.with_realm(|r| {
        for p in r.online.values_mut() {
            p.relocate([0.5, 114., 3.5]);
        }
        let life = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().life;
        for x in -5..=5 {
            life.entity(
                [x as f32 + 0.5, 114., 0.5],
                Body::Creature(Creature::Villager),
                20,
            );
            life.entities.last_mut().unwrap().fleece = Outfit {
                origin: Origin::Plains,
                profession: Profession::Mason,
            }
            .code();
        }
        let mut state = serde_json::to_value(&*life).unwrap();
        for e in &life.entities {
            if e.villager()
                .is_some_and(|look| look.profession == Profession::Mason)
            {
                state["careers"][e.id.to_string()] =
                    json!({"site":null,"traded":true,"last_supply":null,"used":0,"experience":150});
            }
        }
        *life = serde_json::from_value(state).unwrap();
    })
    .await;
    let prior = old.exchange(Input::default()).await?;
    assert_eq!(prior.explorer.item_set, ItemSet::Timber);
    assert!(prior.village.orders.is_empty());
    let a = native.exchange(Input::default()).await?;
    let b = reply(&mut web, QUARRY_PROTOCOL, Input::default()).await?;
    assert!(!a.village.orders.is_empty());
    assert_eq!(a.village.orders, b.village.orders);
    assert!(a.village.orders.iter().all(|o| o.valid(&a.entities)));
    let scene = |orders: &[_]| -> Result<Option<Frame>> {
        let base = (&a, &a.collections, &a.leads, &a.village);
        let horses = ((base, a.explorer.journey.home_emeralds), &a.horses);
        let raw = postcard::to_allocvec(&((horses, &a.fish), orders))?;
        Ok(Frame::with_quarry(postcard::from_bytes(&raw)?))
    };
    let quote = a.village.orders[0];
    assert!(scene(&[quote])?.is_some());
    assert!(scene(&[quote, quote])?.is_none());
    let mut fake = quote;
    fake.id = u64::MAX;
    assert!(scene(&[fake])?.is_none());
    drop((old, native, web));
    host.shutdown().await
}

#[tokio::test]
async fn chest_cart_withholds_new_cargo_until_a_capable_peer_unloads_it() -> Result<()> {
    use rustcraft_voxel::vehicles::VehicleKind;
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut world = World::with_generator(11, Generator::MasonVillages);
    for x in 7..=9 {
        for z in 7..=12 {
            for y in 114..=118 {
                world.set(x, y, z, if y == 114 { Block::Stone } else { Block::Air });
            }
        }
    }
    world.set(8, 115, 8, Block::Stone);
    world.set(8, 116, 8, Block::Rail);
    let host = start(root, Some(world), Mode::Survival).await?;
    let (mut old, welcome) = join(&host, TIMBER_PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut current, _) =
        Client::connect(Target::direct(host.address, String::new()), "Miner", root).await?;
    host.with_realm(|r| {
        for (&id, p) in &mut r.online {
            p.relocate([8.5, 115., 11.5]);
            let a = r.explorers.get_mut(&id).unwrap();
            a.reset_fall();
            a.pack.items.belt[0] = None;
        }
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        let fleet = &mut layer.life.fleet;
        let cart = fleet
            .launch(
                &mut layer.world,
                VehicleKind::ChestCart,
                [8, 116, 8],
                [0., 0., -1.],
            )
            .unwrap();
        assert!(fleet.store(cart, 264, 0, 64));
        assert!(fleet.store(cart, 161, 0, 64));
    })
    .await;
    let prior = reply(&mut old, TIMBER_PROTOCOL, command(Command::Use)).await?;
    assert_eq!(prior.explorer.item_set, ItemSet::Timber);
    assert_eq!(prior.explorer.pack.items.belt[0], None);
    let accepted = current.exchange(command(Command::Use)).await?;
    assert_eq!(accepted.explorer.pack.items.belt[0], Some(Stack::one(161)));
    let known = reply(&mut old, TIMBER_PROTOCOL, command(Command::Use)).await?;
    assert_eq!(known.explorer.pack.items.belt[0], Some(Stack::one(264)));
    drop((old, current));
    host.shutdown().await
}
