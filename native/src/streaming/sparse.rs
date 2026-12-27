//! Indirect light can make a single cell dirty a wide area. Keep the wide
//! invalidation unless we can prove that neither light channel crosses the
//! edited shaft. Never depend on which producer described the change.
use super::{ChunkPos, Column, World};
use rustcraft_voxel::Block;
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Sparse {
    // Nine recent columns. Copy-on-write retains the last published pages
    // cheaply. Other edits and in-flight snapshots use the normal path.
    source: Vec<(ChunkPos, Column)>,
    pub edit: Option<[i32; 2]>,
}

fn solid(b: Block) -> bool {
    matches!(
        b,
        Block::Stone | Block::Dirt | Block::Grass | Block::Cobblestone
    )
}

impl Sparse {
    pub fn remember(&mut self, world: &World, order: &[ChunkPos]) {
        self.source.clear();
        self.source.extend(
            order
                .iter()
                .take(9)
                .filter_map(|&p| world.loaded(p).cloned().map(|c| (p, c))),
        );
    }

    pub fn narrow(&mut self, world: &World, invalid: &mut HashSet<ChunkPos>) {
        let Some([x, z]) = self.edit.take() else {
            return;
        };
        if !self.local(world, x, z) {
            return;
        }
        // Include side, corner and partial-model samples, including any
        // existing atomic seam. The center still solves the entire shaft.
        invalid.retain(|p| {
            let distance = |v: i32, index: i32| {
                let min = index.saturating_mul(16);
                v.abs_diff(v.clamp(min, min.saturating_add(15)))
            };
            distance(x, p.x) <= 2 && distance(z, p.z) <= 2
        });
    }

    fn local(&self, world: &World, x: i32, z: i32) -> bool {
        let pos = ChunkPos::at(x, z);
        let Some((_, before)) = self.source.iter().find(|(p, _)| *p == pos) else {
            return false;
        };
        let Some(now) = world.loaded(pos) else {
            return false;
        };
        let Some(([a, y, b], old, new)) = before.single_terrain_edit(now) else {
            return false;
        };
        if a != x.rem_euclid(16) || b != z.rem_euclid(16) {
            return false;
        }
        // Identical attenuation and emission. Both blocks are full cubes.
        if solid(old) && solid(new) {
            return true;
        }
        if !(solid(old) && new.is_air() || solid(new) && old.is_air()) {
            return false;
        }
        exposed(world, [x, y, z]).is_some()
    }
}

fn exposed(world: &World, [x, y, z]: [i32; 3]) -> Option<()> {
    x.checked_sub(15)?;
    x.checked_add(15)?;
    z.checked_sub(15)?;
    z.checked_add(15)?;
    // No adjacent stairs, walls, panes, directional profiles or support
    // shapes may acquire a different state because of this edit.
    for xx in x - 1..=x + 1 {
        for zz in z - 1..=z + 1 {
            for h in y - 1..=y + 1 {
                let b = world.loaded_cell([xx, h, zz])?;
                if !b.is_air() && !solid(b) {
                    return None;
                }
            }
        }
    }
    // Find the solid stop below the edit. The changed shaft between it
    // and the sky must be air, with all exits either in direct sunlight
    // (already 15), or an opaque cube. A cave or overhang stays wide.
    let mut bottom = y - 1;
    loop {
        let b = world.loaded_cell([x, bottom, z])?;
        if solid(b) {
            break;
        }
        if !b.is_air() {
            return None;
        }
        bottom -= 1;
    }
    for [dx, dz] in [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]] {
        let xx = x + dx;
        let zz = z + dz;
        let col = world.loaded(ChunkPos::at(xx, zz))?;
        let top = col.min_y() + col.occupied_height() as i32;
        let mut shade = false;
        for h in (bottom + 1..top).rev() {
            if dx == 0 && dz == 0 && h == y {
                continue;
            }
            let b = col.get_signed(xx.rem_euclid(16) as usize, h, zz.rem_euclid(16) as usize);
            if b.is_air() && !shade {
                continue;
            }
            if !solid(b) || (dx == 0 && dz == 0) {
                return None;
            }
            shade = true;
        }
    }
    // Even a shaft in full sun can carry block light. Crossing our edit
    // would require an emitter no farther away than fourteen steps.
    for dx in -14i32..=14 {
        let n = 14 - dx.abs();
        for dz in -n..=n {
            let m = n - dz.abs();
            let xx = x + dx;
            let zz = z + dz;
            let col = world.loaded(ChunkPos::at(xx, zz))?;
            let max = col.min_y() + col.occupied_height() as i32;
            for h in (y - m).max(col.min_y())..(y + m + 1).min(max) {
                if col
                    .get_signed(xx.rem_euclid(16) as usize, h, zz.rem_euclid(16) as usize)
                    .emission()
                    != 0
                {
                    return None;
                }
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{column_quads, neighbors};
    use rustcraft_voxel::Generator;

    fn flat() -> (World, Vec<ChunkPos>) {
        let mut world = World::with_generator(927, Generator::Tall);
        let center = ChunkPos::at(-1, 8);
        let order: Vec<_> = std::iter::once(center).chain(neighbors(center)).collect();
        for &p in &order {
            for q in neighbors(p) {
                world.install(q, Column::empty_for(Generator::Tall));
            }
        }
        for x in -5..=2 {
            for z in 5..=10 {
                world.set(x, -33, z, Block::Stone);
            }
        }
        (world, order)
    }

    // Build every neighbor twice. Any column retained by the narrow path
    // must have identical geometry and an equivalent light field, including
    // the implicit sunlit rows above the stored range.
    fn check_boundary(
        world: &mut World,
        positions: &[ChunkPos],
        [x, y, z]: [i32; 3],
        block: Block,
    ) {
        let mut stream = super::super::TerrainStream::new(1);
        for &p in positions {
            stream.resident.insert(p, 1);
        }
        let build = |world: &World, q| {
            column_quads(
                q,
                world.loaded(q).unwrap(),
                neighbors(q).map(|p| world.loaded(p)),
            )
        };
        let cached: Vec<_> = positions.iter().map(|&q| build(world, q)).collect();
        stream.sparse.remember(world, positions);
        stream.settled = true;
        world.set(x, y, z, block);
        stream.invalidate(x, z);
        assert!(stream.invalid.len() > 2);
        stream.sparse.narrow(world, &mut stream.invalid);
        assert_eq!(
            stream.invalid,
            std::collections::HashSet::from([ChunkPos::at(x, z), ChunkPos::at(x + 1, z)])
        );
        for (&p, (mesh, light)) in positions.iter().zip(cached) {
            if stream.invalid.contains(&p) {
                continue;
            }
            let (fresh, current) = build(world, p);
            assert!(mesh.bytes == fresh.bytes);
            assert_eq!(mesh.draws.ends, fresh.draws.ends);
            assert_eq!(light.top, current.top);
            for i in 0..light.cells.len().max(current.cells.len()) {
                assert_eq!(
                    light.cells.get(i).copied().unwrap_or(0xf0),
                    current.cells.get(i).copied().unwrap_or(0xf0)
                );
            }
        }
    }

    #[test]
    fn the_boundary_fixture_changes_only_the_touching_columns() {
        let mut world = World::new(crate::benchmark::SEED);
        let center = ChunkPos::at(15, 8);
        let order: Vec<_> = std::iter::once(center).chain(neighbors(center)).collect();
        for &p in &order {
            for q in neighbors(p) {
                world.column(q);
            }
        }
        let y = crate::benchmark::FLIGHT_ORIGIN[1] as i32 - 2;
        assert!(world.get(15, y, 8).is_air());
        for block in [Block::Stone, Block::Air] {
            check_boundary(&mut world, &order, [15, y, 8], block);
        }
    }

    #[test]
    fn daylight_repairs_omit_only_unchanged_full_meshes_and_light() {
        let (mut world, positions) = flat();
        for (y, b) in [
            (-18, Block::Stone),
            (-18, Block::Dirt),
            (-18, Block::Air),
            (303, Block::Stone),
            (303, Block::Air),
        ] {
            check_boundary(&mut world, &positions, [-1, y, 8], b);
        }
    }

    #[test]
    fn emissions_shape_changes_sky_exits_and_multiple_edits_stay_wide() {
        for (cell, b) in [
            ([0, -18, 8], Block::WoodStairs),
            ([-1, -20, 8], Block::Water),
            ([-1, 70, 8], Block::Stone),
            ([0, -24, 8], Block::Stone),
            ([0, -18, 18], Block::Glowstone),
            ([-1, -18, 12], Block::Torch),
        ] {
            let (mut world, positions) = flat();
            let mut cache = Sparse::default();
            world.set(cell[0], cell[1], cell[2], b);
            cache.remember(&world, &positions);
            world.set(-1, -18, 8, Block::Stone);
            assert!(!cache.local(&world, -1, 8), "unexpected repair at {cell:?}");
        }
        let (mut world, positions) = flat();
        let mut cache = Sparse::default();
        cache.remember(&world, &positions);
        world.set(-1, -18, 8, Block::Stone);
        assert!(cache.local(&world, -1, 8));
        world.set(-1, -19, 8, Block::Dirt);
        assert!(!cache.local(&world, -1, 8));
    }
}
