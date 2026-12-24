//! Only pure, unedited terrain can be built ahead. A column becomes live at
//! the original read, including replay of the then-current edits and indexes.
use super::{ChunkPos, World};
use std::ops::{Deref, DerefMut};

/// A temporary terrain cache. Reads and writes still go through the live world.
pub struct Batch<'a>(&'a mut World);

impl Deref for Batch<'_> {
    type Target = World;
    fn deref(&self) -> &World {
        self.0
    }
}

impl DerefMut for Batch<'_> {
    fn deref_mut(&mut self) -> &mut World {
        self.0
    }
}

impl Drop for Batch<'_> {
    fn drop(&mut self) {
        // A mounted player, for example, can skip the expected read.
        self.0.prepared.clear();
    }
}

impl World {
    /// Prepare a burst of independent reads without making any column
    /// resident. Single players, small batches and browsers stay inline.
    pub fn prepare_columns(&mut self, positions: impl Iterator<Item = ChunkPos>) -> Batch<'_> {
        #[cfg(not(target_arch = "wasm32"))]
        if positions.size_hint().1.is_none_or(|n| n >= MIN_BATCH) {
            let mut missing = positions
                .filter(|p| !self.columns.contains_key(p))
                .collect::<Vec<_>>();
            missing.sort_unstable();
            missing.dedup();
            if missing.len() >= MIN_BATCH {
                self.generate_batch(&missing);
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = positions;
        Batch(self)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn generate_batch(&mut self, missing: &[ChunkPos]) {
        use std::{
            sync::atomic::{AtomicUsize, Ordering},
            thread,
        };
        // Count the calling thread. Recheck affinity and quota only for
        // real bursts. No pool, polling or persistent per-world workers.
        let lanes = thread::available_parallelism()
            .map_or(1, usize::from)
            .min(missing.len() / COLUMNS_PER_LANE);
        if lanes < 2 {
            return;
        }
        let next = AtomicUsize::new(0);
        let generator = self.generator();
        let seed = self.seed();
        let work = || {
            let mut done = Vec::new();
            while let Some(&pos) = missing.get(next.fetch_add(1, Ordering::Relaxed)) {
                done.push((pos, generator.column(seed, pos)));
            }
            done
        };
        thread::scope(|scope| {
            let mut helpers = Vec::new();
            for _ in 1..lanes {
                // If the host cannot start another thread, the caller
                // and any successful helpers drain the same work list.
                let Ok(handle) = thread::Builder::new().spawn_scoped(scope, work) else {
                    break;
                };
                helpers.push(handle);
            }
            self.prepared.extend(work());
            for helper in helpers {
                self.prepared.extend(helper.join().expect("terrain worker"));
            }
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
const COLUMNS_PER_LANE: usize = 4;
#[cfg(not(target_arch = "wasm32"))]
const MIN_BATCH: usize = 2 * COLUMNS_PER_LANE;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{Block, Column, WIDTH};

    #[test]
    fn solo_and_resident_reads_do_not_stage_terrain() {
        let mut w = World::new(7);
        drop(w.prepare_columns(std::iter::once_with(|| panic!("solo read"))));
        let home = ChunkPos::at(0, 0);
        w.install(home, Column::empty());
        let away = ChunkPos::at(-32, 0);
        let batch = w.prepare_columns([home, away].into_iter().cycle().take(64));
        assert!(batch.prepared.is_empty());
        assert_eq!(batch.loaded_count(), 1);
    }

    #[test]
    fn only_requested_columns_become_live_and_replay_the_latest_edits() {
        let mut w = World::new(9472);
        let positions = (-8..8).map(|x| ChunkPos { x, z: 0 });
        let pos = ChunkPos::at(-1, 0);
        let y = w.min_y();
        let mut batch = w.prepare_columns(positions.clone().chain(positions));
        if std::thread::available_parallelism().is_ok_and(|n| n.get() > 1) {
            assert_eq!(batch.prepared.len(), 16);
        }
        assert!(batch.apply_edits(pos, &[(0, Block::Glass)]));
        assert_eq!(batch.loaded_count(), 0);
        let x = -(WIDTH as i32);
        assert_eq!(batch.get(x, y, 0), Block::Glass);
        assert!(batch.set(x, y, 0, Block::Stone));
        assert_eq!(batch.get(x, y, 0), Block::Stone);
        let origin = ChunkPos::at(0, 0);
        let empty = Column::empty_for(batch.generator());
        batch.install(origin, empty);
        assert_eq!(batch.get(0, y, 0), Block::Air);
        drop(batch);
        assert!(w.prepared.is_empty());
        assert_eq!(w.loaded_count(), 2);
        w.unload(pos);
        assert_eq!(w.get(x, y, 0), Block::Stone);
    }
}
