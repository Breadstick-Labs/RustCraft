//! Negotiate both the new and previous layouts at one live host.
use super::*;
use crate::{
    ELIXIR_PROTOCOL, QUARRY_PROTOCOL, Request,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use futures_util::{SinkExt, StreamExt};
use rustcraft_survival::{
    ItemSet, Stack,
    alchemy::{Delivery, Dose, Effect, Formula, Grade, Kind},
};
use rustcraft_voxel::Block;
use tokio_tungstenite::tungstenite::Message;

async fn receive(web: &mut browser::Browser, protocol: u32) -> Result<Frame> {
    web.send(Message::Binary(
        postcard::to_allocvec(&Request {
            input: Input::default(),
            chat: None,
        })?
        .into(),
    ))
    .await?;
    let bytes = web.next().await.context("missing frame")??.into_data();
    let frame = if protocol == ELIXIR_PROTOCOL {
        let (contents, tail) = postcard::take_from_bytes(&bytes)?;
        assert!(tail.is_empty());
        Frame::with_elixirs(contents).context("invalid effects")?
    } else {
        let (contents, tail) = postcard::take_from_bytes(&bytes)?;
        assert!(tail.is_empty());
        Frame::with_quarry(contents).context("invalid older frame")?
    };
    Ok(frame.with_protocol(protocol))
}

#[test]
fn previous_tiers_see_only_the_bottles_they_understand() {
    assert_eq!(ELIXIR_PROTOCOL, QUARRY_PROTOCOL | (1 << 19));
    assert_eq!(
        crate::previous_protocol(ELIXIR_PROTOCOL),
        Some(QUARRY_PROTOCOL)
    );
    assert_eq!(crate::wire::item_set(ELIXIR_PROTOCOL), ItemSet::Elixirs);
    assert!(crate::supports_horses(ELIXIR_PROTOCOL));
    assert!(crate::supports_emeralds(ELIXIR_PROTOCOL));
    // The elixir palette ended at the slime block. Slots stay fixed
    // as new protocols append families. Oak signs and doors each
    // occupied one slot with a single item before their stack limits grew.
    const ELIXIR_SLOTS: u16 = 997;
    assert_eq!(
        rustcraft_survival::creative::key(usize::from(ELIXIR_SLOTS - 1)),
        Some("slime_block")
    );
    for (slot, stack, _) in rustcraft_survival::creative::search("") {
        assert!(ItemSet::Current.allows(stack));
        let legacy = match slot {
            180 | 181 => {
                let (id, count) = if slot == 180 { (323, 16) } else { (324, 64) };
                let single = Stack::one(id);
                assert_eq!(stack, Stack { count, ..single });
                assert!(ItemSet::Elixirs.allows(single) && ItemSet::Quarry.allows(single));
                single
            }
            _ => stack,
        };
        let palette = (slot < ELIXIR_SLOTS).then_some(legacy);
        assert_eq!(ItemSet::Elixirs.palette(slot.into()), palette, "{slot}");
        assert_eq!(
            ItemSet::Elixirs.allows(stack),
            palette == Some(stack),
            "{slot}: {stack:?}"
        );
        assert_eq!(
            ItemSet::Quarry.allows(stack),
            palette == Some(stack) && !stack.elixir_item(),
            "{slot}: {stack:?}"
        );
    }
    let mut stand = rustcraft_survival::alchemy::BrewingStand::default();
    stand.bottles[0] = Some(Stack {
        meta: 16,
        ..Stack::one(373)
    });
    stand.ingredient = Some(Stack::one(1));
    assert!(!stand.accessible(ItemSet::Quarry));
    stand.ingredient = Some(Stack::one(518));
    assert!(stand.accessible(ItemSet::Quarry));
    assert!(!stand.accessible(ItemSet::Walls));
    stand.ingredient = None;
    stand.bottles[1] = Some(Stack::one(580));
    assert!(!stand.accessible(ItemSet::Quarry));
}

#[tokio::test]
async fn brewed_clouds_transmit_only_on_negotiated_frames_and_survive_host_restart() -> Result<()> {
    let root = tempfile::tempdir()?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        seed: "79".into(),
        folder: root.path().join("elixirs"),
        import: None,
        capacity: 4,
        code: String::new(),
        name: "Bottles".into(),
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
    // Reopen a world all three peers can generate, then exercise the
    // original potion tier alongside the current and quarry readers.
    let import = root.path().join("quarry.rcvox");
    World::with_generator(79, rustcraft_voxel::Generator::Quarry).save(&import)?;
    let host = start(Config {
        import: Some(import),
        ..config.clone()
    })
    .await?;
    let (mut brewer, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Brewer",
        root.path(),
    )
    .await?;
    let mut watcher = horse_tests::join(&host, 45, "Watcher", ELIXIR_PROTOCOL).await?;
    let mut old = horse_tests::join(&host, 46, "Diver", QUARRY_PROTOCOL).await?;
    let recipe = Formula::find(Kind::NightVision, Grade::Long).unwrap();
    let bottle = recipe.stack(Delivery::Lingering);
    host.with_realm(|r| {
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_monsters = false;
        layer.life.rules.spawn_animals = false;
        for x in -6..=7 {
            for z in -3..=4 {
                layer.world.set(x, 115, z, Block::Stone);
                for y in 116..=121 {
                    layer.world.set(x, y, z, Block::Air);
                }
            }
        }
        layer.world.set(1, 115, 3, Block::Farmland);
        layer.world.set(1, 116, 3, Block::Carrots7);
        layer.world.set(2, 116, 3, Block::SlimeBlock);
        // The fixture bypasses edit commands. Publish these columns to both peers.
        layer.revision += 1;
        for pos in layer.world.edited_positions() {
            layer.revisions.insert(pos, layer.revision);
        }
        for (id, p) in &mut r.online {
            p.relocate(if p.name == "Brewer" {
                [0.5, 116., 0.5]
            } else {
                [5.5, 116., 2.5]
            });
            let a = r.explorers.get_mut(id).unwrap();
            a.reset_fall();
            if p.name == "Brewer" {
                a.pack.items.belt[0] = Some(bottle);
                a.pack.items.belt[1] = Some(recipe.stack(Delivery::Tipped));
            } else if p.name == "Diver" {
                for effect in [
                    Effect::Invisibility,
                    Effect::Glowing,
                    Effect::WaterBreathing,
                ] {
                    a.gear.effects.push(Dose {
                        effect,
                        ticks: 600,
                        amplifier: 0,
                        splash: false,
                    });
                }
            }
        }
        let key = r.online.iter().find(|(_, p)| p.name == "Brewer").unwrap().0;
        assert!(r.check_legacy(key, ItemSet::Quarry).is_err());
        assert!(r.check_legacy(key, ItemSet::Current).is_ok());
    })
    .await;
    let mut frame = brewer
        .exchange(Input {
            command: Some(Command::Use),
            pitch: -1.55,
            ..Default::default()
        })
        .await?;
    assert!(frame.explorer.pack.items.belt[0].is_none());
    assert_eq!(frame.explorer.item_set, ItemSet::Current);
    assert!(frame.elixirs.peers.iter().any(|p| p.invisible && p.glowing));
    let legacy = receive(&mut old, QUARRY_PROTOCOL).await?;
    assert_eq!(legacy.explorer.item_set, ItemSet::Quarry);
    // Both transports saw the same two authoritative edits in their first patch.
    let sample = |f: &Frame, x| {
        f.patches
            .iter()
            .find(|p| (p.x, p.z) == (0, 0))?
            .cells
            .iter()
            .find_map(|&(i, b)| (i == (116 * 16 + 3) * 16 + x).then_some(b))
    };
    for (x, original, shown) in [
        (1u32, Block::Carrots7, Block::Wheat),
        (2, Block::SlimeBlock, Block::Stone),
    ] {
        assert_eq!(sample(&frame, x), Some(original.state_id()));
        assert_eq!(sample(&legacy, x), Some(shown.state_id()));
    }
    assert_eq!(legacy.explorer.gear.effects.len(), 1);
    assert_eq!(
        legacy.explorer.gear.effects[0].effect,
        Effect::WaterBreathing
    );
    assert!(legacy.elixirs.peers.is_empty());
    assert!(host.console("give Diver 581 1").await.is_err());
    for _ in 0..60 {
        if !frame.elixirs.clouds.is_empty() {
            break;
        }
        frame = brewer.exchange(Input::default()).await?;
    }
    assert_eq!(frame.elixirs.clouds.len(), 1);
    assert_eq!(frame.elixirs.clouds[0].source, bottle);
    assert_eq!(frame.explorer.gear.active(Effect::NightVision), Some(0));
    let seen = receive(&mut watcher, ELIXIR_PROTOCOL).await?;
    assert_eq!(seen.explorer.item_set, ItemSet::Elixirs);
    assert_eq!(seen.elixirs.clouds[0].source, bottle);
    assert_eq!(seen.elixirs.peers.len(), 2);
    let legacy = receive(&mut old, QUARRY_PROTOCOL).await?;
    assert!(legacy.elixirs.clouds.is_empty());
    drop((brewer, watcher, old));
    host.shutdown().await?;
    let host = start(config).await?;
    let (mut brewer, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Brewer",
        root.path(),
    )
    .await?;
    let restored = brewer.exchange(Input::default()).await?;
    assert_eq!(restored.elixirs.clouds[0].source, bottle);
    assert_eq!(
        restored.explorer.pack.items.belt[1],
        Some(recipe.stack(Delivery::Tipped))
    );
    assert_eq!(restored.explorer.gear.active(Effect::NightVision), Some(0));
    drop(brewer);
    host.shutdown().await
}

#[test]
fn the_snowball_body_has_a_compatible_prefix_and_only_one_valid_carrier() -> Result<()> {
    use rustcraft_survival::{alchemy::ICE_BALL, life::Body};
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "79", None)?;
    let id = [41; 32];
    r.join(id, "Thrower".into(), 1)?;
    let at = r.online[&id].player.feet;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let shot = layer.life.throw_item(at, [1., 0., 0.], ICE_BALL, Some(1));
    let f = r.frame(&id, &mut Baseline::default())?;
    assert_eq!(f.elixirs.projectile(shot), Some(Stack::one(ICE_BALL)));
    let village = (&f, &f.collections, &f.leads, &f.village);
    let horses = ((village, f.explorer.journey.home_emeralds), &f.horses);
    let scene = ((horses, &f.fish), &f.village.orders);
    let legacy = postcard::to_allocvec(&scene)?;
    let old = Frame::with_quarry(postcard::from_bytes(&legacy)?).unwrap();
    assert!(
        old.entities
            .iter()
            .any(|e| e.id == shot && matches!(e.body, Body::Thrown { item: 332, .. }))
    );
    assert!(old.elixirs.shots.is_empty());
    let bytes = postcard::to_allocvec(&(scene, &f.elixirs))?;
    assert!(bytes.starts_with(&legacy));
    let current = Frame::with_elixirs(postcard::from_bytes(&bytes)?).unwrap();
    assert_eq!(current.elixirs.projectile(shot), Some(Stack::one(ICE_BALL)));
    let mut invalid = f.elixirs.clone();
    invalid.shots[0].1 = Stack::one(582);
    let bytes = postcard::to_allocvec(&(scene, &invalid))?;
    assert!(Frame::with_elixirs(postcard::from_bytes(&bytes)?).is_none());
    // The previous physical sweep is authority-local. Encoding and replay
    // neither append bytes nor restore old momentum after corrections.
    let mut p = f.player;
    p.relocate([0.5, 112., 0.5]);
    let mut world = rustcraft_voxel::World::new(79);
    p.fly(&mut world, [0., 1.].into(), 0., 1. / 60.);
    assert_ne!(p.throw_motion(), [0.; 3]);
    let base = postcard::to_allocvec(&p)?;
    let (replayed, tail) = postcard::take_from_bytes::<rustcraft_voxel::player::Player>(&base)?;
    assert!(tail.is_empty());
    assert_eq!(p.feet, replayed.feet);
    assert_eq!(replayed.throw_motion(), [0.; 3]);
    assert_eq!(base, postcard::to_allocvec(&replayed)?);
    Ok(())
}

#[test]
fn slime_launch_uses_the_new_tail_and_clears_on_departure() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "79", None)?;
    let id = [42; 32];
    r.join(id, "Sprinter".into(), 2)?;
    let launch = Some([20., 12., 0.]);
    r.online
        .get_mut(&id)
        .unwrap()
        .player
        .reconcile_launch(launch);
    let f = r.frame(&id, &mut Baseline::default())?;
    assert_eq!(f.elixirs.launch, launch);
    let village = (&f, &f.collections, &f.leads, &f.village);
    let horses = ((village, f.explorer.journey.home_emeralds), &f.horses);
    let scene = ((horses, &f.fish), &f.village.orders);
    let legacy = postcard::to_allocvec(&scene)?;
    let old = Frame::with_quarry(postcard::from_bytes(&legacy)?).unwrap();
    assert_eq!(old.player.launch_velocity(), None);
    let bytes = postcard::to_allocvec(&(scene, &f.elixirs))?;
    assert!(bytes.starts_with(&legacy));
    let current = Frame::with_elixirs(postcard::from_bytes(&bytes)?).unwrap();
    assert_eq!(current.player.launch_velocity(), launch);
    let mut invalid = f.elixirs.clone();
    invalid.launch = Some([0., f32::NAN, 0.]);
    let bytes = postcard::to_allocvec(&(scene, &invalid))?;
    assert!(Frame::with_elixirs(postcard::from_bytes(&bytes)?).is_none());
    let mut p = current.player;
    p.relocate([0.5, 100., 0.5]);
    assert_eq!(p.launch_velocity(), None);
    r.leave(&id);
    assert_eq!(r.offline[&id].launch_velocity(), None);
    Ok(())
}

#[test]
fn binary_cargo_restores_launch_wear_but_rejects_an_exhausted_shell() {
    let enchantment = 1_u64 << 52;
    for (id, damage, expected) in [
        (257, 250, Some(249)),
        (588, 274, Some(274)),
        (588, 275, None),
        (588, 276, None),
    ] {
        let s = Stack {
            id,
            meta: enchantment | damage,
            count: 1,
        };
        let data = postcard::to_allocvec(&s).unwrap();
        assert_eq!(
            data,
            postcard::to_allocvec(&(s.id, s.meta, s.count)).unwrap()
        );
        let value = postcard::from_bytes::<Stack>(&data).ok();
        assert_eq!(
            value,
            expected.map(|n| Stack {
                meta: enchantment | n,
                ..s
            })
        );
    }
}
