//! Sparse local effects and replicated deltas share the same lighting
//! footprint and atomic seam publication as direct edits.
use super::{ChunkPos, TerrainStream};
use rustcraft_net::{Dimension, Tick};
use rustcraft_voxel::{Block, WIDTH};
use smallvec::SmallVec;

const SPARSE: usize = 16;

impl TerrainStream {
    pub(crate) fn invalidate_tick(&mut self, tick: &Tick, dimension: Dimension) {
        if tick.changes.is_empty() {
            return;
        }
        // Include guest actions as well as the local player's and the
        // simulation's edits. An arrival can also build an entire gate.
        let mut cells = SmallVec::<[([i32; 2], ChunkPos); SPARSE]>::new();
        let mut dense = tick.effects.arrival;
        let actions = tick
            .actions
            .iter()
            .filter(|action| action.dimension == dimension)
            .filter_map(|action| action.changed);
        let changed = tick.effects.changed_cells.iter().copied().chain(actions);
        if !dense {
            for [x, _, z] in changed.clone() {
                if cells.len() == SPARSE {
                    dense = true;
                    break;
                }
                cells.push(([x, z], ChunkPos::at(x, z)));
            }
            cells.sort_unstable();
            cells.dedup();
        }
        for change in &tick.changes {
            if change.dimension != dimension {
                continue;
            }
            let mut found = false;
            if !dense {
                for &([x, z], chunk) in &cells {
                    if chunk == change.chunk {
                        self.invalidate(x, z);
                        found = true;
                    }
                }
            }
            // Unknown producers must be safe even without a list of cells.
            if !found {
                self.invalidate_column(change.chunk);
            }
        }
        if dense {
            self.dense_seams(changed.map(|[x, _, z]| [x, z]));
        }
    }

    pub(crate) fn invalidate_patch(&mut self, pos: ChunkPos, cells: &[(u32, Block)]) {
        // Cell indices are Y/Z/X, including in signed-height saves.
        let changed = cells.iter().map(|&(i, _)| {
            let i = i as usize % (WIDTH * WIDTH);
            [
                pos.x
                    .saturating_mul(WIDTH as i32)
                    .saturating_add((i % WIDTH) as i32),
                pos.z
                    .saturating_mul(WIDTH as i32)
                    .saturating_add((i / WIDTH) as i32),
            ]
        });
        if cells.len() > SPARSE {
            self.invalidate_column(pos);
            self.dense_seams(changed);
            return;
        }
        let mut offsets: SmallVec<[_; SPARSE]> = changed.collect();
        offsets.sort_unstable();
        offsets.dedup();
        for [x, z] in offsets {
            self.invalidate(x, z);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::streaming::neighbors;
    use rustcraft_net::{ActionResult, Change};
    use rustcraft_voxel::{Generator, World};

    fn resident(pos: ChunkPos) -> TerrainStream {
        let mut stream = TerrainStream::new(1);
        for p in std::iter::once(pos).chain(neighbors(pos)) {
            stream.resident.insert(p, 1);
            stream.pending_mesh.insert(p, 1);
        }
        stream
    }

    #[test]
    fn local_tick_and_remote_delta_agree_with_negative_coordinates() {
        let pos = ChunkPos::at(-16, -32);
        let dim = Dimension::Overworld;
        let mut tick = Tick::default();
        tick.changes.push(Change {
            dimension: dim,
            chunk: pos,
        });
        tick.effects.changed_cells.push([-16, 220, -32]);
        tick.actions.push(ActionResult {
            id: [9; 32],
            sequence: 1,
            dimension: dim,
            command: None,
            changed: Some([-15, 4, -31]),
            field_action: None,
            teleport: None,
        });
        let mut local = resident(pos);
        local.invalidate_tick(&tick, dim);
        let mut remote = resident(pos);
        remote.invalidate_patch(
            pos,
            &[
                (77_056, Block::Glass),
                (17, Block::Torch),
                (256, Block::Air),
            ],
        );
        assert_eq!(local.invalid, remote.invalid);
        assert_eq!(local.seam, remote.seam);
        assert_eq!(local.seam.len(), 4);
        assert!(local.invalid.len() < 9);
        assert_eq!(local.pending_mesh.len() + local.invalid.len(), 9);
        tick.effects.arrival = true;
        local.invalidate_tick(&tick, dim);
        assert_eq!(local.invalid.len(), 9);
        assert!(local.pending_mesh.is_empty());
        remote.invalidate_patch(pos, &[(0, Block::Water); SPARSE + 1]);
        assert_eq!(remote.invalid.len(), 9);

        tick.effects.arrival = false;
        tick.effects.changed_cells.clear();
        tick.actions[0].dimension = Dimension::Nether;
        let mut unknown = resident(pos);
        unknown.invalidate_tick(&tick, dim);
        assert_eq!(unknown.invalid.len(), 9);
    }

    #[test]
    fn tall_wall_edits_keep_the_same_shared_edge_locally_and_remotely() {
        let pos = ChunkPos::at(15, 8);
        let dimension = Dimension::Overworld;
        let mut tick = Tick::default();
        tick.changes.push(Change {
            dimension,
            chunk: pos,
        });
        let cells: Vec<_> = (110..130)
            .map(|y| {
                tick.effects.changed_cells.push([15, y, 8]);
                ((y * 256 + 8 * 16 + 15) as u32, Block::Glass)
            })
            .collect();
        let mut local = resident(pos);
        local.invalidate_tick(&tick, dimension);
        let mut remote = resident(pos);
        remote.invalidate_patch(pos, &cells);
        assert_eq!(local.seam.as_slice(), &[pos, ChunkPos::at(16, 8)]);
        assert_eq!(local.seam, remote.seam);
        assert_eq!(local.invalid, remote.invalid);
        assert_eq!(local.invalid.len(), 9);
    }

    #[test]
    fn sparse_updates_keep_full_mesh_and_light_at_seams_and_high_edits() {
        use crate::terrain::column_quads;
        let mut world = World::with_generator(9472, Generator::Tall);
        let p = ChunkPos::at(-16, -16);
        let positions: Vec<_> = std::iter::once(p).chain(neighbors(p)).collect();
        for &q in &positions {
            for n in neighbors(q) {
                world.column(n);
            }
        }
        world.set(-17, 116, -16, Block::WoodStairsEast);
        world.set(-16, 116, -17, Block::WoodStairs);
        let build = |world: &World, q| {
            column_quads(
                q,
                world.loaded(q).unwrap(),
                neighbors(q).map(|n| world.loaded(n)),
            )
        };
        let mut cached: Vec<_> = positions.iter().map(|&q| build(&world, q)).collect();
        for (x, y, z, block) in [
            (-16, 116, -16, Block::WoodStairsNorth),
            (-9, 116, -8, Block::Glowstone),
            (-1, 301, -2, Block::Glowstone),
            (-1, 301, -2, Block::Air),
            (-16, 116, -16, Block::Stone),
        ] {
            let mut stream = resident(p);
            let i = ((y - world.min_y()) * 256 + (z + 16) * 16 + x + 16) as u32;
            let cells = [(i, block)];
            assert!(world.apply_edits(p, &cells));
            stream.invalidate_patch(p, &cells);
            for (&q, old) in positions.iter().zip(&mut cached) {
                let fresh = build(&world, q);
                if !stream.invalid.contains(&q) {
                    assert!(old.0.bytes == fresh.0.bytes, "stale mesh at {q:?}");
                    assert_eq!(old.1.top, fresh.1.top);
                    let samples = |light: &crate::terrain::ColumnLighting| {
                        let mut values = light.cells.to_vec();
                        values.resize(Generator::Tall.height() * WIDTH * WIDTH, 0xf0);
                        values
                    };
                    assert!(samples(&old.1) == samples(&fresh.1), "stale light at {q:?}");
                }
                *old = fresh;
            }
        }
    }
}
