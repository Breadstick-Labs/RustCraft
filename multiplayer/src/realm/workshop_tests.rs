//! One cross-border fixture, replayed with local ticks and over both protocols.
use super::*;
use crate::{
    Request, Welcome, backup_world,
    client::{Client, Target},
    host::{Config, RunningHost},
    restore_world,
};
use rustcraft_survival::life::Body;
use rustcraft_voxel::Block;

const NEAR: [f32; 3] = [0.5, 110., 0.5];
const LAMP: [i32; 3] = [1, 110, 4];
const SOURCE: [i32; 3] = [-2, 110, 1];

fn workshop() -> Layer {
    let mut world = World::new(64);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    for x in -3..=6 {
        for z in 0..=6 {
            for y in 109..=124 {
                let b = if y == 109 || y == 110 && z <= 2 && (z != 1 || x == -3 || x == 6) {
                    Block::Stone
                } else {
                    Block::Air
                };
                world.set(x, y, z, b);
            }
        }
    }
    for (x, b) in [
        (-2, Block::StoneButton),
        (-1, Block::RedstoneWire),
        (0, Block::Repeater),
        (1, Block::Tideglass),
    ] {
        world.set(x, 110, 4, b);
        life.machines
            .edit(&mut world, [x, 110, 4], [1., 0., 0.], [0, -1, 0]);
    }
    for (y, b) in [
        (120, Block::Stone),
        (121, Block::Sand),
        (122, Block::Gravel),
        (123, Block::Sand),
    ] {
        world.set(0, y, 6, b);
    }
    life.change(&mut world, SOURCE, Block::Water);
    for _ in 0..20 {
        life.tick(&mut world, &[NEAR]);
        life.take_changes();
    }
    assert_eq!(world.get(2, 110, 1), Block::FlowingWater);
    life.change(&mut world, SOURCE, Block::Stone);
    life.change(&mut world, [0, 120, 6], Block::Air);
    assert!(life.machines.interact(&mut world, [-2, 110, 4], life.time));
    Layer::new(world, life)
}

#[derive(Debug, PartialEq)]
struct Observation {
    lamp: Block,
    water: Vec<Block>,
    stack: Vec<Block>,
    falling: usize,
    drops: usize,
}

fn observe(w: &mut World, entities: &[rustcraft_survival::life::Entity]) -> Observation {
    Observation {
        lamp: w.get(LAMP[0], LAMP[1], LAMP[2]),
        water: (-2..=5).map(|x| w.get(x, 110, 1)).collect(),
        stack: (110..=123).map(|y| w.get(0, y, 6)).collect(),
        falling: entities
            .iter()
            .filter(|e| matches!(e.body, Body::FallingBlock { .. }))
            .count(),
        drops: entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(_)))
            .count(),
    }
}

fn tick(layer: &mut Layer) -> Observation {
    layer.life.tick(&mut layer.world, &[NEAR]);
    layer.life.take_changes();
    observe(&mut layer.world, &layer.life.visible(NEAR))
}

fn replay(w: &mut World, frame: Frame, expected: &BTreeMap<u64, Observation>) -> u64 {
    for patch in frame.patches {
        let cells: Vec<_> = patch
            .cells
            .into_iter()
            .map(|(i, b)| (i, Block::from_state_id(b).unwrap()))
            .collect();
        assert!(w.apply_edits(
            ChunkPos {
                x: patch.x,
                z: patch.z
            },
            &cells
        ));
    }
    let time = frame.simulation_clock;
    assert_eq!(
        observe(w, &frame.entities),
        expected[&time.min(140)],
        "tick {time}"
    );
    time
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn recovered_workshop_matches_solo_and_web_and_native_observers() -> Result<()> {
    let mut solo = workshop();
    let mut expected = BTreeMap::new();
    for time in 21..=140 {
        let view = tick(&mut solo);
        if expected
            .last_key_value()
            .is_none_or(|(_, last)| *last != view)
        {
            println!("tick {time}: {view:?}");
        }
        expected.insert(time, view);
    }
    assert_eq!(expected[&23].lamp, Block::Tideglass15);
    assert!(expected[&26].falling > 0);
    let end = &expected[&140];
    assert_eq!(end.lamp, Block::Tideglass);
    assert_eq!(end.water[0], Block::Stone);
    assert!(end.water[1..].iter().all(|&b| b == Block::Air));
    assert_eq!(&end.stack[..3], &[Block::Sand, Block::Gravel, Block::Sand]);
    assert!(end.stack[3..].iter().all(|&b| b == Block::Air));
    assert_eq!((end.falling, end.drops), (0, 0));

    let root = tempfile::tempdir()?;
    let backup = root.path().join("snapshot");
    let saved = root.path().join("original");
    let restored = root.path().join("recovered");
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        seed: "64".into(),
        folder: saved.clone(),
        import: None,
        capacity: 2,
        code: String::new(),
        name: "Gauge".into(),
        lan: false,
    };
    let key = ed25519_dalek::SigningKey::from_bytes(&[42; 32]);
    let host = RunningHost::start(config.clone()).await?;
    host.with_realm(|realm| {
        let mut layer = workshop();
        for time in 21..=26 {
            layer.world.unload(ChunkPos { x: 0, z: 0 });
            assert_eq!(tick(&mut layer), expected[&time]);
        }
        // Give the returning browser player a view across the test platform.
        let mut observer = Player::in_world(&layer.world);
        observer.relocate([-2.5, 110., 6.5]);
        observer.pitch = -0.31;
        realm
            .offline
            .insert(key.verifying_key().to_bytes(), observer);
        realm.layers.insert(Dimension::Overworld, layer);
    })
    .await;
    host.shutdown().await?;
    backup_world(&saved, &backup)?;
    restore_world(&backup, &restored)?;
    let host = RunningHost::start_with_web(
        Config {
            folder: restored,
            ..config
        },
        Default::default(),
        true,
        Default::default(),
        Some("127.0.0.1:0".parse()?),
    )
    .await?;
    let url = format!("ws://{}", host.web_address.unwrap());
    let ((mut web, welcome), (mut native, arrival)) = tokio::try_join!(
        browser::join(&url, &key, "Browser", ""),
        Client::connect(
            Target::direct(host.address, String::new()),
            "Local",
            root.path()
        )
    )?;
    ensure!(matches!(welcome, Welcome::Ready(_)));
    let mut web_map = World::with_generator(arrival.seed, arrival.generator);
    let mut native_map = World::with_generator(arrival.seed, arrival.generator);
    let mut saw_lit = false;
    loop {
        let (a, b) = tokio::try_join!(
            browser::exchange(
                &mut web,
                Request {
                    input: Input::default(),
                    chat: None
                }
            ),
            native.exchange(Input::default())
        )?;
        let first = replay(&mut web_map, a, &expected);
        let second = replay(&mut native_map, b, &expected);
        saw_lit |= web_map.get(1, 110, 4) == Block::Tideglass15;
        if first.min(second) >= 100 {
            break;
        }
    }
    assert!(saw_lit);
    host.shutdown().await?;
    if std::env::var_os("RUSTCRAFT_WORKSHOP_BROWSER").is_some() {
        let folder = root.path().join("chromium");
        restore_world(&backup, &folder)?;
        let map = World::with_generator(arrival.seed, arrival.generator);
        check_browser(&folder, map, &expected)?;
    }
    Ok(())
}

// Optional release check. Replay only frames received by the actual WebAssembly
// client. It can sample fewer than 20 frames per second on software graphics.
fn check_browser(
    folder: &std::path::Path,
    mut map: World,
    expected: &BTreeMap<u64, Observation>,
) -> Result<()> {
    let status = std::process::Command::new("node")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../site"))
        .args([
            "node_modules/@playwright/test/cli.js",
            "test",
            "game.spec.js",
            "-g",
            "private dedicated",
        ])
        .env("RUSTCRAFT_TEST_WORKSHOP", folder)
        .status()?;
    ensure!(
        status.success(),
        "Browser did not complete the workshop run"
    );
    let messages: Vec<Vec<u8>> =
        serde_json::from_reader(std::fs::File::open(folder.join("frames.json"))?)?;
    let mut ticks = Vec::new();
    let mut saw_motion = false;
    for bytes in &messages {
        let frame: Frame = postcard::from_bytes(bytes)?;
        let time = replay(&mut map, frame, expected);
        let view = &expected[&time.min(140)];
        saw_motion |= view.lamp == Block::Tideglass15 && view.falling > 0;
        ticks.push(time);
    }
    println!("Chromium observed ticks {ticks:?}");
    ensure!(saw_motion && ticks.last().is_some_and(|&t| t >= 100));
    Ok(())
}
