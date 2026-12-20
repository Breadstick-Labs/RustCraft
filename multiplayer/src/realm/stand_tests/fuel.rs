use super::*;
use crate::{
    JOINERY_PROTOCOL, Request, STAND_PROTOCOL,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{ItemSet, alchemy::BrewingStand, life::Spread};

#[test]
fn paid_stands_preserve_the_original_four_fields_and_every_old_sweep_position() -> Result<()> {
    assert_eq!(STAND_PROTOCOL, JOINERY_PROTOCOL | (1 << 16));
    assert_eq!(
        crate::previous_protocol(STAND_PROTOCOL),
        Some(JOINERY_PROTOCOL)
    );
    assert!(crate::wire::item_set(STAND_PROTOCOL).supports_stands());
    assert!(!crate::wire::item_set(JOINERY_PROTOCOL).supports_stands());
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

#[test]
fn older_sessions_cannot_use_a_stale_window_or_mine_a_stand_with_hidden_fuel() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = prepare(dir.path(), Mode::Survival, bottle(8193))?;
    let old = crate::wire::item_set(JOINERY_PROTOCOL);
    let aim = Aim {
        feet: [0.5, 116., 0.5],
        hit: Some((SITE, [0, 116, -1])),
        slot: 0,
        direction: [0., -0.5, -0.85],
        can_place: false,
    };
    r.explorers.get_mut(&B).unwrap().item_set = old;
    let layer = &r.layers[&Dimension::Overworld];
    for cmd in [
        Command::QuickMove(Slot::Brew(4)),
        Command::Click(Slot::Brew(0), false),
        Command::MoveStack(Slot::Brew(3), Slot::Belt(1)),
        Command::SwapBelt(Slot::Brew(4), 0),
        Command::Use,
        Command::RepeatUse,
        Command::PickBlock,
    ] {
        let (mine, action) = legacy::action(
            &layer.life,
            &r.explorers[&B],
            &layer.world,
            &aim,
            true,
            Some(cmd),
        );
        assert!(!mine && action.is_none(), "{cmd:?}");
    }
    r.set_item_set(B, old);
    assert!(matches!(r.explorers[&B].station, Station::Closed));
    assert!(r.explorers[&B].gear.stand.is_none());
    assert_eq!(r.explorers[&B].pack.items.belt[0], bottle(8193));
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer
        .world
        .set(SITE[0], SITE[1], SITE[2], Block::BrewingStand);
    let stand = &mut layer.life.brewing[0].1;
    stand.bottles.fill(None);
    stand.ingredient = None;
    stand.tick();
    assert_eq!(stand.fuel.charges, 19);
    let (mine, action) = legacy::action(
        &layer.life,
        &r.explorers[&B],
        &layer.world,
        &aim,
        true,
        Some(Command::PickBlock),
    );
    assert!(!mine && action.is_none());
    Ok(())
}

fn action(command: Option<Command>) -> Input {
    Input {
        pitch: -0.55,
        command,
        ..Default::default()
    }
}

async fn exchange(
    web: &mut browser::Browser,
    command: Option<Command>,
    version: u32,
) -> Result<Frame> {
    browser::exchange_version(
        web,
        Request {
            input: action(command),
            chat: None,
        },
        version,
    )
    .await
}

#[tokio::test]
async fn quic_and_web_share_a_paid_batch_while_the_previous_wire_receives_only_117() -> Result<()> {
    let root = tempfile::tempdir()?;
    // Old clients can brew on bamboo terrain. Lush caves need newer terrain code.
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
    let mut guest = horse_tests::join(&host, 85, "Guest", STAND_PROTOCOL).await?;
    let mut old = horse_tests::join(&host, 86, "Earlier", JOINERY_PROTOCOL).await?;
    let (mut desktop, _) = Client::connect_version(
        Target::direct(host.address, String::new()),
        &root.path().join("prior"),
        JOINERY_PROTOCOL,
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
    let web = exchange(&mut guest, Some(Command::Use), STAND_PROTOCOL).await?;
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
    let seen = exchange(&mut old, Some(Command::Use), JOINERY_PROTOCOL).await?;
    let stale = desktop.exchange(action(Some(Command::Use))).await?;
    for earlier in [&seen, &stale] {
        assert!(matches!(earlier.explorer.station, Station::Closed));
        assert!(earlier.explorer.gear.stand.is_none());
        assert_eq!(earlier.explorer.item_set, ItemSet::Joinery);
        assert!(!earlier.explorer.item_set.supports_stands());
        assert_eq!(patch_state(earlier), Some(Block::BrewingStand.state_id()));
    }
    let denied = exchange(
        &mut old,
        Some(Command::QuickMove(Slot::Brew(4))),
        JOINERY_PROTOCOL,
    )
    .await?;
    let local_denied = desktop
        .exchange(action(Some(Command::QuickMove(Slot::Brew(4)))))
        .await?;
    for earlier in [&denied, &local_denied] {
        assert!(earlier.explorer.pack.items.belt.iter().all(Option::is_none));
    }
    let take = exchange(
        &mut guest,
        Some(Command::QuickMove(Slot::Brew(4))),
        STAND_PROTOCOL,
    )
    .await?;
    assert_eq!(take.explorer.pack.items.belt[0], stand.fuel.powder);
    assert_eq!(take.explorer.gear.stand.unwrap().fuel.powder, None);
    let latest = brewer.exchange(action(None)).await?;
    let current = latest.explorer.gear.stand.unwrap();
    assert_eq!(current.fuel.charges, 19);
    assert_eq!(current.fuel.powder, None);
    assert!(current.remaining > 0 && current.remaining <= stand.remaining);
    drop((desktop, old, guest, brewer));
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
