//! Sparse local effects and replicated deltas share the same lighting
//! footprint and atomic seam publication as direct edits.
use super::{ChunkPos, TerrainStream};
use rustcraft_net::{Dimension, Tick};
use rustcraft_voxel::{Block, WIDTH};
use smallvec::SmallVec;

const SPARSE: usize = 16;

fn coordinate(pos: ChunkPos, offset: usize) -> [i32; 2] {
    let origin = |n: i32| n.saturating_mul(WIDTH as i32);
    [
        origin(pos.x).saturating_add((offset % WIDTH) as i32),
        origin(pos.z).saturating_add((offset / WIDTH % WIDTH) as i32),
    ]
}

impl TerrainStream {
    // Dense updates already mark all light neighbors. Retain one visible
    // edge (prefer a corner) for atomic upload just as a sparse edit would.
    // Staging all nine would exceed the per-frame upload allowance.
    fn stage_border(&mut self, changed: impl Iterator<Item = [i32; 2]>) {
        let mut edge = None;
        for [x, z] in changed {
            let border = |n: i32| matches!(n.rem_euclid(WIDTH as i32), 0 | 15);
            let (a, b) = (border(x), border(z));
            if (a || b) && self.resident.contains_key(&ChunkPos::at(x, z)) {
                edge.get_or_insert([x, z]);
                if a && b {
                    edge = Some([x, z]);
                    break;
                }
            }
        }
        if let Some([x, z]) = edge {
            self.invalidate(x, z);
        }
    }

    pub(crate) fn invalidate_tick(&mut self, tick: &Tick, dimension: Dimension) {
        if tick.changes.is_empty() {
            return;
        }
        // Include guest actions as well as the local player's and the
        // simulation's edits. An arrival can also build an entire gate.
        let mut cells = SmallVec::<[([i32; 2], ChunkPos); SPARSE]>::new();
        let mut dense = tick.effects.arrival;
        let changed = || {
            let actions = tick
                .actions
                .iter()
                .filter(|action| action.dimension == dimension)
                .filter_map(|action| action.changed);
            tick.effects.changed_cells.iter().copied().chain(actions)
        };
        if !dense {
            for [x, _, z] in changed() {
                if cells.len() == SPARSE {
                    dense = true;
                    break;
                }
                cells.push(([x, z], ChunkPos::at(x, z)));
            }
            cells.sort_unstable();
            cells.dedup();
        }
        if dense {
            self.stage_border(changed().map(|[x, _, z]| [x, z]));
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
    }

    pub(crate) fn invalidate_patch(&mut self, pos: ChunkPos, cells: &[(u32, Block)]) {
        if cells.len() > SPARSE {
            self.invalidate_column(pos);
            self.stage_border(cells.iter().map(|&(i, _)| coordinate(pos, i as usize)));
            return;
        }
        // Cell indices are Y/Z/X, including in signed-height saves.
        let mut offsets = SmallVec::<[usize; SPARSE]>::new();
        offsets.extend(cells.iter().map(|&(i, _)| i as usize % (WIDTH * WIDTH)));
        offsets.sort_unstable();
        offsets.dedup();
        for i in offsets {
            let [x, z] = coordinate(pos, i);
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
    fn sparse_and_dense_lava_changes_stage_the_same_signed_corner() {
        let pos = ChunkPos::at(-1, -1);
        let dim = Dimension::Overworld;
        for count in [16, 17] {
            let mut tick = Tick::default();
            tick.changes.push(Change {
                dimension: dim,
                chunk: pos,
            });
            let mut edits = vec![];
            // Earlier changes are interior. Only the last one changes
            // shared heights in every column around the corner.
            for i in 0..count {
                let at = if i == count - 1 { -1 } else { -8 };
                tick.effects.changed_cells.push([at, i - 29, at]);
                let ix = ((i + 35) * 256 + (at + 16) * 17) as u32;
                edits.push((ix, Block::LavaFlow6));
            }
            let mut local = resident(pos);
            let mut remote = resident(pos);
            let far = ChunkPos::at(-48, -48);
            remote.resident.insert(far, 1);
            remote.pending_mesh.insert(far, 3);
            local.invalidate_tick(&tick, dim);
            remote.invalidate_patch(pos, &edits);
            assert_eq!(local.invalid, remote.invalid);
            assert_eq!(local.seam, remote.seam);
            assert_eq!(remote.seam.len(), 4);
            assert_eq!(remote.invalid.len(), if count == 17 { 9 } else { 6 });
            assert_eq!(remote.pending_mesh.get(&far), Some(&3));
        }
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
