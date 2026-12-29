//! Scripted camera route through the normal terrain, upload and presentation paths.
use crate::renderer::{Draw, DrawReceipt};
use crate::streaming::Metrics;
#[cfg(not(target_arch = "wasm32"))]
use crate::streaming::VIEW_DISTANCE;
use serde::Serialize;
use std::{io, ops::ControlFlow, path::PathBuf};
use web_time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub enum Timing {
    Completed,
    Gameplay,
    Vsync,
}

#[derive(Clone, Copy, Serialize)]
pub struct Presentation {
    pub timing: Timing,
    pub frame_limit: u16,
    pub queue_depth: Option<u32>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Presentation {
    // On Metal, an extra queued drawable produces long bursts of short
    // and missed frames in unsynchronized play. Keep normal buffering
    // with VSync and on backends where we have no comparable measurements.
    pub fn gameplay_queue(vsync: bool) -> Option<u32> {
        (cfg!(target_os = "macos") && !vsync).then_some(1)
    }

    pub fn from_env() -> anyhow::Result<Self> {
        let read = |key| match std::env::var(key) {
            Ok(v) => Ok(Some(v)),
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(e) => Err(e),
        };
        let timing = read("RUSTCRAFT_BENCHMARK_TIMING")?;
        let fps = read("RUSTCRAFT_BENCHMARK_FPS")?;
        let queue = read("RUSTCRAFT_BENCHMARK_QUEUE")?;
        Self::parse(timing.as_deref(), fps.as_deref(), queue.as_deref())
    }

    fn parse(timing: Option<&str>, fps: Option<&str>, queue: Option<&str>) -> anyhow::Result<Self> {
        let timing = match timing {
            None | Some("completed") => Timing::Completed,
            Some("gameplay") => Timing::Gameplay,
            Some("vsync") => Timing::Vsync,
            _ => anyhow::bail!("RUSTCRAFT_BENCHMARK_TIMING must be completed, gameplay or vsync"),
        };
        let frame_limit = fps.unwrap_or("0").parse::<u16>()?;
        anyhow::ensure!(
            crate::preferences::FRAME_LIMITS.contains(&frame_limit),
            "Unsupported RUSTCRAFT_BENCHMARK_FPS"
        );
        let queue_depth = queue.map(str::parse::<u32>).transpose()?;
        anyhow::ensure!(
            matches!(queue_depth, None | Some(1..=3)),
            "RUSTCRAFT_BENCHMARK_QUEUE must be 1, 2 or 3"
        );
        let queue_depth = match timing {
            Timing::Gameplay => queue_depth.or(Self::gameplay_queue(false)),
            _ => queue_depth,
        };
        Ok(Self {
            timing,
            frame_limit,
            queue_depth,
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn benchmark_defaults_are_comparable_and_bad_overrides_fail() {
    let legacy = Presentation::parse(None, None, None).unwrap();
    assert_eq!(legacy.timing, Timing::Completed);
    assert_eq!(legacy.frame_limit, 0);
    assert_eq!(legacy.queue_depth, None);
    let gameplay = Presentation::parse(Some("gameplay"), None, None).unwrap();
    assert_eq!(gameplay.queue_depth, Presentation::gameplay_queue(false));
    assert_eq!(Presentation::gameplay_queue(true), None);
    assert_eq!(
        Presentation::parse(Some("vsync"), None, None)
            .unwrap()
            .queue_depth,
        None
    );
    assert_eq!(
        Presentation::parse(Some("gameplay"), None, Some("2"))
            .unwrap()
            .queue_depth,
        Some(2)
    );
    let live = Presentation::parse(Some("gameplay"), Some("120"), Some("1")).unwrap();
    assert_eq!(live.timing, Timing::Gameplay);
    assert_eq!(live.frame_limit, 120);
    assert_eq!(live.queue_depth, Some(1));
    assert!(Presentation::parse(Some("vsync"), Some("1"), None).is_err());
    assert!(Presentation::parse(None, None, Some("0")).is_err());
    assert!(Presentation::parse(Some("game"), None, None).is_err());
}

pub const SEED: u64 = 9472;
// Seed 9472 rises to y=118 along the outbound leg.
pub const FLIGHT_ORIGIN: [f32; 3] = [4., 120., 8.];

pub fn framebuffer() -> [u32; 2] {
    match std::env::var("RUSTCRAFT_BENCHMARK_SIZE").as_deref() {
        Ok("854x480") => [854, 480],
        Ok("1280x720") => [1280, 720],
        _ => [1920, 1080],
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub enum Route {
    Camera,
    Pan,
    Land,
    Water,
    Cave,
    Walk,
    Flight,
    Crowd,
}

impl Route {
    /// Place at a chunk boundary and measure the same footprint that
    /// retires the player's temporary placement when both sides arrive.
    pub fn edit_cell(self, feet_y: f32) -> [i32; 3] {
        let y = if self == Self::Walk {
            feet_y.round() as i32
        } else {
            FLIGHT_ORIGIN[1] as i32 - 2
        };
        [15, y, 8]
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn parse(flag: &std::ffi::OsStr) -> Option<Self> {
        match flag.to_str()? {
            "--benchmark" => Some(Self::Camera),
            "--benchmark-pan" => Some(Self::Pan),
            "--benchmark-land" => Some(Self::Land),
            "--benchmark-water" => Some(Self::Water),
            "--benchmark-cave" => Some(Self::Cave),
            "--benchmark-walk" => Some(Self::Walk),
            "--benchmark-flight" => Some(Self::Flight),
            "--benchmark-crowd" => Some(Self::Crowd),
            _ => None,
        }
    }

    pub fn camera_only(self) -> bool {
        matches!(
            self,
            Self::Camera | Self::Pan | Self::Land | Self::Water | Self::Cave
        )
    }

    pub fn origin(self) -> [f32; 3] {
        match self {
            Self::Water => [-240., 65., -336.],
            Self::Cave => [8., -27., 8.],
            _ => FLIGHT_ORIGIN,
        }
    }

    pub fn flies(self) -> bool {
        matches!(self, Self::Flight | Self::Crowd)
    }
}

/// A straight, level trail at spawn elevation keeps walking reproducible
/// without turning off collisions, survival ticks or world streaming.
pub fn trail(world: &mut rustcraft_voxel::World, y: i32) {
    use rustcraft_voxel::Block;
    for x in -12..=80 {
        for z in 7..=9 {
            world.set(x, y - 1, z, Block::Planks);
            for h in y..y + 4 {
                world.set(x, h, z, Block::Air);
            }
        }
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Loading,
    Idle,
    Warm,
    Outbound,
    Return,
    Edits,
    Pan,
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
            "camera_pan",
        ][self.index()]
    }
    fn seconds(self) -> f32 {
        [0., 3., 6., 16., 16., 4., 12.][self.index()]
    }
    fn next(self, route: Route) -> Option<Self> {
        if self == Self::Idle && matches!(route, Route::Land | Route::Water | Route::Cave) {
            return None;
        }
        if self == Self::Idle && route == Route::Pan {
            return Some(Self::Pan);
        }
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
    first_framebuffer_pixels: Option<[u32; 2]>,
    frames_outside_target: usize,
    gpu_wait_max_ms: f32,
    gpu_wait_over_5_ms: usize,
    moving_frames: usize,
    previous_eye: Option<glam::Vec3>,
    frames: Vec<f32>,
    over_8_33_ms: usize,
    over_16_67_ms: usize,
    streak_120: usize,
    longest_streak_120: usize,
    over_33_3_ms: usize,
    over_50_ms: usize,
    travel_blocks: f32,
    min_creature_instances: Option<usize>,
    max_creature_instances: usize,
    simulation: Vec<f32>,
    rss: Vec<usize>,
    max_columns: usize,
    max_jobs: usize,
    max_mesh_bytes: usize,
    last_inline_progress: Option<f32>,
    terrain: TerrainTotals,
    stream_ms: Vec<f32>,
    edit_ms: Vec<f32>,
}

#[derive(Default, Serialize)]
struct TerrainTotals {
    work: crate::streaming::Activity,
    uploads: usize,
    upload_bytes: usize,
    min_meshes: Option<usize>,
    max_meshes: usize,
    draws: usize,
    quads: usize,
    pipeline_switches: usize,
    vertex_binds: usize,
    allocations: usize,
    writes: usize,
    bytes_written: usize,
    peak_capacity_bytes: usize,
    peak_spare_bytes: usize,
    peak_shadow_bytes: usize,
    requested_edits: usize,
    superseded_edits: usize,
}

#[derive(Serialize)]
struct StageReport {
    first_framebuffer_pixels: Option<[u32; 2]>,
    frames_outside_target: usize,
    gpu_wait_max_ms: f32,
    gpu_wait_over_5_ms: usize,
    simulation_max_ms: f32,
    simulation_over_5_ms: usize,
    moving_frames: usize,
    average_fps: f32,
    over_5_ms: usize,
    over_8_33_ms: usize,
    longest_streak_over_8_33_ms: usize,
    over_16_67_ms: usize,
    over_33_3_ms: usize,
    over_50_ms: usize,
    simulation_samples: usize,
    frame_max_ms: f32,
    phase: &'static str,
    travel_blocks: f32,
    min_creature_instances: usize,
    max_creature_instances: usize,
    frames: usize,
    elapsed_ms: f32,
    frame_p50_ms: f32,
    frame_p95_ms: f32,
    frame_p99_ms: f32,
    frame_p99_9_ms: f32,
    frame_stddev_ms: f32,
    simulation_p95_ms: f32,
    resident_samples_bytes: Vec<usize>,
    max_columns: usize,
    max_jobs: usize,
    max_mesh_bytes: usize,
    terrain: TerrainTotals,
    stream_p95_ms: f32,
    stream_p99_ms: f32,
    stream_max_ms: f32,
    observed_edits: usize,
    edit_to_draw_p50_ms: f32,
    edit_to_draw_p95_ms: f32,
    edit_to_draw_max_ms: f32,
}

pub fn percentile(samples: &mut [f32], p: usize) -> f32 {
    samples.sort_unstable_by(f32::total_cmp);
    quantile(samples, p * 10)
}

// Nearest rank in thousandths, on an already sorted slice.
fn quantile(samples: &[f32], p: usize) -> f32 {
    if samples.is_empty() {
        return 0.;
    }
    samples[(samples.len() * p).div_ceil(1000).saturating_sub(1)]
}

impl Samples {
    // Without a Worker the browser can only generate, light or mesh once per
    // draw. Give slow draws extra time only while new terrain is arriving.
    fn loading_timed_out(&mut self, elapsed: f32, inline_progress: bool) -> bool {
        let advancing = self
            .last_inline_progress
            .is_some_and(|last| elapsed - last <= 30.);
        if elapsed > 300. || (elapsed > 120. && !advancing) {
            return true;
        }
        if inline_progress {
            self.last_inline_progress = Some(elapsed);
        }
        false
    }

    fn observe_draw(&mut self, draw: Draw, target: [u32; 2]) {
        self.first_framebuffer_pixels
            .get_or_insert(draw.framebuffer);
        self.frames_outside_target += usize::from(draw.framebuffer != target);
        let instances = draw.instances;
        self.min_creature_instances = Some(
            self.min_creature_instances
                .unwrap_or(instances)
                .min(instances),
        );
        self.max_creature_instances = self.max_creature_instances.max(instances);
    }

    fn observe_frame(&mut self, frame: Duration) {
        // Count strict thresholds before rounding the interval for percentiles.
        if frame.as_nanos() * 120 > 1_000_000_000 {
            self.over_8_33_ms += 1;
            self.streak_120 += 1;
            self.longest_streak_120 = self.longest_streak_120.max(self.streak_120);
        } else {
            self.streak_120 = 0;
        }
        self.over_16_67_ms += usize::from(frame.as_nanos() * 60 > 1_000_000_000);
        self.over_33_3_ms += usize::from(frame > Duration::from_micros(33_300));
        self.over_50_ms += usize::from(frame > Duration::from_millis(50));
        self.frames.push(frame.as_secs_f32() * 1000.);
    }

    fn observe_camera(&mut self, eye: glam::Vec3) {
        if let Some(last) = self.previous_eye.replace(eye) {
            self.travel_blocks += eye.distance(last);
            self.moving_frames += usize::from(eye != last);
        }
    }

    fn finish(mut self, phase: Phase) -> StageReport {
        let elapsed_ms = self.frames.iter().sum::<f32>();
        let count = self.frames.len().max(1) as f32;
        let mean = elapsed_ms / count;
        let variance = self
            .frames
            .iter()
            .map(|ms| (ms - mean).powi(2))
            .sum::<f32>()
            / count;
        self.frames.sort_unstable_by(f32::total_cmp);
        StageReport {
            first_framebuffer_pixels: self.first_framebuffer_pixels,
            frames_outside_target: self.frames_outside_target,
            gpu_wait_max_ms: self.gpu_wait_max_ms,
            gpu_wait_over_5_ms: self.gpu_wait_over_5_ms,
            simulation_max_ms: self.simulation.iter().copied().fold(0., f32::max),
            simulation_over_5_ms: self.simulation.iter().filter(|&&ms| ms > 5.).count(),
            moving_frames: self.moving_frames,
            average_fps: self.frames.len() as f32 * 1000. / elapsed_ms.max(f32::EPSILON),
            over_5_ms: self.frames.iter().filter(|&&ms| ms > 5.).count(),
            over_8_33_ms: self.over_8_33_ms,
            longest_streak_over_8_33_ms: self.longest_streak_120,
            over_16_67_ms: self.over_16_67_ms,
            over_33_3_ms: self.over_33_3_ms,
            over_50_ms: self.over_50_ms,
            simulation_samples: self.simulation.len(),
            frame_max_ms: self.frames.iter().copied().fold(0., f32::max),
            phase: phase.name(),
            travel_blocks: self.travel_blocks,
            min_creature_instances: self.min_creature_instances.unwrap_or(0),
            max_creature_instances: self.max_creature_instances,
            frames: self.frames.len(),
            elapsed_ms,
            frame_p50_ms: quantile(&self.frames, 500),
            frame_p95_ms: quantile(&self.frames, 950),
            frame_p99_ms: quantile(&self.frames, 990),
            frame_p99_9_ms: quantile(&self.frames, 999),
            frame_stddev_ms: variance.sqrt(),
            simulation_p95_ms: percentile(&mut self.simulation, 95),
            resident_samples_bytes: self.rss,
            max_columns: self.max_columns,
            max_jobs: self.max_jobs,
            max_mesh_bytes: self.max_mesh_bytes,
            terrain: self.terrain,
            stream_p95_ms: percentile(&mut self.stream_ms, 95),
            stream_p99_ms: quantile(&self.stream_ms, 990),
            stream_max_ms: quantile(&self.stream_ms, 1000),
            observed_edits: self.edit_ms.len(),
            edit_to_draw_p50_ms: percentile(&mut self.edit_ms, 50),
            edit_to_draw_p95_ms: quantile(&self.edit_ms, 950),
            edit_to_draw_max_ms: quantile(&self.edit_ms, 1000),
        }
    }
}

#[test]
fn pan_is_a_stationary_camera_route_with_no_traversal() {
    assert!(Route::Pan.camera_only());
    assert!(Phase::Loading.next(Route::Pan) == Some(Phase::Idle));
    assert!(Phase::Idle.next(Route::Pan) == Some(Phase::Pan));
    assert!(Phase::Pan.next(Route::Pan).is_none());
    assert!(Phase::Idle.next(Route::Camera) == Some(Phase::Warm));
}

pub struct Request {
    pub path: PathBuf,
    pub route: Route,
    pub presentation: Presentation,
}

pub struct RoutePose {
    pub x: f32,
    pub yaw: f32,
    pub edit: Option<bool>,
}

pub struct Benchmark {
    pub framebuffer: [u32; 2],
    pub drawn: std::sync::Arc<DrawReceipt>,
    pub route: Route,
    pub presentation: Presentation,
    pub radius: i32,
    pub resolution: u8,
    #[cfg(not(target_arch = "wasm32"))]
    path: PathBuf,
    hardware: serde_json::Value,
    thermal: bool,
    started: Instant,
    stage_start: Instant,
    last: Instant,
    last_rss: Instant,
    phase: Phase,
    samples: Samples,
    finished: Vec<StageReport>,
    last_edit: Option<u32>,
    pending_edit: Option<Instant>,
    nearby_data_ms: Option<f32>,
    nearby_meshes_ms: Option<f32>,
}
impl Benchmark {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn stage(&self) -> &'static str {
        self.phase.name()
    }

    pub fn flight_input(&self) -> f32 {
        flight_input(self.phase, self.stage_start.elapsed().as_secs_f32())
    }
    pub fn render_stalled(&self) -> bool {
        self.last.elapsed() > Duration::from_secs(30)
    }
    pub fn new(
        path: PathBuf,
        route: Route,
        presentation: Presentation,
        adapter: &wgpu::AdapterInfo,
    ) -> Self {
        #[cfg(target_arch = "wasm32")]
        let _ = path;
        #[cfg(target_arch = "wasm32")]
        let thermal = crate::web::benchmark_thermal();
        #[cfg(not(target_arch = "wasm32"))]
        let thermal = std::env::var("RUSTCRAFT_BENCHMARK_THERMAL").as_deref() == Ok("1");
        let now = Instant::now();
        Self {
            thermal: thermal && matches!(route, Route::Land | Route::Water),
            framebuffer: framebuffer(),
            #[cfg(target_arch = "wasm32")]
            resolution: crate::resolution::valid(crate::web::benchmark_scale()),
            #[cfg(target_arch = "wasm32")]
            radius: 4,
            route,
            presentation,
            #[cfg(not(target_arch = "wasm32"))]
            resolution: std::env::var("RUSTCRAFT_BENCHMARK_SCALE")
                .ok()
                .and_then(|v| v.parse().ok())
                .map(crate::resolution::valid)
                .unwrap_or(100),
            #[cfg(not(target_arch = "wasm32"))]
            radius: std::env::var("RUSTCRAFT_BENCHMARK_CHUNKS")
                .ok()
                .and_then(|v| v.parse::<i32>().ok())
                .unwrap_or(VIEW_DISTANCE)
                .clamp(4, 12),
            #[cfg(not(target_arch = "wasm32"))]
            path,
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
            pending_edit: None,
            nearby_data_ms: None,
            nearby_meshes_ms: None,
        }
    }

    /// Observe the actual camera after scripted motion or flight interpolation.
    /// A simulation step can move the body before the fixed camera is restored.
    pub fn observe_camera(&mut self, eye: glam::Vec3) {
        self.samples.observe_camera(eye);
    }

    pub fn observe_terrain(&mut self, elapsed: Duration, current: bool) {
        self.samples.stream_ms.push(elapsed.as_secs_f32() * 1000.);
        if current && let Some(start) = self.pending_edit.take() {
            #[cfg(target_arch = "wasm32")]
            crate::web::benchmark_mark("published");
            self.drawn.edit(start);
        }
    }

    // Consume counters after the matching render callback has run, before
    // step closes the phase. Drawing the last frame counts toward its stage.
    pub fn observe_gpu(&mut self, terrain: crate::renderer::columns::TerrainCounters) {
        let sums = &mut self.samples.terrain;
        sums.draws += terrain.draws;
        sums.quads += terrain.quads;
        sums.pipeline_switches += terrain.switches;
        sums.vertex_binds += terrain.binds;
        sums.allocations += terrain.allocations;
        sums.writes += terrain.writes;
        sums.bytes_written += terrain.bytes_written;
        sums.peak_spare_bytes = sums.peak_spare_bytes.max(terrain.spare);
        sums.peak_shadow_bytes = sums.peak_shadow_bytes.max(terrain.shadows);
        sums.peak_capacity_bytes = sums.peak_capacity_bytes.max(terrain.capacity);
    }

    pub fn publish(&self, report: &serde_json::Value) -> io::Result<()> {
        #[cfg(not(target_arch = "wasm32"))]
        std::fs::write(&self.path, serde_json::to_vec_pretty(report)?)?;
        #[cfg(target_arch = "wasm32")]
        crate::web::benchmark_report(&report.to_string());
        Ok(())
    }

    pub fn step(
        &mut self,
        size: [u32; 2],
        metrics: Metrics,
        gpu_wait: Duration,
        simulation: Duration,
        draw: Draw,
    ) -> io::Result<ControlFlow<serde_json::Value, RoutePose>> {
        // Browser viewports are controlled by the device. Lock the actual
        // buffer on the first draw and count subsequent size changes.
        #[cfg(target_arch = "wasm32")]
        if self.phase == Phase::Loading && self.samples.frames.is_empty() {
            self.framebuffer = draw.framebuffer;
        }
        self.samples.observe_draw(draw, self.framebuffer);
        let now = Instant::now();
        let frame = now.duration_since(self.last);
        self.last = now;
        self.samples.observe_frame(frame);
        let wait_ms = gpu_wait.as_secs_f32() * 1000.;
        self.samples.gpu_wait_max_ms = self.samples.gpu_wait_max_ms.max(wait_ms);
        self.samples.gpu_wait_over_5_ms += usize::from(wait_ms > 5.);
        if !simulation.is_zero() {
            self.samples
                .simulation
                .push(simulation.as_secs_f32() * 1000.);
        }
        #[cfg(target_arch = "wasm32")]
        let inline_progress = metrics.activity.transfer.inline > 0
            && (metrics.columns > self.samples.max_columns
                || metrics.meshes > self.samples.terrain.max_meshes);
        #[cfg(not(target_arch = "wasm32"))]
        let inline_progress = false;
        self.samples.max_jobs = self.samples.max_jobs.max(metrics.jobs);
        let totals = &mut self.samples.terrain;
        totals.max_meshes = totals.max_meshes.max(metrics.meshes);
        totals.min_meshes = Some(
            totals
                .min_meshes
                .unwrap_or(metrics.meshes)
                .min(metrics.meshes),
        );
        totals.work += metrics.activity;
        totals.uploads += metrics.uploads;
        totals.upload_bytes += metrics.upload_bytes;
        if let Some(ms) = self.drawn.take_edit_ms() {
            self.samples.edit_ms.push(ms);
        }
        self.samples.max_columns = self.samples.max_columns.max(metrics.columns);
        self.samples.max_mesh_bytes = self.samples.max_mesh_bytes.max(metrics.mesh_bytes);
        if self.samples.rss.is_empty() || (now - self.last_rss) >= Duration::from_secs(1) {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(s) = memory_stats::memory_stats() {
                self.samples.rss.push(s.physical_mem);
            }
            self.last_rss = now;
        }
        let elapsed = (now - self.stage_start).as_secs_f32();
        if self.phase == Phase::Loading && self.samples.loading_timed_out(elapsed, inline_progress)
        {
            let samples = &self.samples;
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!(
                    "Terrain failed to settle for benchmark after {elapsed:.1}s \
                     ({} frames, {} columns, {} meshes, {} pending jobs, last inline progress {:?})",
                    samples.frames.len(),
                    metrics.columns,
                    metrics.meshes,
                    metrics.jobs,
                    samples.last_inline_progress,
                ),
            ));
        }
        let ready = if self.phase == Phase::Loading {
            if metrics.nearby_columns == 25 {
                self.nearby_data_ms.get_or_insert(elapsed * 1000.);
            }
            if metrics.nearby_meshes == 9 {
                self.nearby_meshes_ms.get_or_insert(elapsed * 1000.);
            }
            metrics.meshes == (2 * self.radius + 1).pow(2) as usize && metrics.jobs == 0
        } else {
            elapsed
                >= if self.phase == Phase::Idle
                    && matches!(self.route, Route::Land | Route::Water | Route::Cave)
                {
                    if self.thermal { 60. } else { 8. }
                } else {
                    self.phase.seconds()
                }
        };
        if ready {
            #[cfg(target_arch = "wasm32")]
            if self.phase == Phase::Loading {
                crate::web::benchmark_mark("settled");
            }
            self.finished
                .push(std::mem::take(&mut self.samples).finish(self.phase));
            // Ten one-minute windows after settlement, with no reload or
            // pause between windows. Preserve cold-start samples separately.
            let next = if self.thermal && self.phase == Phase::Idle && self.finished.len() <= 10 {
                Some(Phase::Idle)
            } else {
                self.phase.next(self.route)
            };
            let Some(next) = next else {
                let report = serde_json::json!({
                    "route": self.route,
                    "thermal": self.thermal,
                    "moving_creatures": if self.route == Route::Crowd { CROWD } else { 0 },
                    "creative_flight": self.route.flies(),
                    "hardware": self.hardware,
                    "presentation": self.presentation,
                    "timing": if self.presentation.timing == Timing::Completed {
                        "interval after GPU-completed scene draw"
                    } else {
                        "application frame interval without a GPU completion wait"
                    },
                    "seed": SEED,
                    "view_chunks": self.radius,
                    "nearby_data_ms": self.nearby_data_ms,
                    "nearby_meshes_ms": self.nearby_meshes_ms,
                    "requested_framebuffer_pixels": self.framebuffer,
                    "framebuffer_pixels": size,
                    "world_pixels": crate::resolution::pixels(size, self.resolution),
                    "world_resolution_percent": self.resolution,
                    "total_seconds": (now-self.started).as_secs_f32(),
                    "stages": self.finished
                });
                return Ok(ControlFlow::Break(report));
            };
            self.phase = next;
            self.stage_start = now;
        }
        let t = (now - self.stage_start).as_secs_f32();
        let x = match self.phase {
            Phase::Warm => 4. + 12. * (std::f32::consts::TAU * t / self.phase.seconds()).sin(),
            Phase::Outbound => 4. + 384. * t / self.phase.seconds(),
            Phase::Return => 388. - 384. * t / self.phase.seconds(),
            _ => self.route.origin()[0],
        };
        let edit = if self.phase == Phase::Edits {
            let i = (t * 10.) as u32;
            if self.last_edit != Some(i) {
                self.last_edit = Some(i);
                self.samples.terrain.requested_edits += 1;
                if self.pending_edit.replace(now).is_some() {
                    self.samples.terrain.superseded_edits += 1;
                }
                Some(i.is_multiple_of(2))
            } else {
                None
            }
        } else {
            None
        };
        Ok(ControlFlow::Continue(RoutePose {
            x,
            yaw: match self.phase {
                Phase::Return => -std::f32::consts::FRAC_PI_2,
                Phase::Pan => std::f32::consts::FRAC_PI_2 + t * std::f32::consts::FRAC_PI_3,
                _ => std::f32::consts::FRAC_PI_2,
            },
            edit,
        }))
    }
}

// Shuttle across the two nearest chunk boundaries at full flight speed.
// Keep facing east during the warm pass so the crowd remains in view.
fn flight_input(phase: Phase, seconds: f32) -> f32 {
    match phase {
        Phase::Warm if (1.5..4.5).contains(&seconds) => -1.,
        Phase::Warm | Phase::Outbound | Phase::Return => 1.,
        _ => 0.,
    }
}

#[test]
fn warm_flight_is_moving_and_returns_to_the_start() {
    let input = (0..360)
        .map(|i| flight_input(Phase::Warm, i as f32 / 60.))
        .collect::<Vec<_>>();
    assert_eq!(input.iter().sum::<f32>(), 0.);
    assert_eq!(input.iter().map(|v| v.abs()).sum::<f32>(), 360.);
    assert_eq!(flight_input(Phase::Idle, 1.), 0.);
    assert_eq!(flight_input(Phase::Edits, 1.), 0.);
}

#[test]
fn framebuffer_samples_follow_completed_draws_even_during_a_resize() {
    let receipt = DrawReceipt::default();
    assert!(receipt.take().is_none());
    let target = [1920, 1080];
    let mut stage = Samples::default();
    for (size, actors) in [([3456, 2160], 0), ([3456, 1930], 12), (target, 512)] {
        receipt.record(size, actors);
        stage.observe_draw(receipt.take().unwrap(), target);
        stage.observe_frame(Duration::from_millis(10));
        assert!(receipt.take().is_none());
    }
    let cold = stage.finish(Phase::Loading);
    assert_eq!(cold.frames, 3);
    assert_eq!(cold.first_framebuffer_pixels, Some([3456, 2160]));
    assert_eq!(cold.frames_outside_target, 2);
    assert_eq!(
        (cold.min_creature_instances, cold.max_creature_instances),
        (0, 512)
    );

    let mut next = Samples::default();
    // As with the draw count, sample the latest callback once.
    receipt.record([2560, 1440], 7);
    receipt.record(target, 3);
    next.observe_draw(receipt.take().unwrap(), target);
    next.observe_frame(Duration::from_millis(10));
    let warm = next.finish(Phase::Idle);
    assert_eq!(warm.first_framebuffer_pixels, Some(target));
    assert_eq!(warm.frames_outside_target, 0);
    assert_eq!(
        (warm.min_creature_instances, warm.max_creature_instances),
        (3, 3)
    );
}

#[test]
fn long_frame_counts_use_strict_thresholds_and_reset_between_stages() {
    let mut samples = Samples::default();
    for ns in [33_299_999, 33_300_000, 33_300_001, 50_000_000, 50_000_001] {
        samples.observe_frame(Duration::from_nanos(ns));
    }
    samples.simulation.extend([0.5, 1.]);
    let cold = std::mem::take(&mut samples).finish(Phase::Loading);
    assert_eq!((cold.frames, cold.simulation_samples), (5, 2));
    assert_eq!((cold.over_33_3_ms, cold.over_50_ms), (3, 1));
    samples.observe_frame(Duration::from_millis(12));
    let warm = samples.finish(Phase::Warm);
    assert_eq!((warm.frames, warm.simulation_samples), (1, 0));
    assert_eq!((warm.over_33_3_ms, warm.over_50_ms), (0, 0));
}

#[test]
fn camera_motion_is_distinct_from_frame_throughput() {
    let mut samples = Samples::default();
    for x in [0., 0., 0.25, 0.5] {
        samples.observe_camera(glam::vec3(x, 80., 0.));
    }
    for ms in [1, 5, 6, 20] {
        samples.observe_frame(Duration::from_millis(ms));
    }
    let stats = samples.finish(Phase::Warm);
    assert_eq!(stats.frames, 4);
    assert_eq!(stats.average_fps, 125.);
    assert_eq!(stats.moving_frames, 2);
    assert_eq!(stats.travel_blocks, 0.5);
    assert_eq!((stats.over_5_ms, stats.over_16_67_ms), (2, 1));
}

// Keep projected density stable even on the return leg. Re-anchor
// before the normal AI, collision, visibility and GPU updates each tick.
const CROWD: usize = 512;
pub fn move_crowd(life: &mut rustcraft_survival::life::Life, feet: [f32; 3], yaw: f32, tick: u32) {
    use rustcraft_survival::life::{Body, Creature::*};
    if life.time == 0 {
        let herd = [Pig, Sheep, Chicken, Cow];
        for i in 0..CROWD {
            let kind = herd[i % herd.len()];
            life.entity([0.; 3], Body::Creature(kind), kind.species().health);
        }
    }
    for (i, e) in life.entities.iter_mut().take(CROWD).enumerate() {
        let t = tick as f32 / 25. + i as f32 * 1.73;
        let d = 7. + (i / 32) as f32 * 1.6;
        e.at = [
            feet[0] + yaw.sin() * (d + 0.6 * t.sin()),
            feet[1] - 3. + 0.4 * t.cos(),
            feet[2] + (i % 32) as f32 * 1.3 - 20. + t.cos(),
        ];
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn crowd_exercises_the_visible_entity_cap_on_both_legs() -> io::Result<()> {
    use crate::slots::{self, Slot};
    let root = tempfile::tempdir()?;
    let (mut slot, mut world) = Slot::create(root.path(), "Crowd".into(), SEED)?;
    let p = [0., FLIGHT_ORIGIN[1], 0.];
    for (i, sign) in [1., -1.].into_iter().enumerate() {
        let life = &mut slot.info.life;
        move_crowd(life, p, sign * std::f32::consts::FRAC_PI_2, i as u32);
        life.tick(&mut world, &[p]);
        let visible = life.visible(p);
        assert_eq!(visible.len(), CROWD);
        assert!(visible.iter().all(|e| e.at[0] * sign > 5.));

        // A real autosave runs during the route. Reopen before turning back.
        slot.save(&world)?;
        drop(slot);
        let (path, _) = slots::list(root.path())?.pop().unwrap();
        (slot, world) = Slot::open(path)?;
        assert_eq!(slot.info.life.visible(p).len(), CROWD);
    }
    Ok(())
}

#[test]
fn flight_corridor_clears_the_seeded_terrain_in_both_directions() {
    use rustcraft_voxel::{World, player::Player};
    let mut w = World::new(SEED);
    let mut player = Player::new(SEED);
    player.relocate(FLIGHT_ORIGIN);
    player.yaw = std::f32::consts::FRAC_PI_2;
    let mut far = 0.;
    for phase in [Phase::Warm, Phase::Outbound, Phase::Return] {
        if phase == Phase::Return {
            player.yaw = -player.yaw;
        }
        let mut travelled = 0.;
        for tick in 0..(phase.seconds() * 60.) as i32 {
            let start = player.feet[0];
            player.fly(
                &mut w,
                glam::Vec2::Y * flight_input(phase, tick as f32 / 60.),
                0.,
                1. / 60.,
            );
            travelled += (player.feet[0] - start).abs();
        }
        if phase == Phase::Outbound {
            far = player.feet[0];
        }
        assert!(
            (travelled - 10.9 * phase.seconds()).abs() < 0.1,
            "{} stopped at {:?} after {} blocks",
            phase.name(),
            player.feet,
            travelled
        );
    }
    assert!(far > 178.);
    assert!((player.feet[0] - FLIGHT_ORIGIN[0]).abs() < 0.05);
}

#[test]
fn distance_counts_rendered_motion_and_reversals_within_one_stage() {
    let mut stage = Samples::default();
    let origin = glam::Vec3::from(FLIGHT_ORIGIN);
    for _ in 0..120 {
        stage.observe_camera(origin);
    }
    assert_eq!(stage.travel_blocks, 0.);
    stage.observe_camera(origin + glam::Vec3::X * 32.);
    stage.observe_camera(origin);
    assert_eq!(stage.travel_blocks, 64.);
    let mut next = Samples::default();
    next.observe_camera(origin - glam::Vec3::Y);
    assert_eq!(next.travel_blocks, 0.);
}

#[test]
fn only_advancing_inline_terrain_can_extend_the_loading_deadline() {
    let mut ordinary = Samples::default();
    assert!(!ordinary.loading_timed_out(120., false));
    assert!(ordinary.loading_timed_out(120.1, false));

    let mut stalled = Samples::default();
    assert!(!stalled.loading_timed_out(110., true));
    assert!(!stalled.loading_timed_out(140., false));
    assert!(stalled.loading_timed_out(140.1, false));

    let mut slow = Samples::default();
    for time in (100..=300).step_by(10) {
        assert!(!slow.loading_timed_out(time as f32, true));
    }
    assert!(slow.loading_timed_out(300.1, true));
}

#[test]
fn report_uses_exact_refresh_thresholds_and_nearest_rank() {
    let mut samples = Samples::default();
    for ns in [8_333_333, 8_333_334, 16_666_666, 16_666_667, 1, 20_000_000] {
        samples.observe_frame(Duration::from_nanos(ns));
    }
    let stats = samples.finish(Phase::Warm);
    assert_eq!((stats.over_8_33_ms, stats.over_16_67_ms), (4, 2));
    assert_eq!(stats.longest_streak_over_8_33_ms, 3);
    assert!((stats.frame_stddev_ms - 6.8).abs() < 0.2);
    let mut samples = Samples::default();
    for us in (1..=1000).rev() {
        samples.observe_frame(Duration::from_micros(us));
    }
    let report = samples.finish(Phase::Warm);
    assert!((report.frame_p99_9_ms - 0.999).abs() < 1e-6);
    assert!((report.frame_p99_ms - 0.99).abs() < 1e-6);
}

// An enclosed, lit room under the same surface as the camera fixture.
pub fn chamber(world: &mut rustcraft_voxel::World) {
    use rustcraft_voxel::Block;
    for x in 2..=14 {
        for z in 2..=14 {
            for y in -30..=-18 {
                let outer = x == 2 || x == 14 || z == 2 || z == 14 || y == -30 || y == -18;
                let block = if [x, y, z] == [12, -24, 8] {
                    Block::Glowstone
                } else if outer {
                    Block::Stone
                } else {
                    Block::Air
                };
                world.set(x, y, z, block);
            }
        }
    }
}

#[test]
fn static_routes_hold_the_same_camera_and_end_after_idle() {
    for route in [Route::Land, Route::Water, Route::Cave] {
        assert!(route.camera_only());
        assert!(Phase::Loading.next(route) == Some(Phase::Idle));
        assert!(Phase::Idle.next(route).is_none());
    }
    let mut w = rustcraft_voxel::World::new(SEED);
    let [x, _, z] = Route::Water.origin().map(|n| n as i32);
    for dx in [-16, 0, 16] {
        for dz in [-16, 0, 16] {
            assert!(w.get(x + dx, 62, z + dz).is_water());
        }
    }
    chamber(&mut w);
    assert!(w.get(8, -26, 8).is_air());
    assert_eq!(w.get(14, -26, 8), rustcraft_voxel::Block::Stone);
}
