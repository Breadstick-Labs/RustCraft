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
            self.channels.channel(pos, i, b);
        }
        let dst = Arc::make_mut(Arc::make_mut(&mut self.edits).entry(pos).or_default());
        // A first view can contain thousands of edits in ascending order.
        // Build the tree in bulk. Keep arrival order for duplicate indices
        // and never replace a previously received column with a delta.
        if dst.is_empty() && edits.len() >= 16 && edits.is_sorted_by(|a, b| a.0 < b.0) {
            *dst = edits.iter().copied().collect();
        } else {
            dst.extend(edits.iter().copied());
        }
        if let Some(col) = self.columns.get_mut(&pos) {
            for &(i, b) in edits {
                let i = i as usize;
                col.set_signed(
                    i % WIDTH,
                    col.min_y() + (i / (WIDTH * WIDTH)) as i32,
                    i / WIDTH % WIDTH,
                    b,
                );
            }
        }
        true
    }
}

#[test]
fn first_overlay_and_later_deltas_agree_with_loaded_and_saved_cells() {
    let pos = ChunkPos { x: 0, z: 0 };
    let base = 300 * (WIDTH * WIDTH) as u32;
    let mut cells = (base..base + 64)
        .map(|i| (i, Block::Glass))
        .collect::<Vec<_>>();
    cells[0].1 = Block::SpiderSpawner;
    for loaded in [false, true] {
        let mut w = World::with_generator(17, crate::Generator::Tall);
        if loaded {
            w.column(pos);
        }
        assert!(w.apply_edits(pos, &cells));
        assert_eq!(w.loaded(pos).is_some(), loaded);
        assert!(w.column_edits(pos).eq(cells.iter().copied()));
        let frozen = w.snapshot();
        let y = w.min_y() + 300;
        // A sorted partial update of an existing column must still merge.
        let mut delta = cells[1..20].to_vec();
        delta[0].1 = Block::Stone;
        assert!(w.apply_edits(pos, &delta));
        assert_eq!(w.column_edit_count(pos), cells.len());
        assert_eq!(w.edited_block([1, y, 0]), Some(Block::Stone));
        delta.extend([(base, Block::Stone), (base, Block::Air)]);
        assert!(w.apply_edits(pos, &delta));
        assert_eq!(w.column_edit_count(pos), cells.len());
        assert_eq!(w.get(0, y, 0), Block::Air);
        assert_eq!(w.get(15, y, 3), Block::Glass);
        assert_eq!(w.spawners_near([0., y as f32, 0.]).count(), 0);
        let mut fresh = World::with_generator(17, crate::Generator::Tall);
        assert!(fresh.apply_edits(pos, &delta));
        assert_eq!(fresh.edited_block([0, y, 0]), Some(Block::Air));
        assert_eq!(fresh.column_edit_count(pos), 20);
        let mut bytes = Vec::new();
        frozen.write_to(&mut bytes).unwrap();
        let old = World::from_bytes(&bytes).unwrap();
        assert!(old.column_edits(pos).eq(cells.iter().copied()));
        assert_eq!(old.spawners_near([0., y as f32, 0.]).count(), 1);
    }
}
