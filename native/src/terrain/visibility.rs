//! Cull 16 blocks at once before shading. Each row includes one cell on
//! either side, so the same bit operations handle interior and border faces.
use super::{Block, Column, WIDTH, partial_block, plant};
use rustcraft_voxel::shape::layer_height;

#[derive(Clone, Copy)]
enum Shape {
    Air,
    Water,
    Lava,
    Waterlogged,
    Glass,
    Cutout,
    Model,
    Layer,
    Solid,
}

// Decode the visibility rules once. Draw jobs can then read a whole
// interior row with one section lookup, including byte-packed sections.
// Defer the full palette walk to the first mesh so every binary avoids
// evaluating the same rules for thousands of poses at compile time.
static SHAPES: std::sync::LazyLock<[Shape; Block::ALL.len()]> = std::sync::LazyLock::new(|| {
    let mut table = [Shape::Air; Block::ALL.len()];
    let mut i = 0;
    while i < table.len() {
        table[i] = match Block::ALL[i] {
            b if b.is_air() => Shape::Air,
            b if b.is_water() => Shape::Water,
            b if b.is_lava() => Shape::Lava,
            b if b.is_waterlogged() => Shape::Waterlogged,
            b if matches!(b.launch_id(), 4389..=4391) => Shape::Air,
            Block::Glass => Shape::Glass,
            b if matches!(
                b.launch_id(),
                18 | 154 | 181 | 193 | 194 | 238 | 253 | 4227 | 4385 | 4386
            ) =>
            {
                Shape::Cutout
            }
            b if layer_height(b).is_some() => Shape::Layer,
            b if plant(b)
                || partial_block(b)
                || b.is_banner()
                || crate::machine_art::special(b) =>
            {
                Shape::Model
            }
            _ => Shape::Solid,
        };
        i += 1;
    }
    table
});

pub(super) fn solid(block: Block) -> bool {
    matches!(SHAPES[block as usize], Shape::Solid)
}

#[derive(Clone, Copy, Default)]
struct Row {
    cubes: u32,
    opaque: u32,
    water: u32,
    lava: u32,
    glass: u32,
    models: u32,
    layers: u32,
}

impl Row {
    fn insert(&mut self, index: usize, shape: Shape) {
        let bit = 1 << index;
        match shape {
            Shape::Air => return,
            Shape::Water => self.water |= bit,
            Shape::Lava => self.lava |= bit,
            Shape::Waterlogged => {
                self.water |= bit;
                self.models |= bit;
            }
            Shape::Glass => self.glass |= bit,
            // Keep the trunk behind open leaves.
            Shape::Cutout => {}
            Shape::Layer | Shape::Model => {
                if matches!(shape, Shape::Layer) {
                    self.layers |= bit;
                }
                self.models |= bit;
                return;
            }
            Shape::Solid => self.opaque |= bit,
        }
        self.cubes |= bit;
    }

    fn exposed(self, neighbor: Self, shift: u32) -> u32 {
        // Rotations only move the single border bit into the interior.
        // A recessed lava lip leaves part of the neighboring solid exposed.
        // The same face is visible from a submerged camera.
        let hidden = neighbor.opaque.rotate_right(shift)
            | (self.water & neighbor.water.rotate_right(shift))
            | (self.lava & neighbor.lava.rotate_right(shift))
            | (self.glass & neighbor.glass.rotate_right(shift));
        self.cubes & !hidden
    }
}

const STRIDE: usize = WIDTH + 2;
const INTERIOR: u32 = ((1 << WIDTH) - 1) << 1;

pub(super) struct Faces {
    bits: Vec<u64>,
    volume: usize,
}

impl Faces {
    pub fn new(size: [usize; 3], column: &Column, read: &impl Fn([i32; 3]) -> Block) -> Self {
        let shapes = &*SHAPES;
        let height = size[1];
        let volume = WIDTH * WIDTH * height;
        let mut bits = vec![0; 6 * volume / 64];
        let mut rows = vec![Row::default(); (height + 2) * STRIDE];
        // Preserve greedy merges across section boundaries, but never scan
        // empty sections between the ground and a high build. The zeroed
        // interior rows already expose both faces adjacent to that gap.
        debug_assert!(height.is_multiple_of(WIDTH));
        for section in 0..height / WIDTH {
            let fill = column.uniform_section(section);
            if fill == Some(Block::Air) {
                continue;
            }
            let opaque = fill.is_some_and(solid);
            for y in section * WIDTH + 1..=section * WIDTH + WIDTH {
                let world_y = column.min_y() + y as i32 - 1;
                for z in 0..STRIDE {
                    let row = &mut rows[y * STRIDE + z];
                    let border = |x| shapes[read([x, world_y, z as i32 - 1]) as usize];
                    if z == 0 || z == STRIDE - 1 {
                        for x in 1..=WIDTH {
                            row.insert(x, border(x as i32 - 1));
                        }
                    } else {
                        row.insert(0, border(-1));
                        if opaque {
                            row.cubes |= INTERIOR;
                            row.opaque |= INTERIOR;
                        } else {
                            for (x, shape) in
                                column.map_row(y - 1, z - 1, shapes).into_iter().enumerate()
                            {
                                row.insert(x + 1, shape);
                            }
                        }
                        row.insert(WIDTH + 1, border(WIDTH as i32));
                    }
                }
            }
        }
        for y in 0..height {
            for z in 0..WIDTH {
                let i = (y + 1) * STRIDE + z + 1;
                let row = rows[i];
                if (row.cubes | row.models) & INTERIOR == 0 {
                    continue;
                }
                let faces = [
                    row.exposed(row, u32::BITS - 1),
                    row.exposed(row, 1) | row.models,
                    row.exposed(rows[i - STRIDE], 0),
                    // A flat layer covers the cube underneath, while a
                    // recessed liquid surface can still show through the gap.
                    // Its own top always sits below the cell above it.
                    (row.exposed(rows[i + STRIDE], 0)
                        & (!rows[i + STRIDE].layers | row.water | row.lava))
                        | row.layers,
                    row.exposed(rows[i - 1], 0),
                    row.exposed(rows[i + 1], 0),
                ];
                for (side, visible) in faces.into_iter().enumerate() {
                    let mut remaining = visible & INTERIOR;
                    while remaining != 0 {
                        let x = remaining.trailing_zeros() as usize - 1;
                        remaining &= remaining - 1;
                        // Match the plane, row, column order of the greedy pass.
                        let index = side * volume
                            + match side / 2 {
                                0 => (x * WIDTH + z) * height + y,
                                1 => (y * WIDTH + x) * WIDTH + z,
                                _ => (z * height + y) * WIDTH + x,
                            };
                        bits[index / 64] |= 1 << (index % 64);
                    }
                }
            }
        }
        Self { bits, volume }
    }

    pub fn plane(
        &self,
        axis: usize,
        positive: bool,
        plane: usize,
        area: usize,
    ) -> impl Iterator<Item = usize> + Clone + '_ {
        // Heights are multiples of 16, hence all planes are word-aligned.
        debug_assert!(area.is_multiple_of(64));
        let start = ((axis * 2 + usize::from(positive)) * self.volume + plane * area) / 64;
        self.bits[start..start + area / 64]
            .iter()
            .enumerate()
            .flat_map(|(i, &word)| {
                let mut remaining = word;
                std::iter::from_fn(move || {
                    if remaining == 0 {
                        return None;
                    }
                    let bit = remaining.trailing_zeros();
                    remaining &= remaining - 1;
                    Some(i * 64 + bit as usize)
                })
            })
    }
}

#[test]
fn partly_transparent_faces_never_hide_the_next_block() {
    let atlas = crate::textures::original();
    for &block in Block::ALL {
        if !solid(block) {
            continue;
        }
        for face in 0..3 {
            let tile = super::source_tile(block, face) & 511;
            let (x, y) = (tile % 16 * 16, tile / 16 * 16);
            let painted = (0..256)
                .filter(|i| atlas[(x + i % 16, y + i / 16)][3] >= 128)
                .count();
            // An entirely empty slot falls back to the vertex color.
            assert!(matches!(painted, 0 | 256), "{block:?} tile {tile}");
        }
    }
}

#[test]
fn sparse_planes_match_individual_face_checks_across_borders() {
    // Exercise partial models, water/glass interfaces, all material IDs,
    // section boundaries, and different dimensions of the three plane layouts.
    let size = [WIDTH, 48, WIDTH];
    let read = |[x, y, z]: [i32; 3]| {
        if !(0..48).contains(&y) {
            return Block::Air;
        }
        let n = (x + 1 + 18 * (z + 1) + 324 * y) as usize;
        match n % 11 {
            0 => Block::Air,
            1 | 2 => Block::Water,
            3 | 4 => Block::Glass,
            5 => Block::Lava,
            6 => Block::LavaFlow4,
            _ => Block::ALL[(n / 11) % Block::ALL.len()],
        }
    };
    let mut world = rustcraft_voxel::World::with_generator(64, rustcraft_voxel::Generator::Natural);
    for y in 0..48 {
        for z in 0..WIDTH as i32 {
            for x in 0..WIDTH as i32 {
                world.set(x, y, z, read([x, y, z]));
            }
        }
    }
    let column = world.column(super::ChunkPos { x: 0, z: 0 });
    let faces = Faces::new(size, column, &read);
    let custom =
        |b| plant(b) || partial_block(b) || b.is_banner() || crate::machine_art::special(b);
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let area = size[u] * size[v];
        for positive in [false, true] {
            for plane in 0..size[axis] {
                let expected = (0..area).filter(|&i| {
                    let mut p = [0; 3];
                    p[axis] = plane as i32;
                    p[u] = (i % size[u]) as i32;
                    p[v] = (i / size[u]) as i32;
                    let block = read(p);
                    if block.is_waterlogged() && axis == 0 && positive {
                        return true;
                    }
                    let block = block.water_material();
                    if custom(block) {
                        return positive
                            && (axis == 0 || axis == 1 && layer_height(block).is_some());
                    }
                    p[axis] += if positive { 1 } else { -1 };
                    let neighbor = read(p).water_material();
                    if axis == 1
                        && positive
                        && !block.is_fluid()
                        && layer_height(neighbor).is_some()
                    {
                        return false;
                    }
                    block != Block::Air
                        && (neighbor == Block::Air
                            || custom(neighbor)
                            // Dyed glass remains a candidate until the
                            // mesher compares the two color identities.
                            || matches!(neighbor.launch_id(), 18 | 154 | 181 | 193 | 194 | 238 | 253 | 4227 | 4385 | 4386)
                            || (neighbor.is_water() && !block.is_water())
                            || (neighbor.is_lava() && !block.is_lava())
                            || (neighbor == Block::Glass && block != neighbor))
                });
                assert!(faces.plane(axis, positive, plane, area).eq(expected));
            }
        }
    }
}
