//! Keep a small buffer of recently evicted, unmodified terrain outside
//! the simulation. Crossing a border twice should not regenerate a row.
use super::{ChunkPos, Column, HashMap, World, near};
use rustcraft_voxel::Generator;

#[derive(Default)]
pub(super) struct Recent {
    source: Option<(Generator, u64)>,
    columns: HashMap<ChunkPos, Column>,
}

impl Recent {
    pub(super) fn recenter(&mut self, world: &World, center: ChunkPos, radius: i32) {
        let source = (world.generator(), world.seed());
        if self.source != Some(source) {
            self.columns.clear();
            self.source = Some(source);
        }
        self.columns
            .retain(|&p, _| near(p, center, radius + 1) && world.loaded(p).is_none());
    }

    pub(super) fn evict(
        &mut self,
        world: &mut World,
        pos: ChunkPos,
        center: ChunkPos,
        radius: i32,
    ) {
        // Two rows at most. Sections are shared with any in-flight mesh.
        let limit = 2 * (2 * radius + 1) as usize;
        if self.columns.len() < limit
            && near(pos, center, radius + 1)
            && world.column_edit_count(pos) == 0
            && let Some(column) = world.loaded(pos)
        {
            self.columns.insert(pos, column.clone());
        }
        world.unload(pos);
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.columns.len()
    }

    pub(super) fn contains(&self, pos: ChunkPos) -> bool {
        self.columns.contains_key(&pos)
    }

    pub(super) fn restore(&mut self, world: &mut World, pos: ChunkPos) -> bool {
        if let Some(column) = self.columns.remove(&pos) {
            // Reapply edits received while absent and notify the simulation
            // just like a fresh worker result. Never resurrect a mesh.
            world.install(pos, column);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Block;

    #[test]
    fn returning_replays_intervening_changes_and_marks_fresh_only_once() {
        let mut recent = Recent::default();
        let mut world = World::new(77);
        let p = ChunkPos { x: -6, z: 0 };
        let center = ChunkPos { x: 0, z: 0 };
        world.column(p);
        recent.recenter(&world, center, 5);
        recent.evict(&mut world, p, center, 5);
        assert!(world.loaded(p).is_none());
        assert!(world.take_fresh_column(p, 0).is_none());
        assert!(world.apply_edits(p, &[(0, Block::Water), (1, Block::SpiderSpawner)]));
        assert!(recent.restore(&mut world, p));
        assert!(!recent.restore(&mut world, p));
        assert_eq!(
            world.loaded_block([-96, world.min_y(), 0]),
            Some(Block::Water)
        );
        assert_eq!(
            world.loaded_block([-95, world.min_y(), 0]),
            Some(Block::SpiderSpawner)
        );
        assert_eq!(world.take_fresh_column(p, 0), Some(p));
        assert!(world.take_fresh_column(p, 0).is_none());
        recent.evict(&mut world, p, center, 5);
        assert!(!recent.restore(&mut world, p));
    }

    #[test]
    fn never_reuse_across_seeds_generators_or_warps() {
        let mut recent = Recent::default();
        let mut world = World::with_generator(11, Generator::Cages);
        let p = ChunkPos { x: 6, z: 3 };
        let c = ChunkPos { x: 0, z: 0 };
        for (g, seed, center) in [
            (Generator::Cages, 22, c),
            (Generator::Tall, 22, c),
            (Generator::Tall, 22, ChunkPos { x: 100, z: 3 }),
        ] {
            world.column(p);
            recent.recenter(&world, c, 5);
            recent.evict(&mut world, p, c, 5);
            assert!(recent.columns.contains_key(&p));
            world = World::with_generator(seed, g);
            recent.recenter(&world, center, 5);
            assert!(!recent.restore(&mut world, p));
        }
    }
}
