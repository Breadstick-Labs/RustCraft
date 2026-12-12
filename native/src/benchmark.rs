//! Scripted camera route through the normal terrain, upload and presentation paths.
use crate::streaming::{Metrics, VIEW_DISTANCE};
use serde::Serialize;
use std::{
    io,
    path::PathBuf,
    time::{Duration, Instant},
};

pub const SEED: u64 = 9472;
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Loading,
    Idle,
    Warm,
    Outbound,
    Return,
    Edits,
}
impl Phase {
    fn index(self) -> usize {
        self as usize
    }
    fn name(self) -> &'static str {
        [
            "cold_start",
            "idle",
            "warm_traversal",
            "fresh_terrain",
            "turn_back",
            "boundary_edits",
        ][self.index()]
    }
    fn seconds(self) -> f32 {
        [0., 3., 6., 16., 16., 4.][self.index()]
    }
    fn next(self) -> Option<Self> {
        [
            Self::Idle,
            Self::Warm,
            Self::Outbound,
            Self::Return,
            Self::Edits,
        ]
        .get(self.index())
        .copied()
    }
}

#[derive(Default)]
struct Samples {
    frames: Vec<f32>,
    simulation: Vec<f32>,
    rss: Vec<usize>,
    max_columns: usize,
    max_jobs: usize,
    max_mesh_bytes: usize,
}

#[derive(Serialize)]
struct StageReport {
    phase: &'static str,
    frames: usize,
    elapsed_ms: f32,
    frame_p50_ms: f32,
    frame_p95_ms: f32,
    frame_p99_ms: f32,
    simulation_p95_ms: f32,
    resident_samples_bytes: Vec<usize>,
    max_columns: usize,
    max_jobs: usize,
    max_mesh_bytes: usize,
}

pub fn percentile(samples: &mut [f32], p: usize) -> f32 {
    if samples.is_empty() {
        return 0.;
    }
    samples.sort_unstable_by(f32::total_cmp);
    samples[(samples.len() * p).div_ceil(100).saturating_sub(1)]
}

impl Samples {
    fn finish(mut self, phase: Phase) -> StageReport {
        let elapsed_ms = self.frames.iter().sum();
        StageReport {
            phase: phase.name(),
            frames: self.frames.len(),
            elapsed_ms,
            frame_p50_ms: percentile(&mut self.frames, 50),
            frame_p95_ms: percentile(&mut self.frames, 95),
            frame_p99_ms: percentile(&mut self.frames, 99),
            simulation_p95_ms: percentile(&mut self.simulation, 95),
            resident_samples_bytes: self.rss,
            max_columns: self.max_columns,
            max_jobs: self.max_jobs,
            max_mesh_bytes: self.max_mesh_bytes,
        }
    }
}

pub struct RoutePose {
    pub x: f32,
    pub yaw: f32,
    pub edit: Option<bool>,
}

pub struct Benchmark {
    pub drawn: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub flight: bool,
    path: PathBuf,
    hardware: serde_json::Value,
    started: Instant,
    stage_start: Instant,
    last: Instant,
    last_rss: Instant,
    phase: Phase,
    samples: Samples,
    finished: Vec<StageReport>,
    last_edit: Option<u32>,
}
impl Benchmark {
    pub fn flying_forward(&self) -> bool {
        matches!(self.phase, Phase::Outbound | Phase::Return)
    }
    pub fn render_stalled(&self) -> bool {
        self.last.elapsed() > Duration::from_secs(30)
    }
    pub fn new(path: PathBuf, flight: bool, adapter: &wgpu::AdapterInfo) -> Self {
        let now = Instant::now();
        Self {
            path,
            flight,
            drawn: Default::default(),
            hardware: serde_json::json!({"adapter":adapter.name,"device_type":format!("{:?}",adapter.device_type),
            "driver":adapter.driver,"driver_info":adapter.driver_info,"backend":format!("{:?}",adapter.backend),
            "os":std::env::consts::OS,"arch":std::env::consts::ARCH,
            "build_commit":option_env!("RUSTCRAFT_BUILD_SHA").unwrap_or("unknown")}),
            started: now,
            stage_start: now,
            last: now,
            last_rss: now,
            phase: Phase::Loading,
            samples: Default::default(),
            finished: vec![],
            last_edit: None,
        }
    }

    pub fn step(
        &mut self,
        size: [u32; 2],
        metrics: Metrics,
        simulation: Duration,
    ) -> io::Result<Option<RoutePose>> {
        let now = Instant::now();
        let frame = now.duration_since(self.last);
        self.last = now;
        self.samples.frames.push(frame.as_secs_f32() * 1000.);
        if !simulation.is_zero() {
            self.samples
                .simulation
                .push(simulation.as_secs_f32() * 1000.);
        }
        self.samples.max_jobs = self.samples.max_jobs.max(metrics.jobs);
        self.samples.max_columns = self.samples.max_columns.max(metrics.columns);
        self.samples.max_mesh_bytes = self.samples.max_mesh_bytes.max(metrics.mesh_bytes);
        if self.samples.rss.is_empty() || (now - self.last_rss) >= Duration::from_secs(1) {
            if let Some(s) = memory_stats::memory_stats() {
                self.samples.rss.push(s.physical_mem);
            }
            self.last_rss = now;
        }
        let elapsed = (now - self.stage_start).as_secs_f32();
        if self.phase == Phase::Loading && elapsed > 120. {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Terrain failed to settle for benchmark",
            ));
        }
        let ready = if self.phase == Phase::Loading {
            metrics.meshes == (2 * VIEW_DISTANCE + 1).pow(2) as usize && metrics.jobs == 0
        } else {
            elapsed >= self.phase.seconds()
        };
        if ready {
            self.finished
                .push(std::mem::take(&mut self.samples).finish(self.phase));
            let Some(next) = self.phase.next() else {
                let report = serde_json::json!({"creative_flight":self.flight,"hardware":self.hardware,"timing":"interval after GPU-completed scene draw","seed":SEED,"view_chunks":VIEW_DISTANCE,
                    "framebuffer_pixels":size,"total_seconds":(now-self.started).as_secs_f32(),"stages":self.finished});
                std::fs::write(&self.path, serde_json::to_vec_pretty(&report)?)?;
                return Ok(None);
            };
            self.phase = next;
            self.stage_start = now;
        }
        let t = (now - self.stage_start).as_secs_f32();
        let x = match self.phase {
            Phase::Warm => 4. + 12. * (std::f32::consts::TAU * t / self.phase.seconds()).sin(),
            Phase::Outbound => 4. + 384. * t / self.phase.seconds(),
            Phase::Return => 388. - 384. * t / self.phase.seconds(),
            _ => 4.,
        };
        let edit = if self.phase == Phase::Edits {
            let i = (t * 10.) as u32;
            if self.last_edit != Some(i) {
                self.last_edit = Some(i);
                Some(i.is_multiple_of(2))
            } else {
                None
            }
        } else {
            None
        };
        Ok(Some(RoutePose {
            x,
            yaw: if self.phase == Phase::Return {
                -std::f32::consts::FRAC_PI_2
            } else {
                std::f32::consts::FRAC_PI_2
            },
            edit,
        }))
    }
}
