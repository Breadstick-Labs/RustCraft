//! Opt-in, real-clock load tests. No fixture hooks are compiled into a game server.
use super::*;
use crate::{
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::progress::Mode;
use rustcraft_voxel::{Block, Generator};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

mod builds;
mod clients;
mod delivery;
mod digests;
use builds::{Build, Scenario};

const SEED: u64 = 9472;
const TERRAIN: Generator = Generator::LaunchWilderness;
const BUDGET: Duration = Duration::from_millis(50);

// A join establishes the observer's base terrain and the player's home
// trading rules. Pin both before admitting anyone, then install the workload
// at the normal start tick once all clients are connected.
fn initial_terrain(root: &Path) -> Result<PathBuf> {
    let path = root.join("terrain.rcvox");
    World::with_generator(SEED, TERRAIN).save(&path)?;
    Ok(path)
}

fn open_trial(root: &Path) -> Result<Realm> {
    Realm::open_with_rules(
        &root.join("host"),
        &SEED.to_string(),
        Some(&initial_terrain(root)?),
        Mode::Creative,
        false,
    )
}

#[test]
fn harvest_pulse_accounts_for_each_grown_melon() {
    let (mut layer, mut build) = Build::prepare(Scenario::Harvest, 1, 40);
    for tick in 1..=build.ticks {
        layer.life.tick(&mut layer.world, &[[0.5, 123., 0.5]]);
        layer.life.take_changes();
        build.observe(&mut layer, tick);
    }
    build.verify(&mut layer.world);
}

#[test]
fn measured_cage_spawn_requires_a_live_spawner_before_seeding_the_crowd() {
    for active in [false, true] {
        let (mut layer, mut build) = Build::prepare(Scenario::Spawners, 1, 240);
        let floor = build.floor() + 1;
        if !active {
            for x in -16..=16 {
                for y in floor - 4..=floor + 4 {
                    for z in -16..=16 {
                        if layer.world.get(x, y, z) == Block::Spawner {
                            layer.world.set(x, y, z, Block::Air);
                        }
                    }
                }
            }
        }
        layer
            .life
            .tick(&mut layer.world, &[[0.5, floor as f32, 0.5]]);
        build.observe(&mut layer, 1);
        assert_eq!(build.work.spawned, usize::from(active));
        assert_eq!(build.work.seeded, 512);
    }
}

#[test]
fn restart_mid_burst_resumes_fuses_clocks_and_crowd() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = open_trial(dir.path())?;
    realm.join([1; 32], "Builder".into(), 1)?;
    realm.install(Build::prepare(Scenario::Mixed, 1, 240));
    let mut build = realm.trial.take().unwrap().build;
    for tick in 1..=build.ticks {
        realm.step();
        build.observe(realm.layers.get_mut(&Dimension::Overworld).unwrap(), tick);
        if tick == 80 {
            assert!(build.work.blasts > 0 && build.work.blasts < 100);
            realm.checkpoint().write()?;
            drop(realm);
            realm = Realm::open(&dir.path().join("host"), "ignored", None)?;
            let (arrival, mut baseline) = realm.join([1; 32], "Builder".into(), 1)?;
            assert_eq!(arrival.tick, 80);
            assert_eq!(realm.frame(&[1; 32], &mut baseline)?.entities.len(), 512);
        }
    }
    build.verify(&mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world);
    Ok(())
}

#[test]
fn clocks_cannot_starve_first_delivery_or_subsequent_distant_edits() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Clocks", None)?;
    let id = [1; 32];
    let (_, mut baseline) = realm.join(id, "Observer".into(), 1)?;
    for (round, pass) in [Block::Glowstone, Block::Air].into_iter().enumerate() {
        let mut received = false;
        for tick in 0..3 {
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            for (x, z) in (-1..=1).flat_map(|z| (0..=6).map(move |x| (x, z))) {
                layer.revision += 1;
                layer.revisions.insert(ChunkPos { x, z }, layer.revision);
                let block = if (round + tick) % 2 == 0 {
                    Block::LitWire
                } else {
                    Block::RedstoneWire
                };
                layer.world.set(x * 16, 119, z * 16, block);
            }
            if tick == 0 {
                layer.revision += 1;
                layer
                    .revisions
                    .insert(ChunkPos { x: 8, z: 0 }, layer.revision);
                layer.world.set(128, 119, 0, pass);
            }
            let frame = realm.frame(&id, &mut baseline)?;
            assert!(frame.patches.len() <= PATCHES_PER_FRAME);
            assert_eq!((frame.patches[0].x, frame.patches[0].z), (0, 0));
            received |= frame
                .patches
                .iter()
                .any(|p| p.x == 8 && p.cells[0].1 == pass.state_id());
        }
        assert!(received, "distant edit starved");
    }
    Ok(())
}

pub(super) struct Trial {
    build: Build,
    samples: Vec<Duration>,
    wake_delays: Vec<Duration>,
    ready: Vec<Instant>,
    phases: Option<Vec<[Instant; 5]>>,
    captures: Vec<Duration>,
    first: Option<Instant>,
    wall: Duration,
    // Recipients can finish on different ticks. Hold only copy-on-write
    // terrain snapshots during drain, outside the timed simulation.
    drain: std::collections::BTreeMap<u64, rustcraft_voxel::Snapshot>,
}

impl Trial {
    fn terrain_at(&self, tick: u64) -> Result<World> {
        let mut bytes = Vec::new();
        self.drain
            .get(&tick)
            .context("missing drain tick")?
            .write_to(&mut bytes)?;
        Ok(World::from_bytes(&bytes)?)
    }
}

#[test]
fn draining_clients_compare_with_their_own_last_tick() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = open_trial(dir.path())?;
    realm.join([1; 32], "Builder".into(), 1)?;
    realm.step();
    let start = realm.install(Build::prepare(Scenario::Control, 1, 1));
    for block in [Block::Air, Block::Glass, Block::Stone] {
        realm.step();
        realm
            .layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .world
            .set(4, 119, 4, block);
        let now = Instant::now();
        realm.record_tick(
            [now; 3],
            now - Duration::from_millis(6),
            Some(Duration::from_millis(2)),
        );
    }
    let trial = realm.trial.unwrap();
    assert_eq!(trial.samples.len(), 1);
    assert_eq!(trial.wake_delays, [Duration::from_millis(6)]);
    assert_eq!(trial.captures, [Duration::from_millis(2)]);
    assert!(trial.terrain_at(start + 1).is_err());
    assert_eq!(trial.terrain_at(start + 2)?.get(4, 119, 4), Block::Glass);
    assert_eq!(trial.terrain_at(start + 3)?.get(4, 119, 4), Block::Stone);
    Ok(())
}

impl Realm {
    fn install(&mut self, (mut layer, build): (Layer, Build)) -> u64 {
        assert_eq!(
            self.layers[&Dimension::Overworld].world.seed(),
            layer.world.seed()
        );
        assert_eq!(
            self.layers[&Dimension::Overworld].world.generator(),
            layer.world.generator(),
            "observers must join on the same terrain they simulate"
        );
        for c in self.online.values_mut() {
            c.player.relocate([0.5, (build.floor() + 1) as f32, 0.5]);
        }
        // Warm-up clients may already have a settled empty baseline.
        // Publish all fixture columns under a fresh revision.
        self.locations.take();
        layer.revision = self.layers[&Dimension::Overworld].revision + 1;
        for revision in layer.revisions.values_mut() {
            *revision = layer.revision;
        }
        self.layers.insert(Dimension::Overworld, layer);
        let phases = (std::env::var("RUSTCRAFT_STRESS_PHASES").as_deref() == Ok("1"))
            .then(|| Vec::with_capacity(build.ticks));
        self.trial = Some(Trial {
            phases,
            build,
            samples: vec![],
            wake_delays: vec![],
            ready: vec![],
            captures: vec![],
            first: None,
            wall: Duration::ZERO,
            drain: Default::default(),
        });
        self.tick
    }

    pub(crate) fn record_tick(
        &mut self,
        [started, locked, advanced]: [Instant; 3],
        scheduled: Instant,
        capture: Option<Duration>,
    ) {
        let Some(t) = &mut self.trial else { return };
        if t.samples.len() < t.build.ticks {
            let finished = Instant::now();
            t.samples.push(finished - started);
            t.wake_delays
                .push(started.saturating_duration_since(scheduled));
            t.captures.extend(capture);
            t.wall = started.duration_since(*t.first.get_or_insert(started));
            t.build.observe(
                self.layers.get_mut(&Dimension::Overworld).unwrap(),
                t.samples.len(),
            );
            // The host broadcasts the tick immediately after this hook.
            // Keep these in order, independently of sorted work samples.
            t.ready.push(Instant::now());
            if let Some(phases) = &mut t.phases {
                phases.push([scheduled, started, locked, advanced, finished]);
            }
        } else {
            t.drain.insert(
                self.tick,
                self.layers[&Dimension::Overworld].world.snapshot(),
            );
        }
    }
}

#[derive(serde::Serialize)]
struct Timing {
    samples: usize,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    max_ms: f64,
    over_50_ms: usize,
}

fn timing(values: &mut [Duration]) -> Timing {
    values.sort_unstable();
    let n = values.len();
    let percentile = |p: usize| values[(n * p).div_ceil(100) - 1].as_micros() as f64 / 1000.;
    Timing {
        samples: n,
        p50_ms: percentile(50),
        p95_ms: percentile(95),
        p99_ms: percentile(99),
        max_ms: percentile(100),
        over_50_ms: values.iter().filter(|&&d| d > BUDGET).count(),
    }
}

fn setting(name: &str, default: usize, range: std::ops::RangeInclusive<usize>) -> usize {
    let n = std::env::var(name).map_or(default, |v| {
        v.parse().unwrap_or_else(|_| panic!("invalid {name}"))
    });
    assert!(range.contains(&n), "{name} must be in {range:?}");
    n
}

fn fixture(scenario: Scenario) -> (Layer, Build) {
    let scale = setting("RUSTCRAFT_STRESS_SCALE", 1, 1..=4);
    let ticks = match scenario {
        Scenario::Chain => 240 + 80 * scale,
        Scenario::Burst => 120 + 60 * scale,
        Scenario::Mixed => 200 + 4 * (1024 * scale * scale / 100),
        _ => 200,
    };
    Build::prepare(
        scenario,
        scale as i32,
        setting("RUSTCRAFT_STRESS_TICKS", ticks, 1..=72000).max(ticks),
    )
}

#[test]
#[ignore = "unpaced single-player simulation baseline"]
fn local() -> Result<()> {
    use Scenario::*;
    use std::io::{BufWriter, Write};
    let mut record = std::env::var_os("RUSTCRAFT_STRESS_DIGESTS")
        .map(std::fs::File::create_new)
        .transpose()?
        .map(BufWriter::new);
    for scenario in [Control, Burst, Chain, Clock, Harvest, Spawners, Mixed] {
        let dir = tempfile::tempdir()?;
        let mut realm = open_trial(dir.path())?;
        let id = [1; 32];
        realm.join(id, "Builder".into(), 1)?;
        realm.install(fixture(scenario));
        let mut trial = realm.trial.take().unwrap();
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        let explorer = &realm.explorers[&id];
        let player = &realm.online[&id].player;
        for tick in 1..=trial.build.ticks {
            let start = Instant::now();
            layer
                .life
                .tick_players(&mut layer.world, [(explorer, player)]);
            // Always drain edits here. Only the optional recorder needs to keep the list.
            let changes = record.is_some().then_some(layer.life.take_changes());
            trial.samples.push(start.elapsed());
            trial.build.observe(layer, tick);
            if let (Some(output), Some(cells)) = (&mut record, changes) {
                digests::write(output, &trial.build, tick, layer, &cells, player.feet)?;
            }
        }
        let stats = timing(&mut trial.samples);
        let smooth = stats.over_50_ms == 0;
        let result = serde_json::json!({
            "scenario": scenario, "clients": 0, "scale":trial.build.scale, "seed":SEED, "work":trial.build.work,
            "tick": stats, "smooth":smooth
        });
        trial.build.verify(&mut layer.world);
        println!("STRESS {result}");
        if setting("RUSTCRAFT_STRESS_STRICT", 0, 0..=1) == 1 {
            ensure!(smooth, "missed local simulation target");
        }
    }
    if let Some(mut output) = record {
        output.flush()?;
    }
    Ok(())
}

macro_rules! multiplayer {
    ($($test:ident => $scenario:ident),+) => {
        $(
            #[tokio::test(flavor="multi_thread", worker_threads=4)]
            #[ignore = "real-time multiplayer stress run"]
            async fn $test() -> Result<()> {
                clients::run(Scenario::$scenario).await
            }
        )+
    };
}
multiplayer!(server_control => Control, server_burst => Burst, server_chain => Chain,
    server_clock => Clock, server_harvest => Harvest, server_spawners => Spawners, server_mixed => Mixed);

// Match the dedicated server's worker count. The clients also share those
// workers here, so keep this separate from the four-worker comparison suite.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "real-time two-worker multiplayer stress run"]
async fn server_mixed_two_workers() -> Result<()> {
    clients::run(Scenario::Mixed).await
}
