use crate::{Block, ChunkPos, HEIGHT, WIDTH, World};
use std::sync::Arc;

impl World {
    /// Sparse edits relative to the generator version identified by the protocol.
    pub fn column_edits(&self, pos: ChunkPos) -> impl Iterator<Item = (u16, Block)> + '_ {
        self.edits
            .get(&pos)
            .into_iter()
            .flat_map(|s| s.iter().map(|(&i, &b)| (i, b)))
    }
    pub fn edited_positions(&self) -> impl Iterator<Item = ChunkPos> + '_ {
        self.edits.keys().copied()
    }
    /// Apply authoritative edits without generating an unloaded column.
    pub fn apply_edits(&mut self, pos: ChunkPos, edits: &[(u16, Block)]) -> bool {
        if edits
            .iter()
            .any(|(i, _)| usize::from(*i) >= HEIGHT * WIDTH * WIDTH)
        {
            return false;
        }
        self.invalidate_lighting(pos);
        let dst = Arc::make_mut(Arc::make_mut(&mut self.edits).entry(pos).or_default());
        let col = self.columns.get_mut(&pos);
        if let Some(col) = col {
            for &(i, b) in edits {
                dst.insert(i, b);
                let i = usize::from(i);
                col.set(i % WIDTH, i / (WIDTH * WIDTH), i / WIDTH % WIDTH, b);
            }
        } else {
            dst.extend(edits.iter().copied());
        }
        true
    }
}
