//! Quarry materials, villager orders and cart contents on matching peers.
use super::*;

#[tokio::test]
async fn quarry_edits_and_creative_items_are_preserved_on_older_terrain() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut w = World::with_generator(51, Generator::MasonVillages);
    let cells = [
        Block::QuartzPillarX,
        Block::WetUpperCalciteSlab,
        Block::WetUpperPolishedBlackstoneStairsEast,
        Block::WetDeepslateTileWall,
        Block::RedSand,
        Block::PolishedBlackstonePressurePlate,
    ];
    for x in -1..=9 {
        for z in -1..=6 {
            for y in 114..=119 {
                w.set(x, y, z, if y == 114 { Block::Stone } else { Block::Air });
            }
        }
    }
    let pos = |i: usize| [i as i32, 116, 0];
    for (i, real) in cells.into_iter().enumerate() {
        let [x, y, z] = pos(i);
        w.set(x, y - 1, z, Block::Stone);
        w.set(x, y, z, real);
    }
    let host = start(root, Some(w), Mode::Creative).await?;
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let (mut current, _) =
        Client::connect(Target::direct(host.address, String::new()), "Miner", root).await?;
    let id = SigningKey::from_bytes(&[61; 32]).verifying_key().to_bytes();
    host.with_realm(|r| {
        for (&key, p) in &mut r.online {
            p.relocate([if key == id { 0.5 } else { 5.5 }, 115., 3.5]);
            let actor = r.explorers.get_mut(&key).unwrap();
            actor.reset_fall();
            actor.pack.items.belt[0] = Some(Stack::one(if key == id { 4 } else { 178 }));
        }
    })
    .await;
    let check = |frame: &Frame| {
        for (i, b) in cells.into_iter().enumerate() {
            assert_eq!(patch(frame, pos(i)), Some(b.state_id()), "{b:?}");
        }
    };
    check(&reply(&mut web, Input::default()).await?);
    check(&current.exchange(Input::default()).await?);
    let picked = reply(
        &mut web,
        Input {
            pitch: -0.1,
            ..command(Command::PickBlock)
        },
    )
    .await?;
    assert_eq!(
        picked.explorer.pack.items.belt[0],
        Some(Stack {
            meta: 2,
            ..Stack::one(162)
        })
    );
    let (slot, quartz, _) = creative::search("Nether Quartz")
        .find(|(_, s, _)| s.id == 560)
        .unwrap();
    reply(&mut web, command(Command::Inventory)).await?;
    let selected = reply(&mut web, command(Command::CreativeSlot(slot))).await?;
    assert_eq!(selected.explorer.pack.items.belt[0], Some(quartz));
    reply(&mut web, command(Command::Close)).await?;
    drop((web, current));
    host.shutdown().await?;
    let resumed = start(root, None, Mode::Creative).await?;
    let (mut web, welcome) = join(&resumed, PROTOCOL).await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    let f = reply(&mut web, Input::default()).await?;
    check(&f);
    assert_eq!(f.explorer.pack.items.belt[0], Some(quartz));
    drop(web);
    resumed.shutdown().await
}

#[tokio::test]
async fn quarry_generator_is_shared_in_the_welcome_and_first_frame() -> Result<()> {
    for generator in [Generator::Quarry, Generator::QuarryWilderness] {
        let dir = tempfile::tempdir()?;
        let host = start(
            dir.path(),
            Some(World::with_generator(60, generator)),
            Mode::Survival,
        )
        .await?;
        let (mut web, welcome) = join(&host, PROTOCOL).await?;
        assert!(matches!(welcome,Welcome::Ready(a) if a.generator==generator));
        assert_eq!(
            reply(&mut web, Input::default()).await?.generator,
            generator
        );
        drop(web);
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn mason_orders_agree_on_web_and_native_and_reject_invalid_scenes() -> Result<()> {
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
    let (mut native, _) =
        Client::connect(Target::direct(host.address, String::new()), "Stone", root).await?;
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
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
            life.entities.last_mut().unwrap().form = rustcraft_survival::life::Form::Villager {
                outfit: Outfit {
                    origin: Origin::Plains,
                    profession: Profession::Mason,
                },
                exhausted: false,
            };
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
    let a = native.exchange(Input::default()).await?;
    let b = reply(&mut web, Input::default()).await?;
    assert!(!a.village.orders.is_empty());
    assert_eq!(a.village.orders, b.village.orders);
    assert!(a.village.orders.iter().all(|o| o.valid(&a.entities)));
    let scene = |orders: &[_]| -> Result<Option<Frame>> {
        let mut view = a.decode_scene()?;
        view.frame.village.orders = orders.to_vec();
        Ok(Frame::from_scene(view))
    };
    let quote = a.village.orders[0];
    assert!(scene(&[quote])?.is_some());
    assert!(scene(&[quote, quote])?.is_none());
    let mut fake = quote;
    fake.id = u64::MAX;
    assert!(scene(&[fake])?.is_none());
    drop((native, web));
    host.shutdown().await
}

#[tokio::test]
async fn chest_cart_unloads_each_item_once_across_matching_peers() -> Result<()> {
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
    let (mut web, welcome) = join(&host, PROTOCOL).await?;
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
    let accepted = current.exchange(command(Command::Use)).await?;
    assert_eq!(accepted.explorer.pack.items.belt[0], None);
    assert_eq!(accepted.chest.as_ref().unwrap().len(), 27);
    let accepted = current
        .exchange(command(Command::MoveStack(Slot::Chest(1), Slot::Belt(0))))
        .await?;
    assert_eq!(accepted.explorer.pack.items.belt[0], Some(Stack::one(161)));
    let known = reply(&mut web, command(Command::Use)).await?;
    assert_eq!(known.explorer.pack.items.belt[0], None);
    assert_eq!(known.chest.as_ref().unwrap()[1], None);
    let known = reply(
        &mut web,
        command(Command::MoveStack(Slot::Chest(0), Slot::Belt(0))),
    )
    .await?;
    assert_eq!(known.explorer.pack.items.belt[0], Some(Stack::one(264)));
    assert!(known.chest.unwrap().iter().all(Option::is_none));
    drop((web, current));
    host.shutdown().await
}
