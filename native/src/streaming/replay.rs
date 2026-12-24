//! Replay a real observer's patch stream without a window or GPU. Validate
//! the final mesh and lighting against a fresh build, including column seams.
use super::*;
use anyhow::{Context, Result, ensure};
use rustcraft_net::Patch;
use rustcraft_voxel::{Block, Generator};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    time::{Duration, Instant},
};

#[derive(serde::Deserialize)]
struct Recording {
    seed: u64,
    generator: Generator,
    scenario: String,
    scale: i32,
    clients: usize,
    frames: Vec<(u64, Vec<Patch>)>,
}

fn fingerprint(quads: &ColumnMesh, light: &ColumnLighting) -> u64 {
    let mut hash = DefaultHasher::new();
    quads.hash(&mut hash);
    light.min_y.hash(&mut hash);
    light.top.hash(&mut hash);
    // A high edit in a diagonal neighbor can change the solver's row
    // count without changing a single sample. Omitted cells read as sun.
    let n = light
        .cells
        .iter()
        .rposition(|&b| b != 0xf0)
        .map_or(0, |i| i + 1);
    light.cells[..n].hash(&mut hash);
    hash.finish()
}

fn replay(trace: Recording) -> Result<()> {
    let mut stream = TerrainStream::default();
    let center = ChunkPos { x: 0, z: 0 };
    let mut world = World::with_generator(trace.seed, trace.generator);
    let mut frames = trace.frames.into_iter().peekable();
    ensure!(frames.peek().is_some(), "empty recording");
    let mut meshes = HashMap::new();
    let mut samples = Vec::new();
    let (mut uploads, mut peak_jobs, mut peak_bytes, mut peak_invalid) = (0, 0, 0, 0);
    let (mut spawn, mut end) = (None, None);
    let start = Instant::now();
    // One 20 Hz network tick per three 60 Hz terrain updates. Keep empty
    // ticks so gaps seen by the observer also appear in the replay.
    for step in 0_u64.. {
        let target = Duration::from_secs_f64(step as f64 / 60.);
        std::thread::sleep(target.saturating_sub(start.elapsed()));
        let before = Instant::now();
        if let Some((_, patches)) = frames.next_if(|(tick, _)| *tick <= step / 3 + 1) {
            for patch in patches {
                let pos = ChunkPos {
                    x: patch.x,
                    z: patch.z,
                };
                let cells: Vec<_> = patch
                    .cells
                    .into_iter()
                    .map(|(i, b)| (i, Block::ALL[b as usize]))
                    .collect();
                ensure!(world.apply_edits(pos, &cells), "bad patch");
                stream.invalidate_patch(pos, &cells);
            }
            peak_invalid = peak_invalid.max(stream.invalid.len());
        }
        stream.advance(&mut world, center, |update| {
            if let MeshUpdate::Upload(pos, quads, light) = update {
                meshes.insert(pos, fingerprint(quads, &light));
                uploads += 1;
            }
        });
        samples.push(before.elapsed().as_micros());
        let m = stream.metrics;
        peak_bytes = peak_bytes.max(m.mesh_bytes);
        peak_jobs = peak_jobs.max(m.jobs);
        ensure!(
            m.jobs <= 12 && m.meshes <= 289 && m.columns <= 361,
            "unbounded terrain queue"
        );
        if stream.spawn_progress() >= 1. {
            spawn.get_or_insert(start.elapsed());
        }
        if frames.peek().is_none() {
            let elapsed = end.get_or_insert_with(Instant::now).elapsed();
            ensure!(elapsed < Duration::from_secs(30), "terrain did not settle");
            if stream.settled {
                break;
            }
        }
    }
    let drain = end.unwrap().elapsed();
    ensure!(
        meshes.len() == 289 && stream.metrics.jobs == 0,
        "incomplete view"
    );
    for (p, digest) in meshes {
        let sides = neighbors(p).map(|q| world.loaded(q));
        let (quads, light) = column_quads(p, world.loaded(p).context("missing column")?, sides);
        ensure!(digest == fingerprint(&quads, &light), "stale mesh at {p:?}");
    }
    samples.sort_unstable();
    let p99 = samples[(samples.len() * 99).div_ceil(100) - 1];
    let max = *samples.last().unwrap();
    let smooth = p99 <= 16_666 && max <= 50_000;
    let result = serde_json::json!({
        "scenario": format!("Terrain/{}", trace.scenario), "seed":trace.seed,"scale":trace.scale,
        "clients":0,"source_clients":trace.clients,"smooth":smooth,
        "terrain":{"steps":samples.len(),"p99_ms":p99 as f64 / 1000., "max_ms":max as f64 / 1000.,
            "spawn_ms":spawn.context("spawn never ready")?.as_millis(),"drain_ms":drain.as_millis(),
            "uploads":uploads, "peak_jobs":peak_jobs, "peak_invalid":peak_invalid,"peak_mesh_bytes":peak_bytes}
    });
    println!("STRESS {result}");
    if std::env::var("RUSTCRAFT_STRESS_STRICT").as_deref() == Ok("1") {
        ensure!(smooth, "missed terrain CPU target");
    }
    Ok(())
}

#[test]
#[ignore = "scripts/stress-server.ps1 -ReplayTerrain records network changes first"]
fn recorded_patches() -> Result<()> {
    let Some(folder) = std::env::var_os("RUSTCRAFT_STRESS_TRACES") else {
        eprintln!("Run scripts/stress-server.ps1 with -ReplayTerrain to record patches.");
        return Ok(());
    };
    let mut paths = std::fs::read_dir(folder)?
        .map(|e| e.map(|v| v.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    paths.sort();
    ensure!(!paths.is_empty(), "no terrain traces");
    for path in paths {
        replay(serde_json::from_slice(&std::fs::read(path)?)?)?;
    }
    Ok(())
}
