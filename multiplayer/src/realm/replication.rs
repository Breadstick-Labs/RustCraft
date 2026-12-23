//! Ordered game sessions merge sparse overlays. A late or slow player needs
//! changes since their own last frame, even when several world ticks elapsed.
use super::{Baseline, ChunkPos, Dimension, Layer, PATCHES_PER_FRAME, VIEW, nearby};
use crate::wire::Patch;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

type Cells = Arc<[(u32, u16)]>;

/// All recipients of one revision can share its immutable full overlay.
/// The cursor, previous revision, patch order, and eviction stay per client.
/// Bound the index as well as the cells, even in widely scattered worlds.
#[derive(Default)]
pub(super) struct Columns(RwLock<Index>);

#[derive(Default)]
struct Index {
    cells: usize,
    map: HashMap<ChunkPos, (u64, Cells)>,
}

impl Layer {
    fn overlay(&self, pos: ChunkPos, rev: u64) -> Cells {
        let cached = |index: &Index| {
            index
                .map
                .get(&pos)
                .filter(|(version, _)| *version == rev)
                .map(|(_, cells)| cells.clone())
        };
        if let Some(cells) = cached(&self.patches.0.read().unwrap()) {
            return cells;
        }
        // Do the potentially expensive conversion without a writer lock.
        let cells: Cells = self
            .world
            .column_edits(pos)
            .map(|(i, b)| (i, b.state_id()))
            .collect();
        let mut index = self.patches.0.write().unwrap();
        if let Some(shared) = cached(&index) {
            return shared;
        }
        if let Some((_, old)) = index.map.remove(&pos) {
            index.cells -= old.len();
        }
        if index.cells + cells.len() > 8 * CACHE_CELLS || index.map.len() >= 4096 {
            index.map.clear();
            index.cells = 0;
        }
        index.cells += cells.len();
        index.map.insert(pos, (rev, cells.clone()));
        cells
    }
}

// At most 1 MiB of edit payload per connection. If a build exceeds this
// cache, it still replicates using complete column overlays.
const CACHE_CELLS: usize = 128 * 1024;

// Allow four legacy columns as before. When changes are sparse, use the
// spare room to retire more revisions. Charge every cell examined, even
// when the previous frame already has the right value.
const FULL_COLUMNS: usize = 4;
const EXTRA_COLUMN_CUTOFF: usize = 4096;

#[derive(Default)]
pub(super) struct SentColumn {
    revision: u64,
    cells: Cells,
}

impl SentColumn {
    fn update(&mut self, current: Cells, remaining: &mut usize) -> Vec<(u32, u16)> {
        *remaining += self.cells.len();
        if current.len() > *remaining {
            self.cells = Cells::default();
            return current.to_vec();
        }
        *remaining -= current.len();
        // First sight of a column (or a previously uncached overlay) always
        // sends every cell. Copy the contiguous slice in one allocation.
        if self.cells.is_empty() {
            self.cells = current;
            return self.cells.to_vec();
        }
        // Column edits are in index order. Changed blocks remain present
        // even when set back to air, so the old indices are a subsequence.
        let mut old = self.cells.iter().copied().peekable();
        let changed = current
            .iter()
            .copied()
            .filter(|&(index, block)| old.next_if(|entry| entry.0 == index) != Some((index, block)))
            .collect();
        self.cells = current;
        changed
    }
}

impl Baseline {
    pub(super) fn patches(&mut self, layer: &Layer, dim: Dimension, c: ChunkPos) -> Vec<Patch> {
        if self.dim != dim {
            self.dim = dim;
            self.chunks.clear();
            self.settled = None;
        }
        // A stationary recipient with no backlog need not rescan every
        // visible column. Never shortcut a budget-limited partial baseline.
        if self.settled == Some((c, layer.revision)) {
            return Vec::new();
        }
        self.settled = None;
        let mut remaining = CACHE_CELLS;
        self.chunks.retain(|pos, sent| {
            let keep = nearby(*pos, c);
            if keep {
                remaining -= sent.cells.len();
            }
            keep
        });
        let mut dirty = Vec::new();
        for z in c.z - VIEW..=c.z + VIEW {
            for x in c.x - VIEW..=c.x + VIEW {
                let pos = ChunkPos { x, z };
                if let Some(&rev) = layer.revisions.get(&pos) {
                    let sent = self.chunks.get(&pos).map(|s| s.revision);
                    if sent != Some(rev) {
                        dirty.push((pos, rev, sent));
                    }
                }
            }
        }
        dirty.sort_by_key(|(p, ..)| p.x.abs_diff(c.x) + p.z.abs_diff(c.z));
        let column_limit = layer.world.generator().height() * rustcraft_voxel::WIDTH.pow(2);
        if dirty.len() > CACHE_CELLS / column_limit {
            // Reserve a local update only when there is room for another full
            // column. A constantly changing tall build can otherwise consume
            // the entire budget before a distant revision gets a turn.
            let local = layer.world.column_edit_count(dirty[0].0);
            let reserve = usize::from(local + column_limit <= CACHE_CELLS);
            dirty[reserve..].sort_by_key(|&(_, _, sent)| sent);
        }
        let mut outstanding = dirty.len();
        let mut patches = Vec::new();
        let mut scanned = 0;
        for (i, (pos, rev, _)) in dirty.into_iter().take(PATCHES_PER_FRAME).enumerate() {
            if i >= FULL_COLUMNS && scanned >= EXTRA_COLUMN_CUTOFF {
                break;
            }
            // Check before materializing a potentially uncached dense overlay.
            if scanned + layer.world.column_edit_count(pos) > CACHE_CELLS {
                break;
            }
            let edits = layer.overlay(pos, rev);
            scanned += edits.len();
            let sent = self.chunks.entry(pos).or_default();
            sent.revision = rev;
            outstanding -= 1;
            let cells = sent.update(edits, &mut remaining);
            if !cells.is_empty() {
                patches.push(Patch {
                    x: pos.x,
                    z: pos.z,
                    cells,
                });
            }
        }
        if outstanding == 0 {
            self.settled = Some((c, layer.revision));
        }
        patches
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::{Block, World};

    #[test]
    fn every_session_gets_its_own_delta_until_eviction_or_travel() {
        let pos = ChunkPos { x: 0, z: 0 };
        let mut world = World::new(7);
        world.set(1, 119, 0, Block::Glass);
        world.set(2, 119, 0, Block::Stone);
        let mut layer = Layer::new(world, Default::default());
        let mut a = Baseline::default();
        let mut b = Baseline::default();
        let dim = Dimension::Overworld;
        assert_eq!(a.patches(&layer, dim, pos)[0].cells.len(), 2);
        assert_eq!(a.settled, Some((pos, layer.revision)));
        assert!(a.patches(&layer, dim, pos).is_empty());
        layer.world.set(2, 119, 0, Block::Air);
        layer.revision = 2;
        layer.revisions.insert(pos, layer.revision);
        layer.world.set(0, 119, 0, Block::Stone);
        layer.revision = 3;
        layer.revisions.insert(pos, layer.revision);
        assert_eq!(
            a.patches(&layer, dim, pos)[0].cells,
            [
                ((119 + 64) * 256, Block::Stone.state_id()),
                ((119 + 64) * 256 + 2, Block::Air.state_id())
            ]
        );
        assert_eq!(b.patches(&layer, dim, pos)[0].cells.len(), 3);
        assert!(Arc::ptr_eq(&a.chunks[&pos].cells, &b.chunks[&pos].cells));
        layer.revision = 4;
        layer.revisions.insert(pos, layer.revision);
        assert!(a.patches(&layer, dim, pos).is_empty());
        assert!(a.patches(&layer, dim, ChunkPos { x: 9, z: 0 }).is_empty());
        assert_eq!(a.patches(&layer, dim, pos)[0].cells.len(), 3);
        assert_eq!(b.patches(&layer, Dimension::Nether, pos)[0].cells.len(), 3);
    }

    #[test]
    fn cache_pressure_falls_back_to_full_delivery() {
        let mut sent = SentColumn::default();
        let mut room = 1;
        assert_eq!(sent.update(Arc::from([(1, 2)]), &mut room), [(1, 2)]);
        assert_eq!(room, 0);
        for _ in 0..2 {
            assert_eq!(
                sent.update(Arc::from([(1, 2), (2, 3)]), &mut room),
                [(1, 2), (2, 3)]
            );
            assert_eq!(room, 1);
        }
    }

    #[test]
    fn a_busy_tall_column_cannot_starve_another_full_overlay() {
        let center = ChunkPos { x: 0, z: 0 };
        let far = ChunkPos { x: VIEW, z: 0 };
        let cells: Vec<_> = (0..98304).map(|i| (i, Block::Glass)).collect();
        let mut world = World::new(7);
        for pos in [center, far] {
            assert!(world.apply_edits(pos, &cells));
        }
        let mut layer = Layer::new(world, Default::default());
        let mut client = Baseline::default();
        for x in [0, VIEW, 0] {
            let frame = client.patches(&layer, Dimension::Overworld, center);
            assert_eq!(frame.len(), 1);
            assert_eq!(frame[0].x, x);
            layer.world.set(0, 0, 0, Block::Stone);
            layer.revision += 1;
            layer.revisions.insert(center, layer.revision);
        }
    }

    #[test]
    fn sparse_columns_share_spare_capacity_but_dense_overlays_keep_the_original_limit() {
        let center = ChunkPos { x: 0, z: 0 };
        for (size, expected) in [
            (1, PATCHES_PER_FRAME),
            (1024, FULL_COLUMNS),
            (32768, FULL_COLUMNS),
            (98304, 1),
        ] {
            let cells: Vec<_> = (0..size).map(|i| (i, Block::Glass)).collect();
            let mut world = World::new(7);
            for x in -VIEW..=VIEW {
                assert!(world.apply_edits(ChunkPos { x, z: 0 }, &cells));
            }
            let layer = Layer::new(world, Default::default());
            let mut client = Baseline::default();
            let mut received = std::collections::HashSet::new();
            loop {
                let batch = client.patches(&layer, Dimension::Overworld, center);
                if batch.is_empty() {
                    break;
                }
                if received.is_empty() {
                    assert_eq!(batch.len(), expected);
                }
                assert!(batch.len() <= expected);
                for patch in batch {
                    assert_eq!(patch.cells.len(), cells.len());
                    assert!(received.insert((patch.x, patch.z)));
                }
            }
            assert_eq!(received.len(), (2 * VIEW + 1) as usize);
        }
    }
}
