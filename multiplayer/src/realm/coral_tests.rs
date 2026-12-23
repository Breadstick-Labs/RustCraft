//! Waterlogging and attachments survive a full snapshot.
use super::*;
use crate::{
    Request,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{Stack, creative, placement};
use rustcraft_voxel::Block;

/// Exercise current joins on saved pre-reef terrain.
pub(super) fn previous_landscape(dir: &std::path::Path, seed: u64) -> Result<std::path::PathBuf> {
    let source = dir.join("pre-reef.rcvox");
    World::with_generator(seed, rustcraft_voxel::Generator::LushCaves).save(&source)?;
    Ok(source)
}

#[test]
fn reef_generator_and_structure_setting_survive_reload() -> Result<()> {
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

fn check(frame: &Frame) {
    let patch = frame.patches.iter().find(|p| p.x == 0 && p.z == 0).unwrap();
    let mut count = 0;
    for ([x, y, z], b) in poses() {
        let offset = ((y * 16 + z) * 16 + x) as u32;
        let found = patch.cells.iter().find(|p| p.0 == offset).unwrap().1;
        assert_eq!(found, b.state_id(), "{b:?}");
        count += 1;
    }
    assert_eq!(count, 130);
}

#[test]
fn reef_poses_and_held_item_survive_reopening_the_world() -> Result<()> {
    let id = [71; 32];
    let root = tempfile::tempdir()?;
    let previous = previous_landscape(root.path(), 49)?;
    let mut r = Realm::open(root.path(), "49", Some(&previous))?;
    r.join(id, "Reader".into(), 2)?;
    stock(&mut r);
    check(&r.frame(&id, &mut Baseline::default())?);
    let (_, block) = poses().last().unwrap();
    r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = placement::pick(block);
    r.checkpoint().write()?;
    drop(r);
    let mut reopened = Realm::open(root.path(), "49", None)?;
    reopened.join(id, "Reader".into(), 2)?;
    reopened
        .online
        .get_mut(&id)
        .unwrap()
        .relocate([8.5, 116., 8.5]);
    let frame = reopened.frame(&id, &mut Baseline::default())?;
    check(&frame);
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
fn reef_landing_cues_round_trip_through_the_frame() -> Result<()> {
    use rustcraft_voxel::{
        machines::{DeviceEvent, DeviceSound::*},
        wood::Sound,
    };
    assert_eq!(postcard::to_allocvec(&ChainFall)?, [21]);
    assert_eq!(postcard::to_allocvec(&CoralFall(false))?, [22, 0]);
    assert_eq!(postcard::to_allocvec(&CoralFall(true))?, [22, 1]);
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "14", None)?;
    let id = [29; 32];
    realm.join(id, "Cove".into(), 1)?;
    let mut frame = realm.frame(&id, &mut Baseline::default())?;
    let cues = [
        Lever(true),
        BeamFall(Sound::Bamboo),
        ChainFall,
        CoralFall(false),
        CoralFall(true),
    ];
    frame.devices = cues
        .map(|sound| DeviceEvent {
            tick: frame.simulation_clock,
            at: [0; 3],
            sound,
        })
        .to_vec();
    let decoded: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
    assert_eq!(
        decoded
            .devices
            .iter()
            .map(|device| device.sound)
            .collect::<Vec<_>>(),
        cues
    );
    Ok(())
}

#[test]
fn reef_creative_inventory_includes_every_pickable_pose() {
    let coral: Vec<_> = creative::search("")
        .filter(|(_, s, _)| s.is_coral())
        .map(|(_, s, _)| (s.id, s.meta))
        .collect();
    assert_eq!(coral.len(), 30);
    for (_, block) in poses() {
        let held = placement::pick(block).unwrap();
        assert!(coral.contains(&(held.id, held.meta)), "{block:?}");
    }
}

#[tokio::test]
async fn reef_current_peers_receive_every_pose_over_quic_and_websocket() -> Result<()> {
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
    let mut web = horse_tests::join(&host, 73, "Watcher").await?;
    host.with_realm(stock).await;
    let req = Request {
        input: Input::default(),
        chat: None,
    };
    check(&quic.exchange(Input::default()).await?);
    check(&browser::exchange(&mut web, req).await?);
    drop((web, quic));
    host.shutdown().await
}
