//! Waterlogging and attachments must survive a full snapshot. Older peers
//! get dry plants, water and stone only in their own patches.
use super::*;
use crate::{
    CORAL_PROTOCOL, GLOW_SQUID_PROTOCOL, Request,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{ItemSet, Stack, creative, placement};
use rustcraft_voxel::Block;

/// Exercise proxy reads on the last terrain both versions can generate.
/// A reef world rejects those readers at admission, before any snapshots.
pub(super) fn previous_landscape(dir: &std::path::Path, seed: u64) -> Result<std::path::PathBuf> {
    let source = dir.join("pre-reef.rcvox");
    World::with_generator(seed, rustcraft_voxel::Generator::LushCaves).save(&source)?;
    Ok(source)
}

#[test]
fn reef_generator_requires_the_matching_terrain_reader() -> Result<()> {
    let id = [39; 32];
    for structures in [true, false] {
        let root = tempfile::tempdir()?;
        let mut r = Realm::open_with_rules(
            root.path(),
            "79",
            None,
            rustcraft_survival::progress::Mode::Survival,
            structures,
        )?;
        r.join(id, "Seeker".into(), 1)?;
        let home = r.layers[&Dimension::Overworld].world.generator();
        assert!(home.has_reefs());
        assert_eq!(home.structures(), structures);
        let failure = r.check_legacy(&id, ItemSet::GlowSquid).unwrap_err();
        assert!(failure.to_string().contains("reef terrain"));
        r.check_legacy(&id, ItemSet::Current)?;
        r.checkpoint().write()?;
        drop(r);
        let saved = Realm::open(root.path(), "unrelated", None)?;
        assert_eq!(saved.layers[&Dimension::Overworld].world.generator(), home);
    }
    Ok(())
}

fn poses() -> impl Iterator<Item = ([i32; 3], Block)> {
    Block::ALL
        .iter()
        .copied()
        .filter(|b| b.coral().is_some())
        .enumerate()
        .map(|(i, b)| {
            let n = i as i32;
            (
                [1 + (n % 5) * 3, 87 + 3 * (n / 25), 1 + 3 * ((n / 5) % 5)],
                b,
            )
        })
}

fn stock(r: &mut Realm) {
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    let w = &mut layer.world;
    for ([x, y, z], b) in poses() {
        if let Some([dx, dy, dz]) = b.support() {
            w.set(x + dx, y + dy, z + dz, Block::Stone);
        }
        // A hydrated neighbor keeps every dry pose stable during a live exchange.
        w.set(x, y + 1, z, Block::Slab.with_waterlogged(true));
        w.set(x, y, z, b);
    }
    w.set(8, 115, 8, Block::Stone);
    for y in 116..=119 {
        w.set(8, y, 8, Block::Air);
    }
    layer.revision += 1;
    for pos in w.edited_positions() {
        layer.revisions.insert(pos, layer.revision);
    }
    for p in r.online.values_mut() {
        p.relocate([8.5, 116., 8.5]);
    }
}

fn check(frame: &Frame, tier: ItemSet) {
    assert_eq!(frame.explorer.item_set, tier);
    let patch = frame.patches.iter().find(|p| p.x == 0 && p.z == 0).unwrap();
    let mut count = 0;
    for ([x, y, z], b) in poses() {
        let expected = if tier.supports_corals() {
            b
        } else if b.is_waterlogged() {
            Block::Water
        } else if b.is_solid() {
            Block::Stone
        } else {
            Block::TallGrass
        };
        let offset = ((y * 16 + z) * 16 + x) as u16;
        let found = patch.cells.iter().find(|p| p.0 == offset).unwrap().1;
        assert_eq!(found, expected.state_id(), "{b:?}, {tier:?}");
        count += 1;
    }
    assert_eq!(count, 130);
}

#[test]
fn reef_pose_projection_is_recipient_local_and_survives_reopening_the_world() -> Result<()> {
    assert_eq!(CORAL_PROTOCOL, GLOW_SQUID_PROTOCOL | (1 << 11));
    assert_eq!(
        crate::previous_protocol(CORAL_PROTOCOL),
        Some(GLOW_SQUID_PROTOCOL)
    );
    let id = [71; 32];
    let root = tempfile::tempdir()?;
    let previous = previous_landscape(root.path(), 49)?;
    let mut r = Realm::open(root.path(), "49", Some(&previous))?;
    r.join(id, "Reader".into(), 2)?;
    stock(&mut r);
    let prior = crate::wire::item_set(GLOW_SQUID_PROTOCOL);
    assert_eq!(prior, ItemSet::GlowSquid);
    r.check_legacy(&id, prior)?;
    let mut old = r
        .frame(&id, &mut Baseline::default())?
        .with_protocol(GLOW_SQUID_PROTOCOL);
    let mut warned = false;
    old.legacy_view(prior, &mut warned);
    assert!(warned);
    check(&old, prior);
    check(&r.frame(&id, &mut Baseline::default())?, ItemSet::Current);
    for (_, block) in poses() {
        let held = placement::pick(block).unwrap();
        r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(held);
        assert!(r.check_legacy(&id, prior).is_err());
        r.check_legacy(&id, ItemSet::Current)?;
    }
    r.checkpoint().write()?;
    drop(r);
    let mut reopened = Realm::open(root.path(), "49", None)?;
    reopened.join(id, "Reader".into(), 2)?;
    reopened
        .online
        .get_mut(&id)
        .unwrap()
        .relocate([8.5, 116., 8.5]);
    assert!(reopened.check_legacy(&id, prior).is_err());
    let frame = reopened.frame(&id, &mut Baseline::default())?;
    check(&frame, ItemSet::Current);
    assert_eq!(
        frame.explorer.pack.items.belt[0],
        Some(Stack {
            meta: 9,
            ..Stack::one(217)
        })
    );
    Ok(())
}

#[test]
fn reef_landing_cues_are_append_only_and_recipient_local() -> Result<()> {
    use rustcraft_voxel::machines::{DeviceEvent, DeviceSound::*};
    assert_eq!(postcard::to_allocvec(&ChainFall)?, [21]);
    assert_eq!(postcard::to_allocvec(&CoralFall(false))?, [22, 0]);
    assert_eq!(postcard::to_allocvec(&CoralFall(true))?, [22, 1]);
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "14", None)?;
    let id = [29; 32];
    realm.join(id, "Cove".into(), 1)?;
    for tier in [
        ItemSet::Original,
        ItemSet::Hoppers,
        ItemSet::Inscriptions,
        ItemSet::GlowSquid,
        ItemSet::Current,
    ] {
        let mut frame = realm.frame(&id, &mut Baseline::default())?;
        let cues = [Lever(true), ChainFall, CoralFall(false), CoralFall(true)];
        frame.devices = cues
            .map(|sound| DeviceEvent {
                tick: frame.simulation_clock,
                at: [0; 3],
                sound,
            })
            .to_vec();
        let mut warned = false;
        frame.legacy_view(tier, &mut warned);
        let expected = match tier {
            ItemSet::Current => 4,
            ItemSet::Inscriptions | ItemSet::GlowSquid => 2,
            _ => 1,
        };
        let decoded: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
        assert_eq!(
            decoded
                .devices
                .iter()
                .map(|device| device.sound)
                .collect::<Vec<_>>(),
            cues[..expected]
        );
    }
    Ok(())
}

#[test]
fn reef_earlier_readers_cannot_edit_drain_or_select_any_new_pose() {
    let mut w = World::new(29);
    let life = Life::default();
    let mut actor = Explorer::default();
    let site = [1, 115, 0];
    let back = [1, 115, -1];
    let mut aim = Aim {
        feet: [1.5, 114., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: true,
    };
    w.set(1, 115, -1, Block::Stone);
    for (_, b) in poses() {
        w.set(1, 115, 0, b);
        for tier in [
            ItemSet::Original,
            ItemSet::Garden,
            ItemSet::Inscriptions,
            ItemSet::GlowSquid,
            ItemSet::Current,
        ] {
            actor.item_set = tier;
            aim.hit = Some((site, back));
            for cmd in [
                Command::Use,
                Command::RepeatUse,
                Command::Attack,
                Command::PickBlock,
            ] {
                let (mine, cmd) = legacy::action(&life, &actor, &w, &aim, true, Some(cmd));
                assert_eq!(
                    (mine, cmd.is_some()),
                    (tier.supports_corals(), tier.supports_corals())
                );
            }
            aim.hit = Some((back, site));
            for id in [326, 327, rustcraft_survival::fish::REEF_BUCKET] {
                actor.pack.items.belt[0] = Some(Stack::one(id));
                let (_, cmd) = legacy::action(&life, &actor, &w, &aim, false, Some(Command::Use));
                assert_eq!(cmd.is_some(), tier.supports_corals());
            }
        }
    }
    let mut count = 0;
    for (index, stack, _) in creative::search("").filter(|(_, s, _)| s.is_coral()) {
        actor.item_set = ItemSet::GlowSquid;
        assert!(actor.item_set.palette(usize::from(index)).is_none());
        let (_, cmd) = legacy::action(
            &life,
            &actor,
            &w,
            &aim,
            false,
            Some(Command::CreativeSlot(index)),
        );
        assert!(cmd.is_none(), "{stack:?}");
        count += 1;
    }
    assert_eq!(count, 30);
}

#[tokio::test]
async fn reef_current_and_glow_peers_receive_every_pose_over_quic_and_websocket() -> Result<()> {
    let root = tempfile::tempdir()?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        seed: "49".into(),
        folder: root.path().join("reef"),
        import: Some(previous_landscape(root.path(), 49)?),
        capacity: 4,
        code: String::new(),
        name: "Reef".into(),
        lan: false,
    };
    let host = RunningHost::start_with_web(
        config,
        Default::default(),
        true,
        Default::default(),
        Some("127.0.0.1:0".parse()?),
    )
    .await?;
    let (mut quic, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Diver",
        root.path(),
    )
    .await?;
    let (mut older, _) = Client::connect_version(
        Target::direct(host.address, String::new()),
        &root.path().join("old"),
        GLOW_SQUID_PROTOCOL,
    )
    .await?;
    let mut web = horse_tests::join(&host, 73, "Watcher", CORAL_PROTOCOL).await?;
    let mut old_web = horse_tests::join(&host, 74, "Visitor", GLOW_SQUID_PROTOCOL).await?;
    host.with_realm(stock).await;
    let req = || Request {
        input: Input::default(),
        chat: None,
    };
    check(&quic.exchange(Input::default()).await?, ItemSet::Current);
    check(&older.exchange(Input::default()).await?, ItemSet::GlowSquid);
    check(
        &browser::exchange_version(&mut web, req(), CORAL_PROTOCOL).await?,
        ItemSet::Current,
    );
    check(
        &browser::exchange_version(&mut old_web, req(), GLOW_SQUID_PROTOCOL).await?,
        ItemSet::GlowSquid,
    );
    drop((web, old_web, quic, older));
    host.shutdown().await
}
