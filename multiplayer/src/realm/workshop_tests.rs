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
const OUTPUT: [i32; 3] = [1, 110, 4];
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
    // Save a partly served cake as well. Older protocols cannot decode
    // its state. Compare the patch sent to each kind of client.
    world.set(0, 110, 3, Block::cake(3));
    for (x, b) in [
        (-2, Block::StoneButton),
        (-1, Block::RedstoneWire),
        (0, Block::Repeater),
        (1, Block::RedstoneWire),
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
    // Keep a second, independent stream running during recovery. The wheat
    // and seeds are in motion at the checkpoint and must remain in sync.
    for x in -3..=6 {
        for z in 9..=11 {
            let wall = z != 10 || x == -3 || x == 6;
            world.set(
                x,
                109,
                z,
                if x == 1 && z == 10 {
                    Block::Farmland
                } else {
                    Block::Stone
                },
            );
            world.set(x, 110, z, if wall { Block::Stone } else { Block::Air });
        }
    }
    world.set(1, 111, 11, Block::PlacedSpruceLeaves);
    assert!(
        life.environment
            .plant(&mut world, 0, [1, 110, 10], Block::Wheat)
    );
    for _ in 0..4 {
        assert!(life.environment.fertilize(&mut world, [1, 110, 10]));
        if world.get(1, 110, 10) == Block::Wheat {
            break;
        }
    }
    assert_eq!(world.get(1, 110, 10), Block::Wheat);
    life.change(&mut world, [-2, 110, 10], Block::Water);
    life.change(&mut world, SOURCE, Block::Water);
    for _ in 0..20 {
        life.tick(&mut world, &[NEAR]);
        life.take_changes();
    }
    assert_eq!(world.get(2, 110, 1), Block::WaterFlow4);
    life.change(&mut world, SOURCE, Block::Stone);
    life.change(&mut world, [0, 120, 6], Block::Air);
    assert!(life.machines.interact(&mut world, [-2, 110, 4], life.time));
    Layer::new(world, life)
}

#[derive(Debug, PartialEq)]
struct Observation {
    repeater: Block,
    output: Block,
    cake: Block,
    water: Vec<Block>,
    stack: Vec<Block>,
    falling: usize,
    drops: usize,
    field: Vec<Block>,
    harvest: Vec<(u16, [f32; 3])>,
    hedge: Block,
}

fn observe(w: &mut World, entities: &[rustcraft_survival::life::ActorView]) -> Observation {
    Observation {
        repeater: w.get(0, 110, 4),
        output: w.get(OUTPUT[0], OUTPUT[1], OUTPUT[2]),
        cake: w.get(0, 110, 3),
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
        field: (-2..=5).map(|x| w.get(x, 110, 10)).collect(),
        harvest: entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) if matches!(s.id, 295 | 296) => Some((s.id, e.at)),
                _ => None,
            })
            .collect(),
        hedge: w.get(1, 111, 11),
    }
}

fn tick(layer: &mut Layer) -> Observation {
    layer.life.tick(&mut layer.world, &[NEAR]);
    layer.life.take_changes();
    observe(&mut layer.world, &layer.life.visible(NEAR))
}

// Feed the default socket test and actual Chromium captures through the
// same decoder. Web packets carry a codec tag and may contain an LZ4 scene.
fn replay_wire(w: &mut World, packet: &[u8], expected: &BTreeMap<u64, Observation>) -> Result<u64> {
    let frame = Frame::from_web_packet(packet)?;
    let viewer = frame.player;
    // The returning player's status survived a backup, restore and the
    // wire format. This player is online for less than 30 seconds here.
    assert!(
        frame
            .explorer
            .condition_label()
            .is_some_and(|label| label.starts_with("Hunger "))
    );
    let time = replay(w, frame, expected);
    let target = viewer.target(w).expect("returning player has a target");
    assert_eq!(target.cell.to_array(), OUTPUT, "wire at tick {time}");
    Ok(time)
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
    assert_eq!(expected[&23].repeater, Block::PoweredRepeaterEast);
    assert_eq!(expected[&23].output, Block::LitWire);
    assert!(expected[&26].falling > 0);
    let end = &expected[&140];
    assert_eq!(end.repeater, Block::RepeaterEast);
    assert_eq!(end.output, Block::RedstoneWire);
    assert_eq!(end.cake.cake_slices(), Some(3));
    assert_eq!(end.water[0], Block::Stone);
    assert!(end.water[1..].iter().all(|&b| b == Block::Air));
    assert_eq!(&end.stack[..3], &[Block::Sand, Block::Gravel, Block::Sand]);
    assert!(end.stack[3..].iter().all(|&b| b == Block::Air));
    assert_eq!((end.falling, end.drops), (0, 2));
    assert_eq!(end.hedge, Block::PlacedSpruceLeaves);
    assert_eq!(end.field, (0..=7).map(Block::water).collect::<Vec<_>>());
    assert_eq!(expected[&26].harvest.len(), 2);
    for id in [295, 296] {
        let x = |t| {
            expected[&t]
                .harvest
                .iter()
                .find(|(i, _)| *i == id)
                .unwrap()
                .1[0]
        };
        assert!(x(26) < x(60) && x(60) < x(140));
        assert!((5.75..6.).contains(&x(140)));
    }

    let root = tempfile::tempdir()?;
    let backup = root.path().join("snapshot");
    let saved = root.path().join("original");
    let restored = root.path().join("recovered");
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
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
        // Aim at the center of the wire, within reach from the test platform.
        let mut observer = Player::in_world(&layer.world);
        observer.relocate([-2.5, 110., 6.5]);
        observer.yaw = 4_f32.atan2(2.);
        observer.pitch = (-1.59_f32).atan2(20_f32.sqrt());
        realm
            .offline
            .insert(key.verifying_key().to_bytes(), observer);
        let guest = realm
            .explorers
            .entry(key.verifying_key().to_bytes())
            .or_default();
        guest.gear.effects.push(rustcraft_survival::alchemy::Dose {
            effect: rustcraft_survival::alchemy::Effect::Hunger,
            ticks: 600,
            amplifier: 0,
            splash: false,
        });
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
    let Welcome::Ready(saved) = welcome else {
        anyhow::bail!("browser could not rejoin the workshop")
    };
    let mut web_map = World::with_generator(arrival.seed, arrival.generator);
    let mut native_map = World::with_generator(arrival.seed, arrival.generator);
    let mut saw_lit = false;
    loop {
        let (a, b) = tokio::try_join!(
            browser::exchange_packet(
                &mut web,
                Request {
                    input: Input {
                        yaw: saved.player.yaw,
                        pitch: saved.player.pitch,
                        ..Default::default()
                    },
                    chat: None
                }
            ),
            native.exchange(Input::default())
        )?;
        let first = replay_wire(&mut web_map, &a, &expected)?;
        let second = replay(&mut native_map, b, &expected);
        saw_lit |= web_map.get(1, 110, 4) == Block::LitWire;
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
        let time = replay_wire(&mut map, bytes, expected)?;
        let view = &expected[&time.min(140)];
        saw_motion |= view.output == Block::LitWire && view.falling > 0;
        ticks.push(time);
    }
    println!("Chromium observed ticks {ticks:?}");
    ensure!(saw_motion && ticks.is_sorted() && ticks.last().is_some_and(|&t| t >= 100));
    Ok(())
}
