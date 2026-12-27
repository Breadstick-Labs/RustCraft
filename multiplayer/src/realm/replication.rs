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
pub(super) struct Columns {
    overlays: RwLock<Index>,
    nearby: RwLock<Option<Neighborhood>>,
}

// Players in the same chunk see the same candidate revisions. Share only
// the last neighborhood per layer so memory stays bounded as players roam.
// Filtering this stable distance order yields the same ties as sorting
// each recipient's dirty subset after scanning in z, x order.
struct Neighborhood {
    center: ChunkPos,
    revision: u64,
    columns: Arc<[(ChunkPos, u64)]>,
}

impl Layer {
    fn nearby_edits(&self, center: ChunkPos) -> Arc<[(ChunkPos, u64)]> {
        if let Some(view) = &*self.patches.nearby.read().unwrap()
            && view.center == center
            && view.revision == self.revision
        {
            return Arc::clone(&view.columns);
        }
        let mut columns = Vec::new();
        for z in center.z - VIEW..=center.z + VIEW {
            for x in center.x - VIEW..=center.x + VIEW {
                let pos = ChunkPos { x, z };
                if let Some(&rev) = self.revisions.get(&pos) {
                    columns.push((pos, rev));
                }
            }
        }
        columns.sort_by_key(|(p, _)| p.x.abs_diff(center.x) + p.z.abs_diff(center.z));
        let columns = Arc::from(columns);
        *self.patches.nearby.write().unwrap() = Some(Neighborhood {
            center,
            revision: self.revision,
            columns: Arc::clone(&columns),
        });
        columns
    }
}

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
        if let Some(cells) = cached(&self.patches.overlays.read().unwrap()) {
            return cells;
        }
        // Do the potentially expensive conversion without a writer lock.
        let cells: Cells = self
            .world
            .column_edits(pos)
            .map(|(i, b)| (i, b.state_id()))
            .collect();
        let mut index = self.patches.overlays.write().unwrap();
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

// Spread dense bursts across replies. Leave room for a nearby change
// and an older revision when both fit. Sparse changes can use more slots.
// Charge every cell examined, including edits the client already has.
const FULL_COLUMNS: usize = 2;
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
    pub(super) fn enter(&mut self, dim: Dimension) {
        if self.dim != dim {
            self.dim = dim;
            self.chunks.clear();
            self.skins.fill(None);
            self.settled = None;
        }
    }

    pub(super) fn patches(
        &mut self,
        layer: &Layer,
        dim: Dimension,
        c: ChunkPos,
        owner_edit: Option<[i32; 3]>,
    ) -> Vec<Patch> {
        self.enter(dim);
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
        for &(pos, rev) in layer.nearby_edits(c).iter() {
            let sent = self.chunks.get(&pos).map(|s| s.revision);
            if sent != Some(rev) {
                dirty.push((pos, rev, sent));
            }
        }
        let column_limit = layer.world.generator().height() * rustcraft_voxel::WIDTH.pow(2);
        if dirty.len() > FULL_COLUMNS.min(CACHE_CELLS / column_limit) {
            // Reserve a local update only when there is room for another full
            // column. A constantly changing tall build can otherwise consume
            // the entire budget before a distant revision gets a turn.
            let local = layer.world.column_edit_count(dirty[0].0);
            let reserve = usize::from(local + column_limit <= CACHE_CELLS);
            dirty[reserve..].sort_by_key(|&(_, _, sent)| sent);
        }
        let reserve = usize::from(owner_edit.is_some());
        let mut outstanding = dirty.len();
        let mut patches = Vec::new();
        let mut scanned = 0;
        for (i, (pos, rev, _)) in dirty
            .into_iter()
            .take(PATCHES_PER_FRAME - reserve)
            .enumerate()
        {
            if i >= FULL_COLUMNS && scanned >= EXTRA_COLUMN_CUTOFF {
                break;
            }
            // Check before materializing a potentially uncached dense overlay.
            if scanned + layer.world.column_edit_count(pos) > CACHE_CELLS - reserve {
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
        } else if let Some(cell @ [x, y, z]) = owner_edit {
            // A tall build can consume a whole reply. Always include the
            // owner's edit, even across a seam, without starving another
            // column. It may already have changed again before this view.
            let pos = ChunkPos::at(x, z);
            if nearby(pos, c)
                && self.chunks.get(&pos).map(|s| s.revision) != layer.revisions.get(&pos).copied()
                && let Some(block) = layer.world.edited_block(cell)
            {
                use rustcraft_voxel::WIDTH;
                let local = |a: i32| a.rem_euclid(WIDTH as i32) as usize;
                let index = (((y - layer.world.min_y()) as usize * WIDTH + local(z)) * WIDTH
                    + local(x)) as u32;
                patches.push(Patch {
                    x: pos.x,
                    z: pos.z,
                    cells: vec![(index, block.state_id())],
                });
                // The old delta cursor cannot represent this partial edit.
                // Force a full refresh even if the cell changes back.
                self.chunks.remove(&pos);
            }
        }
        patches
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::{Block, World};

    #[test]
    fn shared_candidates_follow_distance_then_scan_order_and_expire() {
        let mut layer = Layer::new(World::new(7), Default::default());
        let center = ChunkPos { x: 0, z: 0 };
        let north = ChunkPos { x: 0, z: -1 };
        let west = ChunkPos { x: -1, z: 0 };
        let east = ChunkPos { x: 1, z: 0 };
        let beyond = ChunkPos { x: VIEW + 1, z: 0 };
        for pos in [west, east, north, center, beyond] {
            layer.revisions.insert(pos, 1);
        }

        let initial = layer.nearby_edits(center);
        assert_eq!(&*initial, &[(center, 1), (north, 1), (west, 1), (east, 1)]);
        assert!(Arc::ptr_eq(&initial, &layer.nearby_edits(center)));
        layer.revision += 1;
        layer.revisions.insert(center, layer.revision);
        assert_eq!(layer.nearby_edits(center)[0], (center, 2));
        assert_eq!(initial[0], (center, 1));
        let shifted = layer.nearby_edits(east);
        assert_eq!(shifted[0], (east, 1));
        assert_eq!(shifted.last(), Some(&(beyond, 1)));
        assert_eq!(layer.nearby_edits(center).len(), 4);
    }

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
        assert_eq!(a.patches(&layer, dim, pos, None)[0].cells.len(), 2);
        assert_eq!(a.settled, Some((pos, layer.revision)));
        assert!(a.patches(&layer, dim, pos, None).is_empty());
        layer.world.set(2, 119, 0, Block::Air);
        layer.revision = 2;
        layer.revisions.insert(pos, layer.revision);
        layer.world.set(0, 119, 0, Block::Stone);
        layer.revision = 3;
        layer.revisions.insert(pos, layer.revision);
        assert_eq!(
            a.patches(&layer, dim, pos, None)[0].cells,
            [
                ((119 + 64) * 256, Block::Stone.state_id()),
                ((119 + 64) * 256 + 2, Block::Air.state_id())
            ]
        );
        assert_eq!(b.patches(&layer, dim, pos, None)[0].cells.len(), 3);
        assert!(Arc::ptr_eq(&a.chunks[&pos].cells, &b.chunks[&pos].cells));
        layer.revision = 4;
        layer.revisions.insert(pos, layer.revision);
        assert!(a.patches(&layer, dim, pos, None).is_empty());
        assert!(
            a.patches(&layer, dim, ChunkPos { x: 9, z: 0 }, None)
                .is_empty()
        );
        assert_eq!(a.patches(&layer, dim, pos, None)[0].cells.len(), 3);
        assert_eq!(
            b.patches(&layer, Dimension::Nether, pos, None)[0]
                .cells
                .len(),
            3
        );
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
            let frame = client.patches(&layer, Dimension::Overworld, center, None);
            assert_eq!(frame.len(), 1);
            assert_eq!(frame[0].x, x);
            layer.world.set(0, 0, 0, Block::Stone);
            layer.revision += 1;
            layer.revisions.insert(center, layer.revision);
        }
    }

    #[test]
    fn a_seam_receipt_uses_one_cell_then_repairs_even_a_reverted_column() {
        let center = ChunkPos { x: 0, z: 0 };
        let edge = ChunkPos { x: -1, z: 0 };
        let dim = Dimension::Overworld;
        let mut world = World::new(7);
        let cells: Vec<_> = (0..98304).map(|i| (i, Block::Glass)).collect();
        assert!(world.apply_edits(edge, &cells));
        let mut layer = Layer::new(world, Default::default());
        let mut client = Baseline::default();
        assert_eq!(
            client.patches(&layer, dim, center, None)[0].cells.len(),
            cells.len()
        );

        // The nearby column has not yet been delivered, so it wins the
        // normal fair scan. Only one cell of the edited column still fits.
        assert!(layer.world.apply_edits(center, &cells));
        layer.world.set(-1, 0, 0, Block::Dirt);
        layer.revision += 1;
        for pos in [center, edge] {
            layer.revisions.insert(pos, layer.revision);
        }
        let batch = client.patches(&layer, dim, center, Some([-1, 0, 0]));
        assert_eq!(batch.len(), 2);
        assert_eq!(batch[0].x, center.x);
        assert_eq!(batch[1].x, edge.x);
        assert_eq!(batch[1].cells, [(64 * 256 + 15, Block::Dirt.state_id())]);
        assert!(!client.chunks.contains_key(&edge));

        layer.world.set(-1, 0, 0, Block::Glass);
        layer.revision += 1;
        layer.revisions.insert(edge, layer.revision);
        let repaired = client.patches(&layer, dim, center, None);
        assert_eq!(repaired[0].cells.len(), cells.len());
        assert_eq!(repaired[0].cells[64 * 256 + 15].1, Block::Glass.state_id());
        assert!(client.patches(&layer, dim, center, None).is_empty());
    }

    #[test]
    fn busy_legacy_columns_leave_a_slot_for_a_distant_update() {
        let center = ChunkPos { x: 0, z: 0 };
        let near = ChunkPos { x: 1, z: 0 };
        let far = ChunkPos { x: VIEW, z: 0 };
        let cells: Vec<_> = (0..4096).map(|i| (i, Block::Glass)).collect();
        let mut world = World::with_generator(7, rustcraft_voxel::Generator::LaunchWilderness);
        for pos in [center, near, far] {
            assert!(world.apply_edits(pos, &cells));
        }
        let mut layer = Layer::new(world, Default::default());
        let mut client = Baseline::default();
        let dim = Dimension::Overworld;
        let initial = client.patches(&layer, dim, center, None);
        assert_eq!(initial.len(), 2);
        assert_eq!([initial[0].x, initial[1].x], [0, 1]);
        for pos in [center, near] {
            layer.world.set(pos.x * 16, 0, 0, Block::Stone);
            layer.revision += 1;
            layer.revisions.insert(pos, layer.revision);
        }
        let next = client.patches(&layer, dim, center, None);
        assert_eq!(next.len(), 2);
        assert_eq!([next[0].x, next[1].x], [0, VIEW]);
        assert_eq!(client.patches(&layer, dim, center, None)[0].x, 1);
        assert!(client.patches(&layer, dim, center, None).is_empty());
    }

    #[test]
    fn sparse_columns_use_spare_capacity_and_dense_bursts_span_replies() {
        let center = ChunkPos { x: 0, z: 0 };
        for (size, expected) in [
            (1, PATCHES_PER_FRAME),
            (1024, 4),
            (2047, 3),
            (2048, 2),
            (10755, 2),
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
                let batch = client.patches(&layer, Dimension::Overworld, center, None);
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
