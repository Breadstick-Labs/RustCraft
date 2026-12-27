pub(crate) use crate::terrain::neighbors;
use crate::terrain::{ColumnLighting, ColumnMesh, column_quads};
#[cfg(not(target_arch = "wasm32"))]
type Pool = crate::workers::Workers<Queued, (Finished, WorkerTime)>;
#[cfg(target_arch = "wasm32")]
#[path = "web/workers.rs"]
mod workers;
#[cfg(target_arch = "wasm32")]
use workers::Workers as Pool;
#[cfg(any(test, target_arch = "wasm32"))]
mod packet;
use rustcraft_voxel::{ChunkPos, Column, World};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Weak};
use web_time::Instant;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod replay;

mod edits;
mod enclosure;
mod recent;
mod sparse;

pub const VIEW_DISTANCE: i32 = 8;
const MAX_UPLOADS: usize = 8;
const UPLOAD_BUDGET: std::time::Duration = std::time::Duration::from_micros(750);
const MAX_UPLOAD_BYTES: usize = 2 * 1024 * 1024;

fn near(p: ChunkPos, center: ChunkPos, radius: i32) -> bool {
    p.x.abs_diff(center.x) <= radius as u32 && p.z.abs_diff(center.z) <= radius as u32
}

// Pair adjacent requests in the priority list. This amortizes waiting
// for another frame to refill the native pool. Keep browser transfers to
// one column so the frame thread can yield between installations.
type Request = smallvec::SmallVec<[ChunkPos; 2]>;
const BATCH: usize = if cfg!(target_arch = "wasm32") { 1 } else { 2 };

enum Job {
    Generate(rustcraft_voxel::Generator, u64, Request),
    Mesh {
        ticket: u64,
        pos: ChunkPos,
        // Keep the center and its light apron in one allocation off the queue.
        columns: Box<[Column; 9]>,
    },
}
enum Finished {
    Cancelled(Job),
    Generated(Vec<(ChunkPos, Column, u64)>),
    Meshed(u64, ChunkPos, ColumnMesh, ColumnLighting),
}
fn run(job: Job) -> Finished {
    match job {
        Job::Generate(generator, seed, positions) => Finished::Generated(
            positions
                .into_iter()
                .map(|p| {
                    let start = Instant::now();
                    let column = generator.column(seed, p);
                    (p, column, start.elapsed().as_micros() as u64)
                })
                .collect(),
        ),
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

// Measure queueing separately from work. Parallel worker times overlap
// and are reported in the frame that consumes the result.
type Queued = (Instant, Weak<()>, Job);

fn timed((queued, view, job): Queued) -> (Finished, WorkerTime) {
    let start = Instant::now();
    let result = if view.strong_count() > 0 {
        run(job)
    } else {
        Finished::Cancelled(job)
    };
    (
        result,
        WorkerTime {
            wait_us: (start - queued).as_micros() as u64,
            work_us: start.elapsed().as_micros() as u64,
            #[cfg(target_arch = "wasm32")]
            transfer: Default::default(),
        },
    )
}

struct WorkerTime {
    wait_us: u64,
    work_us: u64,
    #[cfg(target_arch = "wasm32")]
    transfer: Transfer,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Transfer {
    remote: usize,
    inline: usize,
    input: usize,
    output: usize,
    encode_us: u64,
    decode_us: u64,
    peak: usize,
}

#[cfg(target_arch = "wasm32")]
impl std::ops::AddAssign for Transfer {
    fn add_assign(&mut self, other: Self) {
        self.remote += other.remote;
        self.inline += other.inline;
        self.input += other.input;
        self.output += other.output;
        self.encode_us += other.encode_us;
        self.decode_us += other.decode_us;
        self.peak = self.peak.max(other.peak);
    }
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Activity {
    pub generated: usize,
    pub restored: usize,
    pub meshed: usize,
    pub discarded: usize,
    pub cancelled: usize,
    pub queue_us: u64,
    pub generation_us: u64,
    pub mesh_light_us: u64,
    pub discarded_us: u64,
    pub upload_us: u64,
    #[cfg(target_arch = "wasm32")]
    pub transfer: Transfer,
}

impl std::ops::AddAssign for Activity {
    fn add_assign(&mut self, other: Self) {
        self.generated += other.generated;
        self.restored += other.restored;
        self.meshed += other.meshed;
        self.discarded += other.discarded;
        self.cancelled += other.cancelled;
        self.queue_us += other.queue_us;
        self.generation_us += other.generation_us;
        self.mesh_light_us += other.mesh_light_us;
        self.discarded_us += other.discarded_us;
        self.upload_us += other.upload_us;
        #[cfg(target_arch = "wasm32")]
        {
            self.transfer += other.transfer;
        }
    }
}

impl Activity {
    fn discard(&mut self, work_us: u64) {
        self.discarded += 1;
        self.discarded_us += work_us;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Metrics {
    pub columns: usize,
    pub meshes: usize,
    pub jobs: usize,
    pub mesh_bytes: usize,
    pub uploads: usize,
    pub upload_bytes: usize,
    pub nearby_columns: usize,
    pub nearby_meshes: usize,
    pub activity: Activity,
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
    // Drop the view before joining the pool when leaving a world. Queued
    // work then releases its slots without generating abandoned terrain.
    view: Arc<()>,
    pool: Pool,
    recent: recent::Recent,
    sparse: sparse::Sparse,
    pending_generation: HashSet<ChunkPos>,
    // Invalidating a ticket revokes permission to publish. Keep its
    // execution slot until the worker returns, so repeated edits to a
    // column queue at most one snapshot of it at a time.
    running: HashSet<ChunkPos>,
    pending_mesh: HashMap<ChunkPos, u64>,
    invalid: HashSet<ChunkPos>,
    // One local edit can change the geometry of up to four resident columns.
    // Keep their old meshes visible until all sides of the seam are ready.
    seam: Vec<ChunkPos>,
    deferred_seams: std::collections::VecDeque<smallvec::SmallVec<[ChunkPos; 4]>>,
    staged: Vec<ReadyMesh>,
    resident: HashMap<ChunkPos, usize>,
    order: Vec<ChunkPos>,
    radius: i32,
    settled: bool,
    enclosure: Option<enclosure::Enclosure>,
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
            self.recent = recent::Recent::default();
            self.radius = radius;
            self.center = None;
        }
    }
    pub(crate) fn draw_order(&self) -> &[ChunkPos] {
        &self.order
    }
    /// An old mesh stays resident while its replacement is being built.
    /// Only uploading the replacement clears the invalidation, even at seams.
    fn mesh_current(&self, pos: ChunkPos) -> bool {
        self.resident.contains_key(&pos) && !self.invalid.contains(&pos)
    }
    /// A predicted cube must not leave a hole while any footprint shared
    /// with a neighbor is still visible at an earlier revision. The four
    /// corners of the one-cell apron collapse to one column away from seams.
    pub(crate) fn cell_current(&self, [x, _, z]: [i32; 3]) -> bool {
        [x.saturating_sub(1), x.saturating_add(1)]
            .into_iter()
            .all(|cx| {
                [z.saturating_sub(1), z.saturating_add(1)]
                    .into_iter()
                    .all(|cz| self.mesh_current(ChunkPos::at(cx, cz)))
            })
    }
    /// The nine nearest columns surround the player even at a chunk corner.
    pub(crate) fn spawn_progress(&self) -> f32 {
        self.nearby_meshes() as f32 / 9.
    }
    fn nearby_meshes(&self) -> usize {
        self.order
            .iter()
            .take(9)
            .filter(|p| self.resident.contains_key(*p))
            .count()
    }
    pub fn new(workers: usize) -> Self {
        Self {
            view: Arc::new(()),
            pool: Pool::new(workers, timed),
            recent: Default::default(),
            sparse: Default::default(),
            pending_generation: Default::default(),
            running: Default::default(),
            pending_mesh: Default::default(),
            invalid: Default::default(),
            seam: vec![],
            deferred_seams: Default::default(),
            staged: vec![],
            resident: Default::default(),
            order: vec![],
            radius: VIEW_DISTANCE,
            settled: false,
            enclosure: None,
            center: None,
            next_ticket: 0,
            metrics: Metrics::default(),
        }
    }
    /// An edit can change up to fourteen subsequent light levels.
    /// A partial face can sample the outside cell and one lateral neighbor.
    pub fn invalidate(&mut self, x: i32, z: i32) {
        self.sparse.edit = self.settled.then_some([x, z]);
        let p = ChunkPos {
            x: x.div_euclid(16),
            z: z.div_euclid(16),
        };
        self.settled = false;
        self.enclosure = None;
        self.mark(p);
        let distance = |neighbor: ChunkPos| {
            let min_x = neighbor.x.saturating_mul(16);
            let min_z = neighbor.z.saturating_mul(16);
            let dx = x.abs_diff(x.clamp(min_x, min_x.saturating_add(15)));
            let dz = z.abs_diff(z.clamp(min_z, min_z.saturating_add(15)));
            (dx, dz)
        };
        let mut contact = smallvec::SmallVec::<[ChunkPos; 4]>::new();
        if self.resident.contains_key(&p) {
            contact.push(p);
        }
        for neighbor in neighbors(p) {
            let (dx, dz) = distance(neighbor);
            if dx.saturating_add(dz) <= 16 {
                self.mark(neighbor);
            }
            if dx <= 1 && dz <= 1 && self.resident.contains_key(&neighbor) {
                contact.push(neighbor);
            }
        }
        if contact.len() >= 2 {
            // A tick may touch several corners. Publish every affected
            // side together when the union fits one atomic upload. Keep
            // the original batch live if a larger change runs past the
            // per-frame cap. Additional independent groups wait their turn.
            contact.retain(|p| {
                !self.seam.contains(p) && !self.deferred_seams.iter().any(|s| s.contains(p))
            });
            if self.seam.len() + contact.len() <= MAX_UPLOADS {
                self.seam.extend(contact);
                self.seam.sort_unstable();
            } else if contact.len() > 1 {
                self.deferred_seams.push_back(contact);
            }
        }
    }
    /// Network edits can touch any corner of the column. Both light and
    /// corner shading can reach a diagonal neighbor.
    pub fn invalidate_column(&mut self, pos: ChunkPos) {
        self.sparse.edit = None;
        self.settled = false;
        self.enclosure = None;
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
        self.enclosure = None;
        // Adjacent views overlap heavily. Only cancel a whole queue when
        // even the two generation aprons are disjoint.
        if self
            .center
            .is_some_and(|p| !near(p, center, 2 * (self.radius + 1)))
        {
            self.view = Arc::new(());
        }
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
        self.deferred_seams.retain_mut(|seam| {
            seam.retain(|p| self.resident.contains_key(p));
            seam.len() >= 2
        });
        self.recent.recenter(world, center, retain);
        let evict: Vec<_> = world
            .loaded_positions()
            .filter(|&p| !near(p, center, retain))
            .collect();
        for p in evict {
            self.recent.evict(world, p, center, retain);
        }
    }
    pub fn advance(
        &mut self,
        world: &mut World,
        center: ChunkPos,
        mut apply: impl FnMut(MeshUpdate<'_>),
    ) {
        if self.center != Some(center) {
            self.sparse.edit = None;
            self.recenter(world, center, &mut apply);
        }
        self.metrics.uploads = 0;
        self.metrics.upload_bytes = 0;
        self.metrics.activity = Activity::default();
        if self.settled {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        self.pool.begin_frame();
        self.sparse.narrow(world, &mut self.invalid);
        let mut activity = Activity::default();
        let mut completed = 0;
        let mut uploads = 0;
        let mut polled = false;
        // A seam may also publish results held from an earlier frame.
        let allowance = MAX_UPLOADS - self.staged.len();
        let mut bytes = 0;
        let started = web_time::Instant::now();
        while completed < allowance && bytes < MAX_UPLOAD_BYTES {
            // Even generation and canceled jobs cost time. Allow at least one
            // result per frame and never interrupt an atomic seam upload.
            if polled && started.elapsed() >= UPLOAD_BUDGET {
                break;
            }
            polled = true;
            let Some((finished, time)) = self.pool.poll() else {
                break;
            };
            activity.queue_us += time.wait_us;
            #[cfg(target_arch = "wasm32")]
            {
                activity.transfer += time.transfer;
            }
            match finished {
                Finished::Cancelled(Job::Generate(_, _, positions)) => {
                    activity.cancelled += positions.len();
                    for p in positions {
                        self.pending_generation.remove(&p);
                    }
                }
                Finished::Cancelled(Job::Mesh { pos, .. }) => {
                    activity.cancelled += 1;
                    self.running.remove(&pos);
                    self.pending_mesh.remove(&pos);
                }
                Finished::Generated(columns) => {
                    activity.generated += columns.len();
                    activity.generation_us += time.work_us;
                    for (p, column, us) in columns {
                        self.pending_generation.remove(&p);
                        if near(p, center, self.radius + 1) && world.loaded(p).is_none() {
                            world.install(p, column);
                        } else {
                            activity.discard(us);
                        }
                    }
                }
                Finished::Meshed(ticket, p, v, light) => {
                    self.running.remove(&p);
                    activity.meshed += 1;
                    activity.mesh_light_us += time.work_us;
                    if self.pending_mesh.get(&p) != Some(&ticket) {
                        activity.discard(time.work_us);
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
                        let start = Instant::now();
                        apply(MeshUpdate::Upload(mesh.pos, &mesh.quads, mesh.light));
                        #[cfg(feature = "interaction-trace")]
                        if mesh.pos == ChunkPos::at(8, 5) {
                            crate::interaction::mark(
                                "upload",
                                0,
                                start.elapsed().as_micros() as u64,
                            );
                        }
                        activity.upload_us += start.elapsed().as_micros() as u64;
                        bytes += size;
                        uploads += 1;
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
        if self.seam.is_empty()
            && let Some(group) = self.deferred_seams.pop_front()
        {
            self.seam.extend(group);
        }
        let mut deferred = false;
        let mut batch = Request::new();
        let generate = |world: &World, batch: &mut Request| {
            (
                Instant::now(),
                Arc::downgrade(&self.view),
                Job::Generate(world.generator(), world.seed(), std::mem::take(batch)),
            )
        };
        #[cfg(target_arch = "wasm32")]
        let outstanding = self.pool.outstanding();
        for &p in self.seam.iter().chain(&self.order) {
            #[cfg(target_arch = "wasm32")]
            if self.pool.outstanding() > outstanding && started.elapsed() >= UPLOAD_BUDGET {
                deferred = true;
                break;
            }
            if !self.pool.available() {
                break;
            }
            let Some(column) = world.loaded(p) else {
                if self.recent.contains(p) {
                    if (polled || activity.restored != 0) && started.elapsed() >= UPLOAD_BUDGET {
                        deferred = true;
                        break;
                    }
                    self.recent.restore(world, p);
                    activity.restored += 1;
                } else if self.pending_generation.insert(p) {
                    batch.push(p);
                    if batch.len() == BATCH {
                        self.pool.submit(generate(world, &mut batch));
                    }
                }
                continue;
            };
            if !near(p, center, self.radius)
                || self.pending_mesh.contains_key(&p)
                || (self.resident.contains_key(&p) && !self.invalid.contains(&p))
                || self.running.contains(&p)
                || self.deferred_seams.iter().any(|s| s.contains(&p))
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
            // Never displace an earlier dependency with a lower-priority mesh.
            if !batch.is_empty() {
                self.pool.submit(generate(world, &mut batch));
                if !self.pool.available() {
                    break;
                }
            }
            let ticket = self.next_ticket;
            self.next_ticket += 1;
            self.running.insert(p);
            self.pending_mesh.insert(p, ticket);
            self.pool.submit((
                Instant::now(),
                Arc::downgrade(&self.view),
                Job::Mesh {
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
                },
            ));
        }
        if !batch.is_empty() {
            self.pool.submit(generate(world, &mut batch));
        }
        self.settled = !deferred
            && self.pool.outstanding() == 0
            && self.resident.len() == (2 * self.radius + 1).pow(2) as usize
            && self.invalid.is_empty();
        if self.settled {
            self.sparse.remember(world, &self.order);
        }
        self.metrics = Metrics {
            columns: world.loaded_count(),
            meshes: self.resident.len(),
            jobs: self.pool.outstanding(),
            mesh_bytes: self.resident.values().sum(),
            uploads,
            upload_bytes: bytes,
            nearby_columns: self
                .order
                .iter()
                .take(25)
                .filter(|p| world.loaded(**p).is_some())
                .count(),
            nearby_meshes: self.nearby_meshes(),
            activity,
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
    fn a_confirmed_preview_waits_for_the_last_visible_side_of_its_seam() {
        let mut stream = TerrainStream::new(1);
        let cell = [-1, -30, 0];
        let corner = ChunkPos::at(0, -1);
        for p in [
            ChunkPos::at(-1, 0),
            ChunkPos::at(0, 0),
            ChunkPos::at(-1, -1),
        ] {
            stream.resident.insert(p, 16);
        }
        assert!(!stream.cell_current(cell));
        assert!(stream.cell_current([-2, -30, 1]));
        stream.resident.insert(corner, 16);
        assert!(stream.cell_current(cell));
        stream.mark(corner);
        assert!(stream.mesh_current(ChunkPos::at(-1, 0)));
        assert!(!stream.cell_current(cell));
        stream.invalid.remove(&corner);
        assert!(stream.cell_current(cell));
    }

    #[test]
    fn the_edit_benchmark_waits_for_both_sides_of_the_actual_placement() {
        use crate::benchmark::Route;
        let mut stream = TerrainStream::new(1);
        let cell = Route::Camera.edit_cell(80.);
        assert_eq!(cell, [15, 118, 8]);
        assert_eq!(Route::Walk.edit_cell(-20.6), [15, -21, 8]);
        let west = ChunkPos::at(15, 8);
        let east = ChunkPos::at(16, 8);
        stream.resident.insert(west, 16);
        assert!(!stream.cell_current(cell));
        stream.resident.insert(east, 16);
        assert!(stream.cell_current(cell));
        stream.invalidate(cell[0], cell[2]);
        stream.invalid.remove(&west);
        assert!(!stream.cell_current(cell));
        stream.invalid.remove(&east);
        assert!(stream.cell_current(cell));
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
        let center = ChunkPos { x: 0, z: 0 };
        check_seam_upload(
            [
                center,
                ChunkPos { x: -1, z: 0 },
                ChunkPos { x: 0, z: -1 },
                ChunkPos { x: -1, z: -1 },
            ],
            edit,
        );
    }

    #[test]
    fn two_simultaneous_corner_edits_publish_all_eight_sides_in_one_frame() {
        let corner = |x| {
            [
                ChunkPos { x, z: 0 },
                ChunkPos { x: x - 1, z: 0 },
                ChunkPos { x, z: -1 },
                ChunkPos { x: x - 1, z: -1 },
            ]
        };
        let [a, b, c, d] = corner(0);
        let [e, f, g, h] = corner(2);
        check_seam_upload([a, b, c, d, e, f, g, h], |world, stream| {
            for x in [0, 32] {
                world.set(x, 100, 0, rustcraft_voxel::Block::Water);
                stream.invalidate(x, 0);
            }
        });
    }

    #[test]
    fn a_third_disjoint_corner_waits_for_a_separate_upload_budget() {
        let mut stream = TerrainStream::new(1);
        let mut world = World::new(64);
        let center = ChunkPos::at(0, 0);
        stream.recenter(&mut world, center, &mut |_| {});
        let corners = [0, 32, 64].map(|x| {
            [
                ChunkPos::at(x, 0),
                ChunkPos::at(x - 1, 0),
                ChunkPos::at(x, -1),
                ChunkPos::at(x - 1, -1),
            ]
        });
        for p in corners.into_iter().flatten() {
            stream.resident.insert(p, 64);
            for q in neighbors(p) {
                world.column(q);
            }
        }
        for x in [0, 32, 64] {
            world.set(x, 137, 0, rustcraft_voxel::Block::GlassPane);
            stream.invalidate(x, 0);
        }
        let start = Instant::now();
        loop {
            let mut updated = HashSet::new();
            stream.advance(&mut world, center, |update| {
                if let MeshUpdate::Upload(p, ..) = update {
                    updated.insert(p);
                }
            });
            assert!(updated.len() <= MAX_UPLOADS);
            for corner in corners {
                assert!(matches!(
                    corner.iter().filter(|&p| updated.contains(p)).count(),
                    0 | 4
                ));
            }
            if corners
                .into_iter()
                .flatten()
                .all(|p| stream.mesh_current(p))
            {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(15));
            std::thread::yield_now();
        }
    }

    fn check_seam_upload<const N: usize>(
        seam: [ChunkPos; N],
        edit: impl FnOnce(&mut World, &mut TerrainStream),
    ) {
        let mut stream = TerrainStream::new(1);
        let mut world = World::new(64);
        let center = ChunkPos { x: 0, z: 0 };
        stream.recenter(&mut world, center, &mut |_| {});
        for p in seam {
            assert!(!stream.mesh_current(p));
            stream.resident.insert(p, 64);
            assert!(stream.mesh_current(p));
            for q in neighbors(p) {
                world.column(q);
            }
        }
        edit(&mut world, &mut stream);
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            assert!(seam.iter().all(|&p| !stream.mesh_current(p)));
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
                assert!(seam.iter().all(|&p| stream.mesh_current(p)));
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
    fn edits_wait_for_one_obsolete_snapshot_then_upload_the_latest() {
        let mut stream = TerrainStream::new(2);
        let mut world = World::new(36);
        let p = ChunkPos::at(0, 0);
        for q in std::iter::once(p).chain(neighbors(p)) {
            world.column(q);
        }
        stream.recenter(&mut world, p, &mut |_| {});
        stream.order = vec![p];
        stream.resident.insert(p, 1);
        stream.running.insert(p);
        stream.pending_mesh.insert(p, 1);
        for _ in 0..8 {
            stream.invalidate(5, 5);
            stream.advance(&mut world, p, |_| panic!("stale result"));
            assert!(stream.pending_mesh.is_empty());
            assert!(stream.running.contains(&p));
        }
        stream.running.remove(&p);
        stream.advance(&mut world, p, |_| panic!("stale result"));
        assert_eq!(stream.pending_mesh.len(), 1);
        let deadline = Instant::now() + Duration::from_secs(10);
        while !stream.invalid.is_empty() {
            stream.advance(&mut world, p, |_| {});
            assert!(Instant::now() < deadline);
        }
        assert!(stream.running.is_empty());
    }

    #[test]
    fn disjoint_view_skips_queued_work_but_a_border_crossing_keeps_it() {
        let mut stream = TerrainStream::new(1);
        let mut world = World::new(777);
        let p = ChunkPos::at(0, 0);
        stream.recenter(&mut world, p, &mut |_| {});
        let view = Arc::downgrade(&stream.view);
        stream.recenter(&mut world, ChunkPos::at(16, 0), &mut |_| {});
        assert!(view.upgrade().is_some());
        stream.recenter(&mut world, ChunkPos::at(2000, 0), &mut |_| {});
        let job = Job::Generate(world.generator(), world.seed(), smallvec::smallvec![p]);
        assert!(matches!(
            timed((Instant::now(), view, job)).0,
            Finished::Cancelled(_)
        ));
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
        for (step, x) in [0, -1, 0, 1, 0, 8, 16, 24, 32, 24, 16, 8, 0]
            .into_iter()
            .enumerate()
        {
            let mut generated = 0;
            let mut restored = 0;
            let start = Instant::now();
            loop {
                stream.advance(&mut world, ChunkPos { x, z: 0 }, |_| {});
                let m = stream.metrics;
                assert!(m.jobs <= 8 && m.columns <= 361 && m.meshes <= 289);
                generated += m.activity.generated;
                restored += m.activity.restored;
                assert!(stream.recent.len() <= 38);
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
            if step == 2 || step == 4 {
                assert_eq!((generated, restored), (0, 19), "return across one border");
            }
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
