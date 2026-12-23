use crate::{Block, ChunkPos, WIDTH, World};
use std::sync::Arc;

impl World {
    /// Sparse edits relative to the generator version identified by the protocol.
    pub fn column_edits(&self, pos: ChunkPos) -> impl Iterator<Item = (u32, Block)> + '_ {
        self.edits
            .get(&pos)
            .into_iter()
            .flat_map(|s| s.iter().map(|(&i, &b)| (i, b)))
    }
    /// Size the replication budget without walking or copying a dense overlay.
    pub fn column_edit_count(&self, pos: ChunkPos) -> usize {
        self.edits.get(&pos).map_or(0, |cells| cells.len())
    }
    pub fn edited_positions(&self) -> impl Iterator<Item = ChunkPos> + '_ {
        self.edits.keys().copied()
    }
    /// Bound the search by x before checking z, so revisiting a farm does
    /// not require a walk over every edited column in a long-running world.
    pub fn edits_near(&self, center: ChunkPos, radius: u16) -> impl Iterator<Item = ChunkPos> + '_ {
        let radius = i32::from(radius);
        let min = ChunkPos {
            x: center.x.saturating_sub(radius),
            z: i32::MIN,
        };
        let max = ChunkPos {
            x: center.x.saturating_add(radius),
            z: i32::MAX,
        };
        self.edits
            .range(min..=max)
            .filter_map(move |(&p, _)| (p.z.abs_diff(center.z) <= radius as u32).then_some(p))
    }
    /// Apply authoritative edits without generating an unloaded column.
    pub fn apply_edits(&mut self, pos: ChunkPos, edits: &[(u32, Block)]) -> bool {
        if edits
            .iter()
            .any(|(i, _)| *i as usize >= self.generator.height() * WIDTH * WIDTH)
        {
            return false;
        }
        self.invalidate_lighting(pos);
        for &(i, b) in edits {
            self.spawners.set(pos, i, b);
        }
        let dst = Arc::make_mut(Arc::make_mut(&mut self.edits).entry(pos).or_default());
        let col = self.columns.get_mut(&pos);
        if let Some(col) = col {
            for &(i, b) in edits {
                dst.insert(i, b);
                let i = i as usize;
                col.set_signed(
                    i % WIDTH,
                    col.min_y() + (i / (WIDTH * WIDTH)) as i32,
                    i / WIDTH % WIDTH,
                    b,
                );
            }
        } else {
            dst.extend(edits.iter().copied());
        }
        true
    }
}
