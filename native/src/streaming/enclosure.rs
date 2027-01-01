//! A bounded test for the common case of a small, sealed underground room.
//! Only a proof of enclosure can hide distant columns. An open shaft,
//! missing column or exhausted budget immediately restores the full draw.
use super::{ChunkPos, TerrainStream, World};
use rustcraft_voxel::Block;

type Cell = [i32; 3];
type Bounds = [ChunkPos; 2];

pub(super) struct Enclosure {
    eye: Cell,
    bounds: Option<Bounds>,
}

impl TerrainStream {
    pub(crate) fn enclosure(&mut self, world: &World, eye: Cell) -> Option<Bounds> {
        // During streaming the visible meshes can be older than the world.
        // Also avoid charging exploration to an already busy upload frame.
        if !self.settled {
            return None;
        }
        if let Some(cache) = &self.enclosure
            && cache.eye == eye
        {
            return cache.bounds;
        }
        let bounds = reachable(world, eye);
        self.enclosure = Some(Enclosure { eye, bounds });
        bounds
    }
}

// The shader's plain faces return alpha 1 even when the artist's texels
// are transparent. Never assume a partial shape or unknown material seals.
fn closed(block: Block) -> bool {
    matches!(
        block,
        Block::Stone | Block::Dirt | Block::Cobblestone | Block::Sand | Block::Gravel
    )
}

fn reachable(world: &World, [x, y, z]: Cell) -> Option<Bounds> {
    const R: i32 = 16;
    const BUDGET: usize = 4096;
    let min = [x.checked_sub(R)?, y.checked_sub(R)?, z.checked_sub(R)?];
    x.checked_add(R)?;
    y.checked_add(R)?;
    z.checked_add(R)?;
    // No solid roof nearby is an immediate escape. In open terrain this
    // costs at most sixteen reads per camera cell, with no flood or heap.
    if !(1..R).any(|h| world.loaded_cell([x, y + h, z]).is_some_and(closed)) {
        return None;
    }
    // The gameplay near plane fits inside this neighborhood even at the
    // widest supported FOV. Avoid clipping away a wall used by this test.
    for a in x - 1..=x + 1 {
        for b in y - 1..=y + 1 {
            for c in z - 1..=z + 1 {
                if !world.loaded_cell([a, b, c])?.is_air() {
                    return None;
                }
            }
        }
    }
    let mut seen = [0u32; 32 * 32];
    let mut stack = vec![[x, y, z]];
    let (mut left, mut right, mut north, mut south) = (x, x, z, z);
    let mut remaining = BUDGET;
    while let Some([a, b, c]) = stack.pop() {
        remaining = remaining.checked_sub(1)?;
        // Also visit corner and edge neighbors. Touching opaque corners
        // alone do not suffice to occlude the space beyond them.
        for yy in b - 1..=b + 1 {
            for zz in c - 1..=c + 1 {
                for xx in a - 1..=a + 1 {
                    let dx = (xx - min[0]) as u32;
                    let dy = (yy - min[1]) as u32;
                    let dz = (zz - min[2]) as u32;
                    if dx >= 32 || dy >= 32 || dz >= 32 {
                        return None;
                    }
                    let bits = &mut seen[(dy * 32 + dz) as usize];
                    let mask = 1 << dx;
                    if *bits & mask != 0 {
                        continue;
                    }
                    *bits |= mask;
                    if !closed(world.loaded_cell([xx, yy, zz])?) {
                        if dx == 0 || dy == 0 || dz == 0 || dx == 31 || dy == 31 || dz == 31 {
                            return None;
                        }
                        stack.push([xx, yy, zz]);
                    }
                    left = left.min(xx);
                    right = right.max(xx);
                    north = north.min(zz);
                    south = south.max(zz);
                }
            }
        }
    }
    // Include the wall itself and a block of padding for modeled geometry.
    Some([
        ChunkPos::at(left.checked_sub(1)?, north.checked_sub(1)?),
        ChunkPos::at(right.checked_add(1)?, south.checked_add(1)?),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Generator;

    fn room(world: &mut World, x: i32, y: i32, z: i32) {
        for dx in -5i32..=5 {
            for dy in -5i32..=5 {
                for dz in -5i32..=5 {
                    let wall = dx.abs().max(dy.abs()).max(dz.abs()) == 5;
                    world.set(
                        x + dx,
                        y + dy,
                        z + dz,
                        if wall { Block::Stone } else { Block::Air },
                    );
                }
            }
        }
    }

    #[test]
    fn signed_height_room_keeps_boundary_and_reopens_on_the_first_edit() {
        let mut world = World::with_generator(94, Generator::Tall);
        let eye = [-16, -32, -16];
        room(&mut world, -16, -32, -16);
        let mut stream = TerrainStream::new(1);
        stream.settled = true;
        assert_eq!(
            stream.enclosure(&world, eye),
            Some([ChunkPos::at(-22, -22), ChunkPos::at(-10, -10)])
        );
        for i in 5..=17 {
            world.set(-16 + i, -32, -16, Block::Air);
        }
        stream.invalidate(-11, -16);
        assert!(stream.enclosure(&world, eye).is_none());
        stream.settled = true;
        assert!(stream.enclosure(&world, eye).is_none());
        for block in [Block::Glass, Block::Water, Block::WoodStairs, Block::Air] {
            world.set(-11, -32, -16, block);
            assert!(reachable(&world, eye).is_none());
        }
        world.set(-11, -32, -16, Block::Stone);
        assert!(reachable(&world, eye).is_some());
        assert!(reachable(&world, [-12, -32, -16]).is_none());
        for i in 5..=17 {
            world.set(-16, -32 + i, -16, Block::Air);
        }
        assert!(reachable(&world, eye).is_none());
    }

    #[test]
    fn near_the_border_or_missing_data_never_generates_or_hides_terrain() {
        let mut world = World::with_generator(94, Generator::Tall);
        room(&mut world, 0, 300, 0);
        assert!(reachable(&world, [0, 300, 0]).is_some());
        world.unload(ChunkPos::at(-1, -1));
        let count = world.loaded_count();
        for eye in [[0, 300, 0], [i32::MIN, 0, 0], [0, 320, 0], [0, -65, 0]] {
            assert!(reachable(&world, eye).is_none());
        }
        assert_eq!(world.loaded_count(), count);
    }
}
