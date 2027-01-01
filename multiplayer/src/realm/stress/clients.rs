use super::*;
use crate::wire::{Patch, Request, Welcome};
use rustcraft_survival::life::Body;
use std::{io::Write, net::SocketAddr, path::Path};
use tokio::{task::JoinSet, time::timeout};

use crate::realm::browser;
mod dedicated;

#[derive(Clone, Copy)]
struct Players {
    total: usize,
    web: usize,
}

impl Players {
    fn settings() -> Self {
        let total = setting(
            "RUSTCRAFT_STRESS_CLIENTS",
            8,
            2..=crate::MAX_PLAYERS as usize,
        );
        let web = setting("RUSTCRAFT_STRESS_WEB_CLIENTS", 0, 0..=total);
        Self { total, web }
    }
}

#[derive(Clone, Copy)]
struct Listeners {
    address: SocketAddr,
    fingerprint: [u8; 32],
    web: Option<SocketAddr>,
}

enum Connection {
    Native(Box<Client>),
    Web(Box<browser::Browser>),
}

impl Connection {
    async fn exchange(&mut self, input: Input) -> Result<Frame> {
        match self {
            Self::Native(client) => client.exchange(input).await,
            Self::Web(socket) => {
                timeout(
                    Duration::from_secs(8),
                    browser::exchange(socket, Request { input, chat: None }),
                )
                .await?
            }
        }
    }
}

// Keep separate percentiles so a small group cannot hide behind the faster transport.
#[derive(Default)]
struct Responses {
    quic: Vec<Duration>,
    websocket: Vec<Duration>,
}

impl Responses {
    fn collect(&mut self, observer: &Observer) {
        let group = match &observer.client {
            Connection::Native(_) => &mut self.quic,
            Connection::Web(_) => &mut self.websocket,
        };
        group.extend_from_slice(&observer.exchanges);
    }

    fn report(mut self) -> (serde_json::Value, bool) {
        let mut all = [self.quic.as_slice(), self.websocket.as_slice()].concat();
        let pooled = timing(&mut all);
        let mut report = serde_json::json!(pooled);
        let passes = |t: &Timing| t.p99_ms <= 75. && t.max_ms <= 150.;
        let mut smooth = passes(&pooled);
        for (name, samples) in [("quic", &mut self.quic), ("websocket", &mut self.websocket)] {
            if !samples.is_empty() {
                let stats = timing(samples);
                smooth &= passes(&stats);
                report[name] = serde_json::json!(stats);
            }
        }
        (report, smooth)
    }
}

// Each observer sends only after receiving its preceding reply. A tick
// that takes longer than the previous one can widen that interval even
// at 20 TPS. Compare matching samples, never subtract independent p99s.
fn paired_intervals<'a>(
    ready: &[Instant],
    clients: impl Iterator<Item = (&'a [Duration], u64)>,
) -> serde_json::Value {
    if ready.len() < 2 {
        return serde_json::Value::Null;
    }
    let limit = Duration::from_millis(75);
    let mut intervals: Vec<_> = ready.windows(2).map(|p| p[1] - p[0]).collect();
    let (mut sum, mut peak) = (Duration::ZERO, Duration::ZERO);
    let (mut pairs, mut excluded, mut late, mut both) = (0, 0, 0, 0);
    for (samples, skipped) in clients {
        if skipped != 0 || samples.len() != ready.len() {
            excluded += 1;
            continue;
        }
        // No preceding measured tick for the first exchange.
        for (&elapsed, &interval) in samples[1..].iter().zip(&intervals) {
            let difference = elapsed.abs_diff(interval);
            pairs += 1;
            sum += difference;
            peak = peak.max(difference);
            if elapsed > limit {
                late += 1;
                if interval > limit {
                    both += 1;
                }
            }
        }
    }
    let millis = |value: Duration| value.as_micros() as f64 / 1000.;
    serde_json::json!({
        "excluded_clients":excluded, "host_ready":timing(&mut intervals),
        "paired_exchanges":pairs, "mean_absolute_ms":sum.checked_div(pairs).map(millis),
        "max_absolute_ms":(pairs != 0).then(|| millis(peak)),
        "exchange_over_75_ms":late, "both_over_75_ms":both,
    })
}

#[test]
fn interval_pairs_ignore_the_first_exchange_and_never_align_a_skipped_tick() {
    let start = Instant::now();
    let ms = Duration::from_millis;
    let ready = [start, start + ms(80), start + ms(130)];
    let samples = [ms(500), ms(81), ms(82)];
    let clients = [(samples.as_slice(), 0), (&samples[..2], 1)];
    let report = paired_intervals(&ready, clients.into_iter());
    assert_eq!(report["excluded_clients"], 1);
    assert_eq!(report["exchange_over_75_ms"], 2);
    assert_eq!(report["both_over_75_ms"], 1);
    assert_eq!(report["paired_exchanges"], 2);
    assert_eq!(report["mean_absolute_ms"], 16.5);
    assert_eq!(report["max_absolute_ms"], 32.);
    let empty = paired_intervals(&ready, clients.into_iter().skip(1));
    assert!(empty["mean_absolute_ms"].is_null());
    assert!(empty["max_absolute_ms"].is_null());
}

#[test]
fn a_small_slow_transport_cannot_pass_on_pooled_percentiles() {
    let mut samples = Responses {
        quic: vec![Duration::from_millis(50); 200],
        websocket: vec![Duration::from_millis(50); 9],
    };
    samples.websocket.push(Duration::from_millis(90));
    let (report, smooth) = samples.report();
    assert_eq!(report["p99_ms"], 50.);
    assert_eq!(report["quic"]["p99_ms"], 50.);
    assert_eq!(report["websocket"]["p99_ms"], 90.);
    assert!(!smooth);
}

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
    client: Connection,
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

fn verify_terrain(actual: &World, expected: &World) {
    assert_eq!(actual.seed(), expected.seed());
    assert_eq!(actual.generator(), expected.generator());
    assert_eq!(
        actual.edited_positions().count(),
        expected.edited_positions().count()
    );
    for pos in expected.edited_positions() {
        assert!(
            actual.column_edits(pos).eq(expected.column_edits(pos)),
            "diverged at {pos:?}"
        );
    }
}

impl Observer {
    async fn run(
        mut client: Connection,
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
                frame.peers.len() == (count - 1).min(crate::MAX_PEERS)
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
                    client,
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
                    heads += usize::from(block.is_piston_head());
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
        verify_terrain(&self.world, expected);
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
    players: Players,
    listeners: Listeners,
) -> Result<Vec<(Connection, Arrival)>> {
    // A sequential ramp to 1024 can exceed the first player's normal
    // idle deadline. Model small waves of joins without relaxing timeouts.
    let (ready, _) = tokio::sync::watch::channel(());
    let mut waiting = JoinSet::new();
    let mut park = |(i, (mut client, arrival)): (usize, (Connection, Arrival))| {
        let mut signal = ready.subscribe();
        waiting.spawn(async move {
            // Established clients keep playing while the last clients
            // connect. Finish an exchange before installing the fixture.
            loop {
                tokio::select! {
                    _ = signal.changed() => break,
                    _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                }
                client.exchange(Input::default()).await?;
            }
            Ok::<_, anyhow::Error>((i, (client, arrival)))
        });
    };
    let mut joins = JoinSet::new();
    for i in 0..players.total {
        let profile = root.join(i.to_string());
        joins.spawn(async move {
            let name = format!("Builder{i}");

            let session = if i < players.web {
                let address = listeners.web.context("missing browser listener")?;
                let key = crate::identity::player_key(&profile)?;
                let (socket, welcome) = timeout(
                    Duration::from_secs(8),
                    browser::join(&format!("ws://{address}"), &key, &name, ""),
                )
                .await??;
                let Welcome::Ready(arrival) = welcome else {
                    anyhow::bail!("web client {name} was not admitted")
                };
                (Connection::Web(Box::new(socket)), arrival)
            } else {
                let target = Target {
                    address: listeners.address,
                    fingerprint: Some(listeners.fingerprint),
                    ticket: vec![],
                    code: String::new(),
                };
                let (client, arrival) = Client::connect(target, &name, &profile).await?;
                (Connection::Native(Box::new(client)), arrival)
            };
            Ok::<_, anyhow::Error>((i, session))
        });
        if joins.len() == 16 {
            park(joins.join_next().await.unwrap()??);
        }
    }
    while let Some(join) = joins.join_next().await {
        park(join??);
    }
    ready.send_replace(());
    let mut clients = Vec::with_capacity(players.total);
    while let Some(join) = waiting.join_next().await {
        clients.push(join??);
    }
    clients.sort_unstable_by_key(|(i, _)| *i);
    let clients = clients.into_iter().map(|(_, session)| session).collect();
    Ok(clients)
}

async fn play(
    clients: Vec<(Connection, Arrival)>,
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
    let players = Players::settings();
    let count = players.total;
    let prepared = fixture(scenario);
    let ticks = prepared.1.ticks as u64;
    let root = tempfile::tempdir()?;
    let folder = root.path().join("host");
    let cfg = Config {
        bind: "127.0.0.1:0".parse()?,
        lan: false,
        import: Some(initial_terrain(root.path())?),
        name: "Stress".into(),
        seed: SEED.to_string(),
        folder: folder.clone(),
        capacity: count as u32,
        code: String::new(),
    };
    let web = (players.web != 0).then_some(cfg.bind);
    let host =
        RunningHost::start_with_web(cfg, Mode::Creative, false, Default::default(), web).await?;
    let clients = connect(
        root.path(),
        players,
        Listeners {
            address: host.address,
            fingerprint: host.fingerprint,
            web: host.web_address,
        },
    )
    .await?;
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
    let mut observers = play(clients, start, ticks, recording).await?;
    assert_eq!(host.player_names().await.len(), count);
    // Prevent another step between taking the last snapshot and saving.
    host.console("stop").await?;
    let mut trial = host.with_realm(|r| r.trial.take().unwrap()).await;
    assert_eq!(trial.samples.len(), ticks as usize);
    host.shutdown().await?;
    let mut reopened = Realm::open(&folder, "ignored", None)?;
    assert_eq!(reopened.offline.len(), count);
    let layer = reopened.layers.get_mut(&Dimension::Overworld).unwrap();
    let tps = (ticks - 1) as f64 / trial.wall.as_secs_f64();
    let intervals = paired_intervals(
        &trial.ready,
        observers
            .iter()
            .map(|o| (o.exchanges.as_slice(), o.skipped)),
    );
    // Emit aggregate phase boundaries only after shutdown. Relative
    // timestamps make each ready interval directly decomposable without
    // logging positions, identities or packets on the tick path.
    if let Some(phases) = &trial.phases {
        let origin = phases[0][0];
        assert_eq!(phases.len(), trial.ready.len());
        for (&[scheduled, started, locked, advanced, finished], &ready) in
            phases.iter().zip(&trial.ready)
        {
            let offsets = [scheduled, started, locked, advanced, finished, ready]
                .map(|at| (at - origin).as_nanos());
            println!("PHASES {offsets:?}");
        }
    }
    let server = timing(&mut trial.samples);
    let wake_delay = timing(&mut trial.wake_delays);
    let capture = (!trial.captures.is_empty()).then(|| timing(&mut trial.captures));
    let mut responses = Responses::default();
    for observer in &observers {
        responses.collect(observer);
    }
    let (latency, responsive) = responses.report();
    let drain = observers.iter().map(|o| o.drain).max().unwrap();
    let smooth = server.over_50_ms == 0 && responsive && tps >= 19.5 && drain <= 5;
    let result = serde_json::json!({
        "scenario":scenario,"clients":count,"web_clients":players.web,"scale":trial.build.scale,"seed":SEED,"work":trial.build.work,"tick":server,
        "wake_delay":wake_delay, "checkpoint_capture":capture, "intervals":intervals,
        "tps":(tps*100.).round()/100., "exchange":latency,"smooth":smooth,
        "max_skipped":observers.iter().map(|o| o.skipped).max(),
        "max_drain_ticks":drain,
        "patch_cells":observers.iter().map(|o| o.cells).sum::<usize>(),
        "checkpoint_bytes":std::fs::metadata(folder.join("level.rcnet"))?.len(),
    });
    trial.build.verify(&mut layer.world);
    // Natural changes can continue after the first observer has drained.
    // Check the final save separately, then every recipient at its exact tick.
    assert_eq!(trial.drain.last_key_value().unwrap().0, &reopened.tick);
    verify_terrain(&layer.world, &trial.terrain_at(reopened.tick)?);
    observers.sort_unstable_by_key(|o| o.drain);
    for group in observers.chunk_by(|a, b| a.drain == b.drain) {
        let world = trial.terrain_at(start + ticks + group[0].drain)?;
        for observer in group {
            observer.verify(&world, scenario);
        }
    }
    for observer in observers {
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
