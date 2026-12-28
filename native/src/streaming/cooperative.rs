//! Browser meshes start only when polled. A changing seam can obsolete the
//! entire queue between frames. Spending a frame per obsolete snapshot can
//! prevent the next four live corner meshes from ever publishing together.
use super::{ChunkPos, HashMap, HashSet, Job, Queued};
#[cfg(target_arch = "wasm32")]
use crate::workers::Workers;
#[cfg(not(target_arch = "wasm32"))]
#[path = "../web/workers.rs"]
mod browser;
#[cfg(not(target_arch = "wasm32"))]
use browser::Workers;

pub(super) fn discard_obsolete<R>(
    pool: &mut Workers<Queued, R>,
    pending: &HashMap<ChunkPos, u64>,
    running: &mut HashSet<ChunkPos>,
) -> usize {
    let before = pool.outstanding();
    pool.retain(|(_, _, job)| {
        if let Job::Mesh { pos, ticket, .. } = job
            && pending.get(pos) != Some(ticket)
        {
            // Only one snapshot per position can be in flight at a time.
            running.remove(pos);
            return false;
        }
        true
    });
    before - pool.outstanding()
}

#[cfg(test)]
#[test]
fn invalidated_mesh_frees_its_slot_before_poll_without_reordering_live_jobs() {
    use super::{Column, Instant, Weak};
    use rustcraft_voxel::Generator;

    let a = ChunkPos::at(0, 0);
    let b = ChunkPos::at(16, 0);
    let mut pool = Workers::new(1, |(_, _, job)| job);
    let mesh = |pos, ticket| {
        let columns = Box::new(std::array::from_fn(|_| Column::empty_for(Generator::Void)));
        (
            Instant::now(),
            Weak::new(),
            Job::Mesh {
                pos,
                ticket,
                columns,
            },
        )
    };
    pool.submit(mesh(a, 1));
    pool.submit((
        Instant::now(),
        Weak::new(),
        Job::Generate(Generator::Void, 7, [b].into_iter().collect()),
    ));
    pool.submit(mesh(b, 2));
    assert!(!pool.available());

    let pending = HashMap::from([(b, 2)]);
    let mut running = HashSet::from([a, b]);
    assert_eq!(discard_obsolete(&mut pool, &pending, &mut running), 1);
    assert_eq!(running, HashSet::from([b]));
    assert!(pool.available());
    pool.submit(mesh(a, 3));
    assert!(matches!(pool.poll(), Some(Job::Generate(_, 7, _))));
    assert!(matches!(pool.poll(), Some(Job::Mesh { ticket: 2, .. })));
    assert!(matches!(pool.poll(), Some(Job::Mesh { ticket: 3, .. })));
    assert_eq!(pool.outstanding(), 0);
}
