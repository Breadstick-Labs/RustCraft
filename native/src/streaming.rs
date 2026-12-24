pub(crate) use crate::terrain::neighbors;
use crate::terrain::{ColumnLighting, ColumnMesh, column_quads};
use crate::workers::Workers;
use rustcraft_voxel::{ChunkPos, Column, World};
use std::collections::{HashMap, HashSet};

#[cfg(all(test, not(target_arch = "wasm32")))]
mod replay;

pub const VIEW_DISTANCE: i32 = 8;
const MAX_UPLOADS: usize = 8;
const UPLOAD_BUDGET: std::time::Duration = std::time::Duration::from_micros(750);
const MAX_UPLOAD_BYTES: usize = 2 * 1024 * 1024;

fn near(p: ChunkPos, center: ChunkPos, radius: i32) -> bool {
    p.x.abs_diff(center.x) <= radius as u32 && p.z.abs_diff(center.z) <= radius as u32
}

enum Job {
    Generate(rustcraft_voxel::Generator, u64, ChunkPos),
    Mesh {
        ticket: u64,
        pos: ChunkPos,
        // Keep the center and its light apron in one allocation off the queue.
        columns: Box<[Column; 9]>,
    },
}
enum Finished {
    Generated(ChunkPos, Box<Column>),
    Meshed(u64, ChunkPos, ColumnMesh, ColumnLighting),
}
fn run(job: Job) -> Finished {
    match job {
        Job::Generate(generator, seed, p) => {
            Finished::Generated(p, Box::new(generator.column(seed, p)))
        }
        Job::Mesh {
            ticket,
            pos,
            columns,
        } => {
            let [column, sides @ ..] = columns.as_ref();
            let sides = sides.each_ref().map(Some);
            let (quads, light) = column_quads(pos, column, sides);
            Finished::Meshed(ticket, pos, quads, light)
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Metrics {
    pub columns: usize,
    pub meshes: usize,
    pub jobs: usize,
    pub mesh_bytes: usize,
}

pub enum MeshUpdate<'a> {
    Remove(ChunkPos),
    Upload(ChunkPos, &'a ColumnMesh, ColumnLighting),
}

struct ReadyMesh {
    pos: ChunkPos,
    quads: ColumnMesh,
    light: ColumnLighting,
}

pub struct TerrainStream {
    pool: Workers<Job, Finished>,
    pending_generation: HashSet<ChunkPos>,
    pending_mesh: HashMap<ChunkPos, u64>,
    invalid: HashSet<ChunkPos>,
    // One local edit can change the geometry of up to four resident columns.
    // Keep their old meshes visible until all sides of the seam are ready.
    seam: Vec<ChunkPos>,
    staged: Vec<ReadyMesh>,
    resident: HashMap<ChunkPos, usize>,
    order: Vec<ChunkPos>,
    radius: i32,
    settled: bool,
    center: Option<ChunkPos>,
    next_ticket: u64,
    pub metrics: Metrics,
}

impl Default for TerrainStream {
    fn default() -> Self {
        let n = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .saturating_sub(1)
            .clamp(1, 6);
        Self::new(n)
    }
}
impl TerrainStream {
    pub fn set_radius(&mut self, radius: i32) {
        let radius = radius.clamp(4, 12);
        if self.radius != radius {
            self.radius = radius;
            self.center = None;
        }
    }
    pub(crate) fn draw_order(&self) -> &[ChunkPos] {
        &self.order
    }
    /// The nine nearest columns surround the player even at a chunk corner.
    pub(crate) fn spawn_progress(&self) -> f32 {
        let ready = self
            .order
            .iter()
            .take(9)
            .filter(|p| self.resident.contains_key(*p))
            .count();
        ready as f32 / 9.
    }
    pub fn new(workers: usize) -> Self {
        Self {
            pool: Workers::new(workers, run),
            pending_generation: Default::default(),
            pending_mesh: Default::default(),
            invalid: Default::default(),
            seam: vec![],
            staged: vec![],
            resident: Default::default(),
            order: vec![],
            radius: VIEW_DISTANCE,
            settled: false,
            center: None,
            next_ticket: 0,
            metrics: Metrics::default(),
        }
    }
    /// Emission and shadows travel up to fifteen blocks from an edit.
    pub fn invalidate(&mut self, x: i32, z: i32) {
        let p = ChunkPos {
            x: x.div_euclid(16),
            z: z.div_euclid(16),
        };
        self.settled = false;
        self.mark(p);
        let distance = |neighbor: ChunkPos| {
            let min_x = neighbor.x.saturating_mul(16);
            let min_z = neighbor.z.saturating_mul(16);
            let dx = x.abs_diff(x.clamp(min_x, min_x.saturating_add(15)));
            let dz = z.abs_diff(z.clamp(min_z, min_z.saturating_add(15)));
            (dx, dz)
        };
        // A batch of edits can reach an edge before the corner. Replace the
        // earlier seam only if this edit will re-mark every member of it.
        let join = self.resident.contains_key(&p)
            && self.seam.iter().all(|&q| {
                let (dx, dz) = distance(q);
                dx <= 1 && dz <= 1
            });
        if join {
            self.seam.clear();
        }
        for neighbor in neighbors(p) {
            let (dx, dz) = distance(neighbor);
            if dx.saturating_add(dz) <= 15 {
                self.mark(neighbor);
            }
            if join && dx <= 1 && dz <= 1 && self.resident.contains_key(&neighbor) {
                self.seam.push(neighbor);
            }
        }
        if join && !self.seam.is_empty() {
            self.seam.push(p);
        }
    }
    /// Network edits can touch any corner of the column. Both light and
    /// corner shading can reach a diagonal neighbor.
    pub fn invalidate_column(&mut self, pos: ChunkPos) {
        self.settled = false;
        self.mark(pos);
        for p in neighbors(pos) {
            self.mark(p);
        }
    }
    fn mark(&mut self, p: ChunkPos) {
        self.pending_mesh.remove(&p);
        self.staged.retain(|mesh| mesh.pos != p);
        if self.resident.contains_key(&p) {
            self.invalid.insert(p);
        }
    }
    fn recenter(
        &mut self,
        world: &mut World,
        center: ChunkPos,
        apply: &mut impl FnMut(MeshUpdate<'_>),
    ) {
        self.settled = false;
        self.center = Some(center);
        self.order.clear();
        let retain = self.radius + 1;
        for dz in -retain..=retain {
            for dx in -retain..=retain {
                self.order.push(ChunkPos {
                    x: center.x.saturating_add(dx),
                    z: center.z.saturating_add(dz),
                });
            }
        }
        self.order.sort_unstable_by_key(|p| {
            let dx = p.x.abs_diff(center.x);
            let dz = p.z.abs_diff(center.z);
            (dx * dx + dz * dz, p.x, p.z)
        });
        self.order.dedup();
        self.resident.retain(|&p, _| {
            if near(p, center, self.radius) {
                true
            } else {
                apply(MeshUpdate::Remove(p));
                false
            }
        });
        self.pending_mesh
            .retain(|&p, _| near(p, center, self.radius));
        self.invalid.retain(|&p| near(p, center, self.radius));
        if self.seam.iter().any(|p| !self.resident.contains_key(p)) {
            self.seam.clear();
            for mesh in self.staged.drain(..) {
                self.pending_mesh.remove(&mesh.pos);
            }
        }
        let evict: Vec<_> = world
            .loaded_positions()
            .filter(|&p| !near(p, center, retain))
            .collect();
        for p in evict {
            world.unload(p);
        }
    }
    pub fn advance(
        &mut self,
        world: &mut World,
        center: ChunkPos,
        mut apply: impl FnMut(MeshUpdate<'_>),
    ) {
        if self.center != Some(center) {
            self.recenter(world, center, &mut apply);
        }
        if self.settled {
            return;
        }
        let mut completed = 0;
        // A seam may also publish results held from an earlier frame.
        let allowance = MAX_UPLOADS - self.staged.len();
        let mut bytes = 0;
        let started = web_time::Instant::now();
        while completed < allowance && bytes < MAX_UPLOAD_BYTES {
            // Drain fast devices' backlogs at low refresh rates, but yield
            // between meshes on slower drivers. Always make progress.
            if completed > 0 && started.elapsed() >= UPLOAD_BUDGET {
                break;
            }
            match self.pool.poll() {
                None => break,
                Some(Finished::Generated(p, c)) => {
                    self.pending_generation.remove(&p);
                    if near(p, center, self.radius + 1) {
                        world.install(p, *c);
                    }
                }
                Some(Finished::Meshed(ticket, p, v, light)) => {
                    if self.pending_mesh.get(&p) != Some(&ticket) {
                        continue;
                    }
                    completed += 1;
                    let mesh = ReadyMesh {
                        pos: p,
                        quads: v,
                        light,
                    };
                    let mut upload = |mesh: ReadyMesh| {
                        self.pending_mesh.remove(&mesh.pos);
                        self.invalid.remove(&mesh.pos);
                        let size = mesh.quads.bytes.len();
                        self.resident.insert(mesh.pos, size);
                        apply(MeshUpdate::Upload(mesh.pos, &mesh.quads, mesh.light));
                        bytes += size;
                    };
                    if self.seam.contains(&p) {
                        // Keep the ticket so another edit can cancel this snapshot.
                        self.staged.push(mesh);
                        if self.staged.len() == self.seam.len() {
                            self.seam.clear();
                            self.staged.drain(..).for_each(upload);
                        }
                    } else {
                        upload(mesh);
                    }
                }
            }
        }
        for &p in self.seam.iter().chain(&self.order) {
            if !self.pool.available() {
                break;
            }
            let Some(column) = world.loaded(p) else {
                if self.pending_generation.insert(p) {
                    self.pool
                        .submit(Job::Generate(world.generator(), world.seed(), p));
                }
                continue;
            };
            if !near(p, center, self.radius)
                || self.pending_mesh.contains_key(&p)
                || (self.resident.contains_key(&p) && !self.invalid.contains(&p))
            {
                continue;
            }
            // Keep an apron of real terrain so light propagates across diagonal borders.
            let [
                Some(w),
                Some(e),
                Some(n),
                Some(s),
                Some(nw),
                Some(ne),
                Some(sw),
                Some(se),
            ] = neighbors(p).map(|pos| world.loaded(pos))
            else {
                continue;
            };
            let ticket = self.next_ticket;
            self.next_ticket += 1;
            self.pending_mesh.insert(p, ticket);
            self.pool.submit(Job::Mesh {
                ticket,
                pos: p,
                columns: Box::new([
                    column.clone(),
                    w.clone(),
                    e.clone(),
                    n.clone(),
                    s.clone(),
                    nw.clone(),
                    ne.clone(),
                    sw.clone(),
                    se.clone(),
                ]),
            });
        }
        self.settled = self.pool.outstanding() == 0
            && self.resident.len() == (2 * self.radius + 1).pow(2) as usize
            && self.invalid.is_empty();
        self.metrics = Metrics {
            columns: world.loaded_count(),
            meshes: self.resident.len(),
            jobs: self.pool.outstanding(),
            mesh_bytes: self.resident.values().sum(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use web_time::{Duration, Instant};

    #[test]
    fn spawn_waits_for_the_neighborhood_not_nine_arbitrary_meshes() {
        let mut stream = TerrainStream::new(1);
        let center = ChunkPos { x: -5, z: 3 };
        stream.recenter(&mut World::new(73), center, &mut |_| {});
        assert_eq!(stream.spawn_progress(), 0.);
        for &p in &stream.order[1..=9] {
            stream.resident.insert(p, 1);
        }
        assert!(stream.spawn_progress() < 1.);
        stream.resident.insert(center, 1);
        assert_eq!(stream.spawn_progress(), 1.);
    }

    #[test]
    fn edits_and_teleports_cancel_stale_mesh_tickets() {
        let mut stream = TerrainStream::new(1);
        let p = ChunkPos { x: -1, z: 0 };
        let q = ChunkPos { x: 0, z: 0 };
        stream.pending_mesh.extend([(p, 1), (q, 2)]);
        stream.resident.extend([(p, 24), (q, 24)]);
        stream.invalidate(-1, 8);
        assert!(stream.pending_mesh.is_empty());
        assert_eq!(stream.invalid.len(), 2);
        let mut removed = vec![];
        stream.recenter(
            &mut World::new(1),
            ChunkPos { x: 100, z: 0 },
            &mut |event| {
                if let MeshUpdate::Remove(p) = event {
                    removed.push(p);
                }
            },
        );
        assert_eq!(removed.len(), 2);
        assert!(stream.invalid.is_empty());
    }

    #[test]
    fn a_corner_edit_replaces_the_visible_seam_in_one_frame() {
        check_corner_upload(|world, stream| {
            world.set(0, 66, 0, rustcraft_voxel::Block::GlassPane);
            stream.invalidate(0, 0);
        });
    }

    #[test]
    fn sorted_wire_edits_publish_both_sides_of_a_corner_in_one_frame() {
        use rustcraft_voxel::Block;
        check_corner_upload(|world, stream| {
            // Life::take_changes sends the first edge before the corner.
            for x in -2..=2 {
                let block = if x == 0 {
                    Block::DownButton
                } else {
                    Block::LitWire
                };
                world.set(x, 110, 0, block);
                stream.invalidate(x, 0);
            }
        });
    }

    fn check_corner_upload(edit: impl FnOnce(&mut World, &mut TerrainStream)) {
        let mut stream = TerrainStream::new(1);
        let mut world = World::new(64);
        let center = ChunkPos { x: 0, z: 0 };
        stream.recenter(&mut world, center, &mut |_| {});
        let seam = [
            center,
            ChunkPos { x: -1, z: 0 },
            ChunkPos { x: 0, z: -1 },
            ChunkPos { x: -1, z: -1 },
        ];
        for p in seam {
            stream.resident.insert(p, 64);
            for q in neighbors(p) {
                world.column(q);
            }
        }
        edit(&mut world, &mut stream);
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let mut updated = HashSet::new();
            stream.advance(&mut world, center, |change| {
                if let MeshUpdate::Upload(pos, ..) = change
                    && seam.contains(&pos)
                {
                    updated.insert(pos);
                    // Simulate a driver that exhausts a frame's upload budget.
                    std::thread::sleep(Duration::from_millis(2));
                }
            });
            if !updated.is_empty() {
                assert_eq!(updated, HashSet::from(seam));
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
    }

    #[test]
    fn another_edit_or_a_view_change_discards_staged_seam_meshes() {
        let mut stream = TerrainStream::new(1);
        let left = ChunkPos { x: -1, z: 0 };
        let right = ChunkPos { x: 0, z: 0 };
        stream.resident.extend([(left, 64), (right, 64)]);
        stream.invalidate(-1, 8);
        let stage_right = |stream: &mut TerrainStream| {
            stream.pending_mesh.insert(right, 7);
            stream.staged.push(ReadyMesh {
                pos: right,
                quads: ColumnMesh::default(),
                light: ColumnLighting::default(),
            });
        };
        stage_right(&mut stream);
        stream.invalidate(0, 8);
        assert!(stream.staged.is_empty());
        assert!(stream.pending_mesh.is_empty());
        assert_eq!(stream.seam.len(), 2);
        stage_right(&mut stream);
        let edge = ChunkPos {
            x: stream.radius,
            z: 0,
        };
        stream.recenter(&mut World::new(64), edge, &mut |_| {});
        assert!(stream.seam.is_empty());
        assert!(stream.staged.is_empty());
        assert!(stream.pending_mesh.is_empty());
        assert_eq!(stream.invalid, HashSet::from([right]));
    }

    #[test]
    fn replacing_a_network_column_invalidates_all_four_diagonals() {
        let mut stream = TerrainStream::new(1);
        let center = ChunkPos { x: -1, z: 1 };
        for p in std::iter::once(center).chain(neighbors(center)) {
            stream.pending_mesh.insert(p, 1);
            stream.resident.insert(p, 64);
        }
        stream.invalidate_column(center);
        assert_eq!(stream.invalid.len(), 9);
        assert!(stream.pending_mesh.is_empty());
    }

    #[test]
    fn crossing_a_boundary_updates_both_meshes_and_evicts_distant_terrain() {
        let mut stream = TerrainStream::new(2);
        let mut w = World::new(9472);
        let deadline = Instant::now() + Duration::from_secs(60);
        let center = ChunkPos { x: 0, z: 0 };
        let neighbor = ChunkPos { x: 1, z: 0 };
        let settle = |stream: &mut TerrainStream, w: &mut World, p, targets: &[ChunkPos]| {
            let mut missing: HashSet<_> = targets.iter().copied().collect();
            while !missing.is_empty() {
                stream.advance(w, p, |update| {
                    if let MeshUpdate::Upload(q, v, _) = update {
                        assert!(!v.bytes.is_empty());
                        missing.remove(&q);
                    }
                });
                assert!(Instant::now() < deadline, "mesh timeout");
                std::thread::yield_now();
            }
        };
        settle(&mut stream, &mut w, center, &[center, neighbor]);
        w.set(15, 100, 0, rustcraft_voxel::Block::Stone);
        stream.invalidate(15, 0);
        settle(&mut stream, &mut w, center, &[center, neighbor]);
        let distant = ChunkPos { x: 256, z: -200 };
        settle(&mut stream, &mut w, distant, &[distant]);
        assert!(w.loaded(center).is_none());
        assert!(
            stream.metrics.jobs <= 4
                && stream.metrics.columns <= 361
                && stream.metrics.meshes <= 289
        );
        assert!(stream.metrics.mesh_bytes > 0);
    }
}

#[cfg(test)]
mod performance_gate {
    use super::*;
    use web_time::{Duration, Instant};

    #[test]
    #[ignore = "CPU microbenchmark, run alone with --ignored --nocapture"]
    fn lit_mesh_throughput() {
        use rustcraft_voxel::Generator;
        for generator in [Generator::Cages, Generator::Tall] {
            println!("{generator:?}");
            benchmark_mesh(generator);
        }
    }

    fn benchmark_mesh(generator: rustcraft_voxel::Generator) {
        let mut world = World::with_generator(9472, generator);
        let corpus: Vec<_> = (0..64)
            .map(|x| {
                let p = ChunkPos { x, z: x % 3 - 1 };
                (
                    p,
                    world.column(p).clone(),
                    neighbors(p).map(|q| world.column(q).clone()),
                )
            })
            .collect();
        let mut samples = [Duration::ZERO; 5];
        for sample in &mut samples {
            let start = Instant::now();
            let mut elapsed = Duration::ZERO;
            let mut digest = 0_u64;
            let mut mesh_bytes = 0;
            let mut light_bytes = 0;
            let mut quads = 0;
            for (pos, column, sides) in &corpus {
                let before = Instant::now();
                let (mesh, light) = column_quads(*pos, column, sides.each_ref().map(Some));
                elapsed += before.elapsed();
                mesh_bytes += mesh.bytes.len();
                light_bytes += light.cells.len();
                quads += mesh.len();
                for &b in mesh.bytes.iter().chain(light.cells.iter()) {
                    digest = digest.wrapping_mul(16777619) ^ u64::from(b);
                }
            }
            *sample = elapsed;
            println!(
                "64 columns {elapsed:?}, including checksum {:?}, digest {digest:x}, quads {quads}, mesh bytes {mesh_bytes}, light bytes {light_bytes}",
                start.elapsed()
            );
        }
        samples.sort_unstable();
        println!("Median per column {:?}", samples[2] / corpus.len() as u32);
    }

    #[test]
    fn eight_chunk_residency_stays_bounded_on_route() {
        let mut stream = TerrainStream::new(4);
        let mut world = World::new(9472);
        let mut initial_bytes = None;
        let mut peak_bytes = 0;
        let deadline = Instant::now() + Duration::from_secs(120);
        // Include the adjacent chunks reached during warm traversal.
        for x in [0, -1, 0, 1, 8, 16, 24, 32, 24, 16, 8, 0] {
            let start = Instant::now();
            loop {
                stream.advance(&mut world, ChunkPos { x, z: 0 }, |_| {});
                let m = stream.metrics;
                assert!(m.jobs <= 8 && m.columns <= 361 && m.meshes <= 289);
                if stream.settled {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "terrain took over two minutes to reach a steady state"
                );
                std::thread::sleep(Duration::from_millis(1));
            }
            let m = stream.metrics;
            assert_eq!((m.columns, m.meshes, m.jobs), (361, 289, 0));
            assert!(m.mesh_bytes > 0);
            peak_bytes = peak_bytes.max(m.mesh_bytes);
            let rss = memory_stats::memory_stats().map(|s| s.physical_mem);
            println!(
                "chunk={x},0 ready_ms={} resident_columns={} meshes={} mesh_bytes={} process_rss={rss:?}",
                start.elapsed().as_millis(),
                m.columns,
                m.meshes,
                m.mesh_bytes
            );
            if x == 0 {
                assert_eq!(*initial_bytes.get_or_insert(m.mesh_bytes), m.mesh_bytes);
            }
        }
        assert!(
            peak_bytes < 16 * 1024 * 1024,
            "reference terrain mesh budget exceeded at {peak_bytes} bytes"
        );
    }
}

#[test]
fn smaller_view_evicts_the_outer_ring_without_moving() {
    let mut stream = TerrainStream::new(1);
    let mut world = World::new(1);
    let center = ChunkPos::at(0, 0);
    let outer = ChunkPos::at(80, 0);
    stream.center = Some(center);
    stream.resident.insert(outer, 4);
    stream.set_radius(4);
    let mut removed = false;
    stream.advance(&mut world, center, |u| {
        removed |= matches!(u,MeshUpdate::Remove(p) if p==outer)
    });
    assert!(removed);
    assert_eq!(stream.draw_order().len(), 121);
    stream.set_radius(12);
    stream.advance(&mut world, center, |_| {});
    assert_eq!(stream.draw_order().len(), 729);
}

#[test]
fn one_worker_recovers_from_rapid_turns_and_range_changes() {
    use web_time::{Duration, Instant};
    let mut stream = TerrainStream::new(1);
    let mut w = World::new(9472);
    let mut gpu = HashSet::new();
    let mut advance = |s: &mut TerrainStream, w: &mut World, c: ChunkPos, r: i32| {
        s.set_radius(r);
        let mut uploads = 0;
        s.advance(w, c, |update| match update {
            MeshUpdate::Remove(p) => {
                gpu.remove(&p);
            }
            MeshUpdate::Upload(p, ..) => {
                assert!(near(p, c, r));
                gpu.insert(p);
                uploads += 1;
            }
        });
        assert!(uploads <= MAX_UPLOADS);
        assert!(s.metrics.jobs <= 2);
        assert!(s.metrics.columns <= (2 * r + 3).pow(2) as usize);
        assert!(gpu.iter().all(|p| near(*p, c, r)));
        assert_eq!(s.metrics.meshes, gpu.len());
    };
    // Do not wait for jobs to complete between recenter requests.
    for i in 0..72 {
        let c = ChunkPos {
            x: if i % 2 == 0 { i } else { -i },
            z: i % 9 - 4,
        };
        advance(&mut stream, &mut w, c, [4, 8, 12][i as usize % 3]);
    }
    let start = Instant::now();
    loop {
        advance(&mut stream, &mut w, ChunkPos { x: 0, z: 0 }, 4);
        if stream.settled {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(60));
        std::thread::yield_now();
    }
    let m = stream.metrics;
    assert_eq!((m.jobs, m.columns, m.meshes), (0, 121, 81));
    println!(
        "single-worker recovery_ms={} terrain_bytes={}",
        start.elapsed().as_millis(),
        m.mesh_bytes
    );
}
