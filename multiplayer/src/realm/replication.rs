//! Ordered game sessions merge sparse overlays. A late or slow player needs
//! changes since their own last frame, even when several world ticks elapsed.
use super::{Baseline, ChunkPos, Dimension, Layer, PATCHES_PER_FRAME, VIEW, nearby};
use crate::wire::Patch;

// At most 512 KiB of edit payload per connection. If a build exceeds this
// cache, it still replicates using complete column overlays.
const CACHE_CELLS: usize = 128 * 1024;

// Allow four full columns as before. When changes are sparse, use the
// spare room to retire more revisions. Charge every cell examined, even
// when the previous frame already has the right value.
const FULL_COLUMNS: usize = 4;
const EXTRA_COLUMN_CUTOFF: usize = 4096;

#[derive(Default)]
pub(super) struct SentColumn {
    revision: u64,
    cells: Box<[(u16, u16)]>,
}

impl SentColumn {
    fn update(&mut self, current: Vec<(u16, u16)>, remaining: &mut usize) -> Vec<(u16, u16)> {
        *remaining += self.cells.len();
        if current.len() > *remaining {
            self.cells = Box::default();
            return current;
        }
        *remaining -= current.len();
        // Column edits are in index order. Changed blocks remain present
        // even when set back to air, so the old indices are a subsequence.
        let mut old = self.cells.iter().copied().peekable();
        let changed = current
            .iter()
            .copied()
            .filter(|&(index, block)| old.next_if(|entry| entry.0 == index) != Some((index, block)))
            .collect();
        self.cells = current.into_boxed_slice();
        changed
    }
}

impl Baseline {
    pub(super) fn patches(&mut self, layer: &Layer, dim: Dimension, c: ChunkPos) -> Vec<Patch> {
        if self.dim != dim {
            self.dim = dim;
            self.chunks.clear();
        }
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
        if dirty.len() > FULL_COLUMNS {
            // Reserve one immediate local update. Give the remaining slots
            // to unseen columns and then the oldest delivered revisions, so
            // nearby clocks can't starve the rest of a build indefinitely.
            dirty[1..].sort_by_key(|&(_, _, sent)| sent);
        }
        let mut patches = Vec::new();
        let mut scanned = 0;
        for (i, (pos, rev, _)) in dirty.into_iter().take(PATCHES_PER_FRAME).enumerate() {
            if i >= FULL_COLUMNS && scanned >= EXTRA_COLUMN_CUTOFF {
                break;
            }
            let edits: Vec<_> = layer
                .world
                .column_edits(pos)
                .map(|(i, b)| (i, b.state_id()))
                .collect();
            scanned += edits.len();
            let sent = self.chunks.entry(pos).or_default();
            sent.revision = rev;
            let cells = sent.update(edits, &mut remaining);
            if !cells.is_empty() {
                patches.push(Patch {
                    x: pos.x,
                    z: pos.z,
                    cells,
                });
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
        layer.world.set(2, 119, 0, Block::Air);
        layer.revisions.insert(pos, 2);
        layer.world.set(0, 119, 0, Block::Stone);
        layer.revisions.insert(pos, 3);
        assert_eq!(
            a.patches(&layer, dim, pos)[0].cells,
            [
                (119 * 256, Block::Stone.state_id()),
                (119 * 256 + 2, Block::Air.state_id())
            ]
        );
        assert_eq!(b.patches(&layer, dim, pos)[0].cells.len(), 3);
        layer.revisions.insert(pos, 4);
        assert!(a.patches(&layer, dim, pos).is_empty());
        assert!(a.patches(&layer, dim, ChunkPos { x: 9, z: 0 }).is_empty());
        assert_eq!(a.patches(&layer, dim, pos)[0].cells.len(), 3);
        assert_eq!(b.patches(&layer, Dimension::Nether, pos)[0].cells.len(), 3);
    }

    #[test]
    fn cache_pressure_falls_back_to_full_delivery() {
        let mut sent = SentColumn::default();
        let mut room = 1;
        assert_eq!(sent.update(vec![(1, 2)], &mut room), [(1, 2)]);
        assert_eq!(room, 0);
        for _ in 0..2 {
            assert_eq!(
                sent.update(vec![(1, 2), (2, 3)], &mut room),
                [(1, 2), (2, 3)]
            );
            assert_eq!(room, 1);
        }
    }

    #[test]
    fn sparse_columns_share_spare_capacity_but_dense_overlays_keep_the_original_limit() {
        let center = ChunkPos { x: 0, z: 0 };
        for (size, expected) in [
            (1, PATCHES_PER_FRAME),
            (1024, FULL_COLUMNS),
            (32768, FULL_COLUMNS),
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
