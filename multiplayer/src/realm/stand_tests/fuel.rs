use super::*;
use crate::{
    Request,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{ItemSet, alchemy::BrewingStand, life::Spread};

#[test]
fn brewing_and_furnace_slots_have_distinct_sweep_positions() -> Result<()> {
    for (slot, item, index) in [
        (Slot::Brew(0), 373, 103),
        (Slot::Brew(1), 373, 104),
        (Slot::Brew(2), 373, 105),
        (Slot::Brew(3), 372, 106),
        (Slot::SmeltInput, 15, 107),
        (Slot::Fuel, 263, 108),
        (Slot::Brew(4), 377, 109),
    ] {
        let mut sweep = Spread::default();
        assert!(sweep.visit(slot, Stack::one(item), None));
        assert_eq!(
            postcard::to_allocvec(&sweep)?,
            postcard::to_allocvec(&(1u128 << index))?
        );
    }
    let mut stand = BrewingStand::default();
    stand.bottles[2] = bottle(0);
    stand.ingredient = Some(Stack::one(372));
    stand.fuel.powder = Some(Stack::one(377));
    stand.tick();
    let prefix = (stand.bottles, stand.ingredient, 400u16, Some(372u16));
    let bytes = postcard::to_allocvec(&stand)?;
    assert_eq!(bytes, postcard::to_allocvec(&prefix)?);
    let restored: BrewingStand = postcard::from_bytes(&bytes)?;
    assert_eq!(restored.fuel.charges, 0);
    assert_eq!(stand.fuel.charges, 19);
    assert_eq!(restored.remaining, 400);
    Ok(())
}

fn action(command: Option<Command>) -> Input {
    Input {
        pitch: -0.55,
        command,
        ..Default::default()
    }
}

async fn exchange(web: &mut browser::Browser, command: Option<Command>) -> Result<Frame> {
    browser::exchange(
        web,
        Request {
            input: action(command),
            chat: None,
        },
    )
    .await
}

#[tokio::test]
async fn quic_and_web_share_a_paid_batch_and_withdraw_the_powder_once() -> Result<()> {
    let root = tempfile::tempdir()?;
    let import = root.path().join("workshop.rcvox");
    World::with_generator(49, rustcraft_voxel::Generator::Bamboo).save(&import)?;
    let mut config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        seed: "49".into(),
        folder: root.path().join("stills"),
        import: Some(import),
        capacity: 4,
        code: String::new(),
        name: "Workshop".into(),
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
    let (mut brewer, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Brewer",
        root.path(),
    )
    .await?;
    let mut guest = horse_tests::join(&host, 85, "Guest").await?;
    let (mut desktop, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Assistant",
        &root.path().join("assistant"),
    )
    .await?;
    host.with_realm(|r| {
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_monsters = false;
        layer.life.rules.spawn_animals = false;
        for x in -3..=3 {
            for z in -5..=3 {
                for y in 115..=121 {
                    layer
                        .world
                        .set(x, y, z, if y == 115 { Block::Stone } else { Block::Air });
                }
            }
        }
        layer
            .life
            .change(&mut layer.world, SITE, Block::BrewingStand);
        layer.revision += 1;
        for pos in layer.world.edited_positions() {
            layer.revisions.insert(pos, layer.revision);
        }
        for (id, p) in &mut r.online {
            p.relocate([0.5, 116., 0.5]);
            if p.name == "Brewer" {
                let actor = r.explorers.get_mut(id).unwrap();
                actor.pack.items.belt[1] = bottle(0);
                actor.pack.items.belt[2] = Some(Stack {
                    count: 3,
                    ..Stack::one(377)
                });
                actor.pack.items.belt[3] = Some(Stack::one(372));
            }
        }
    })
    .await;
    let empty = brewer.exchange(action(Some(Command::Use))).await?;
    assert_eq!(empty.explorer.item_set, ItemSet::Current);
    assert!(matches!(empty.explorer.station, Station::Brew(SITE)));
    for i in 1..=3 {
        brewer
            .exchange(action(Some(Command::QuickMove(Slot::Belt(i)))))
            .await?;
    }
    let web = exchange(&mut guest, Some(Command::Use)).await?;
    let patch_state = |frame: &Frame| {
        frame
            .patches
            .iter()
            .find(|c| c.x == 0 && c.z == -1)
            .and_then(|c| {
                c.cells
                    .iter()
                    .find_map(|&(i, v)| (i == (116 * 16 + 14) * 16).then_some(v))
            })
    };
    assert_eq!(patch_state(&web), Some(Block::BrewLeft.state_id()));
    let stand = web.explorer.gear.stand.unwrap();
    assert_eq!(stand.fuel.charges, 19);
    assert_eq!(stand.fuel.powder.unwrap().count, 2);
    assert!(stand.remaining > 0);
    assert_eq!(stand.bottles[0], bottle(0));
    let seen = desktop.exchange(action(Some(Command::Use))).await?;
    assert_eq!(patch_state(&seen), Some(Block::BrewLeft.state_id()));
    assert!(matches!(seen.explorer.station, Station::Brew(SITE)));
    assert_eq!(
        seen.explorer.gear.stand.unwrap().fuel.powder,
        stand.fuel.powder
    );
    let take = exchange(&mut guest, Some(Command::QuickMove(Slot::Brew(4)))).await?;
    assert_eq!(take.explorer.pack.items.belt[0], stand.fuel.powder);
    assert_eq!(take.explorer.gear.stand.unwrap().fuel.powder, None);
    let stale = desktop
        .exchange(action(Some(Command::QuickMove(Slot::Brew(4)))))
        .await?;
    assert!(stale.explorer.pack.items.belt.iter().all(Option::is_none));
    assert_eq!(stale.explorer.gear.stand.unwrap().fuel.powder, None);
    let latest = brewer.exchange(action(None)).await?;
    let current = latest.explorer.gear.stand.unwrap();
    assert_eq!(current.fuel.charges, 19);
    assert_eq!(current.fuel.powder, None);
    assert!(current.remaining > 0 && current.remaining <= stand.remaining);
    drop((desktop, guest, brewer));
    host.shutdown().await?;
    config.import = None;
    let restored = start(config).await?;
    restored
        .with_realm(|r| {
            let saved = &r.layers[&Dimension::Overworld].life.brewing[0].1;
            assert_eq!(saved.fuel.charges, 19);
            assert_eq!(saved.fuel.powder, None);
            assert!(saved.remaining > 0 && saved.remaining <= current.remaining);
        })
        .await;
    restored.shutdown().await?;
    Ok(())
}
