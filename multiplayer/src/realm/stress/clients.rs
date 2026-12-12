use super::*;
use crate::wire::Patch;
use rustcraft_survival::life::Body;
use std::{io::Write, net::SocketAddr, path::Path};
use tokio::task::JoinSet;

mod dedicated;

// Optionally retain one observer's actual wire patches for a separate run
// through native terrain workers. No disk I/O during measurement.
#[derive(serde::Serialize)]
struct Recording {
    seed: u64,
    generator: rustcraft_voxel::Generator,
    scenario: Scenario,
    scale: i32,
    clients: usize,
    frames: Vec<(u64, Vec<Patch>)>,
}

struct Observer {
    // Keep the connection alive until even the slowest observer has caught up.
    _client: Client,
    world: World,
    exchanges: Vec<Duration>,
    skipped: u64,
    cells: usize,
    heads: usize,
    peak_entities: usize,
    moving_mob: bool,
    drain: u64,
    recording: Option<Recording>,
}

impl Observer {
    async fn run(
        mut client: Client,
        arrival: Arrival,
        count: usize,
        start: u64,
        ticks: u64,
        mut recording: Option<Recording>,
    ) -> Result<Self> {
        let mut world = World::with_generator(arrival.seed, arrival.generator);
        let mut exchanges = Vec::new();
        let (mut previous, mut skipped, mut cells, mut heads, mut peak_entities) =
            (start, 0, 0, 0, 0);
        let mut origins = HashMap::new();
        let mut moving_mob = false;
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        loop {
            let input = Input {
                yaw: (previous % 100) as f32 * 0.05,
                jump: previous % 20 < 3,
                ..Input::default()
            };
            let sent = Instant::now();
            let frame = client.exchange(input).await?;
            let elapsed = sent.elapsed();
            ensure!(
                frame.tick > previous && frame.player.valid(),
                "invalid player or stalled clock"
            );
            ensure!(frame.player.yaw == input.yaw, "unacknowledged input");
            ensure!(
                frame.peers.len() + 1 == count
                    && frame
                        .peers
                        .iter()
                        .all(|p| p.feet.iter().all(|c| c.is_finite())),
                "missing or invalid peer"
            );
            let tick = frame.tick - start;
            if previous < start + ticks {
                exchanges.push(elapsed);
                skipped += frame.tick - previous - 1;
            }
            previous = frame.tick;
            low = low.min(frame.player.feet[1]);
            high = high.max(frame.player.feet[1]);
            peak_entities = peak_entities.max(frame.entities.len());
            for e in frame.entities {
                ensure!(
                    e.at.iter().all(|v| v.is_finite()),
                    "invalid entity position"
                );
                if matches!(e.body, Body::Creature(_)) {
                    moving_mob |= *origins.entry(e.id).or_insert(e.at) != e.at;
                }
            }
            if tick > ticks && frame.patches.is_empty() {
                ensure!(high - low > 0.5, "player physics did not advance");
                return Ok(Self {
                    _client: client,
                    world,
                    exchanges,
                    skipped,
                    cells,
                    heads,
                    peak_entities,
                    moving_mob,
                    drain: tick - ticks,
                    recording,
                });
            }
            ensure!(tick <= ticks + 100, "replication did not drain");
            for patch in &frame.patches {
                let pos = ChunkPos {
                    x: patch.x,
                    z: patch.z,
                };
                let mut edits = Vec::with_capacity(patch.cells.len());
                for &(index, value) in &patch.cells {
                    let block = *Block::ALL
                        .get(value as usize)
                        .context("invalid block on the wire")?;
                    heads += usize::from(block == Block::PistonHead);
                    edits.push((index, block));
                }
                cells += edits.len();
                ensure!(world.apply_edits(pos, &edits), "invalid cell index");
            }
            if let Some(trace) = &mut recording {
                trace.frames.push((tick, frame.patches));
            }
        }
    }

    fn verify(&self, expected: &World, scenario: Scenario) {
        assert_eq!(
            self.world.edited_positions().count(),
            expected.edited_positions().count()
        );
        for pos in expected.edited_positions() {
            assert!(
                self.world.column_edits(pos).eq(expected.column_edits(pos)),
                "diverged at {pos:?}"
            );
        }
        if matches!(scenario, Scenario::Spawners | Scenario::Mixed) {
            assert!(self.moving_mob && self.peak_entities == 512);
        }
        if matches!(
            scenario,
            Scenario::Clock | Scenario::Harvest | Scenario::Mixed
        ) {
            assert!(self.heads > 0, "client saw no moving machinery");
        }
    }
}

async fn connect(
    root: &Path,
    count: usize,
    address: SocketAddr,
    fingerprint: [u8; 32],
) -> Result<Vec<(Client, Arrival)>> {
    let mut clients = Vec::new();
    for i in 0..count {
        let target = Target {
            address,
            fingerprint: Some(fingerprint),
            ticket: vec![],
            code: String::new(),
        };
        clients.push(
            Client::connect(target, &format!("Builder{i}"), &root.join(i.to_string())).await?,
        );
    }
    Ok(clients)
}

async fn play(
    clients: Vec<(Client, Arrival)>,
    start: u64,
    ticks: u64,
    mut recording: Option<Recording>,
) -> Result<Vec<Observer>> {
    let count = clients.len();
    let mut tasks = JoinSet::new();
    for (client, arrival) in clients {
        tasks.spawn(Observer::run(
            client,
            arrival,
            count,
            start,
            ticks,
            recording.take(),
        ));
    }
    let mut observers = Vec::new();
    while let Some(result) = tasks.join_next().await {
        observers.push(result??);
    }
    Ok(observers)
}

pub(super) async fn run(scenario: Scenario) -> Result<()> {
    let count = setting("RUSTCRAFT_STRESS_CLIENTS", 8, 2..=32);
    let prepared = fixture(scenario);
    let ticks = prepared.1.ticks as u64;
    let root = tempfile::tempdir()?;
    let folder = root.path().join("host");
    let cfg = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        lan: false,
        import: None,
        name: "Stress".into(),
        seed: SEED.to_string(),
        folder: folder.clone(),
        capacity: count as u32,
        code: String::new(),
    };
    let host = RunningHost::start_with_rules(cfg, Mode::Creative, false).await?;
    let clients = connect(root.path(), count, host.address, host.fingerprint).await?;
    let traces = std::env::var_os("RUSTCRAFT_STRESS_TRACES");
    let recording = traces.as_ref().map(|_| Recording {
        seed: SEED,
        generator: prepared.0.world.generator(),
        scenario,
        scale: prepared.1.scale,
        clients: count,
        frames: Vec::new(),
    });
    let start = host.with_realm(|realm| realm.install(prepared)).await;
    let observers = play(clients, start, ticks, recording).await?;
    let mut trial = host.with_realm(|r| r.trial.take().unwrap()).await;
    assert_eq!(trial.samples.len(), ticks as usize);
    assert_eq!(host.player_names().await.len(), count);
    host.shutdown().await?;
    let mut reopened = Realm::open(&folder, "ignored", None)?;
    assert_eq!(reopened.offline.len(), count);
    let layer = reopened.layers.get_mut(&Dimension::Overworld).unwrap();
    let tps = (ticks - 1) as f64 / trial.wall.as_secs_f64();
    let server = timing(&mut trial.samples);
    let mut responses: Vec<_> = observers
        .iter()
        .flat_map(|o| o.exchanges.iter().copied())
        .collect();
    let latency = timing(&mut responses);
    let drain = observers.iter().map(|o| o.drain).max().unwrap();
    let smooth = server.over_50_ms == 0
        && latency.p99_ms <= 75.
        && latency.max_ms <= 150.
        && tps >= 19.5
        && drain <= 5;
    let result = serde_json::json!({
        "scenario":scenario,"clients":count,"scale":trial.build.scale,"seed":SEED,"work":trial.build.work,"tick":server,
        "tps":(tps*100.).round()/100., "exchange":latency,"smooth":smooth,
        "max_skipped":observers.iter().map(|o| o.skipped).max(),
        "max_drain_ticks":drain,
        "patch_cells":observers.iter().map(|o| o.cells).sum::<usize>(),
        "checkpoint_bytes":std::fs::metadata(folder.join("level.rcnet"))?.len(),
    });
    trial.build.verify(&mut layer.world);
    for observer in observers {
        observer.verify(&layer.world, scenario);
        if let (Some(folder), Some(trace)) = (&traces, observer.recording) {
            let path = Path::new(folder).join(format!("{scenario:?}.json"));
            let mut out = std::io::BufWriter::new(std::fs::File::create_new(path)?);
            serde_json::to_writer(&mut out, &trace)?;
            out.flush()?;
        }
    }
    println!("STRESS {result}");
    if setting("RUSTCRAFT_STRESS_STRICT", 0, 0..=1) == 1 {
        ensure!(smooth, "missed server or client performance target");
    }
    Ok(())
}
