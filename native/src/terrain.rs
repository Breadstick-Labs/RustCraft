//! Merge adjacent visible faces before uploading a column to the GPU.
use rustcraft_voxel::{Block, ChunkPos, Column, HEIGHT, WIDTH};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub color: [f32; 3],
    pub tile: u32,
}

fn color(block: Block, axis: usize, positive: bool) -> [f32; 3] {
    let rgb = match block {
        Block::Grass if axis == 1 && positive => [0.43, 0.61, 0.26],
        Block::Grass => [0.52, 0.34, 0.22],
        Block::Dirt => [0.48, 0.34, 0.22],
        Block::Stone => [0.54, 0.56, 0.55],
        Block::EndStone => [0.84, 0.83, 0.58],
        Block::Obsidian => [0.185, 0.145, 0.26],
        Block::EndPortalFrame => [0.25, 0.44, 0.36],
        Block::EndPortal => [0.045, 0.085, 0.13],
        Block::DragonEgg => [0.15, 0.09, 0.21],
        Block::Bedrock => [0.25, 0.26, 0.27],
        Block::CoalOre => [0.35, 0.35, 0.34],
        Block::Sand => [0.86, 0.77, 0.54],
        Block::Gravel => [0.55, 0.51, 0.48],
        Block::Water => [0.22, 0.52, 0.64],
        Block::Log => [0.41, 0.29, 0.17],
        Block::Leaves => [0.24, 0.45, 0.19],
        Block::Air => [0.0; 3],
        _ => match block.launch_id() {
            4 | 48 => [0.41, 0.45, 0.44],
            5 | 53 | 85 => [0.69, 0.50, 0.28],
            58 if axis == 1 => [0.64, 0.43, 0.18],
            58 => [0.45, 0.27, 0.13],
            50 | 89 | 91 => [1.0, 0.82, 0.39],
            61 | 62 => [0.32, 0.34, 0.34],
            26 => [0.7, 0.18, 0.16],
            35 => [0.86, 0.87, 0.81],
            10 | 11 => [0.97, 0.38, 0.07],
            8 => [0.22, 0.52, 0.64],
            20 | 79 | 102 => [0.61, 0.82, 0.91],
            14 | 41 => [0.83, 0.68, 0.23],
            15 | 42 => [0.74, 0.67, 0.57],
            56 | 57 => [0.29, 0.79, 0.76],
            87 | 112 => [0.46, 0.23, 0.23],
            6 | 31 | 59 | 106 => [0.37, 0.59, 0.18],
            51 => [1., 0.49, 0.12],
            _ => [0.55, 0.54, 0.50],
        },
    };
    let shade = match (axis, positive) {
        (1, true) => 1.0,
        (1, false) => 0.56,
        (0, true) | (2, false) => 0.86,
        _ => 0.73,
    };
    rgb.map(|c| c * shade)
}

pub fn mesh_column(pos: ChunkPos, column: &Column, neighbors: [Option<&Column>; 4]) -> Vec<Vertex> {
    let size = [WIDTH, HEIGHT, WIDTH];
    let read = |p: [i32; 3]| {
        let [x, y, z] = p;
        if !(0..HEIGHT as i32).contains(&y) {
            return Block::Air;
        }
        let source = if x < 0 {
            neighbors[0]
        } else if x >= WIDTH as i32 {
            neighbors[1]
        } else if z < 0 {
            neighbors[2]
        } else if z >= WIDTH as i32 {
            neighbors[3]
        } else {
            Some(column)
        };
        source.map_or(Block::Air, |c| {
            c.get(
                x.rem_euclid(WIDTH as i32) as usize,
                y as usize,
                z.rem_euclid(WIDTH as i32) as usize,
            )
        })
    };
    let mut mesh = Vec::new();
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let mut mask = vec![Block::Air; size[u] * size[v]];
        for positive in [false, true] {
            for plane in 0..size[axis] {
                for row in 0..size[v] {
                    for col in 0..size[u] {
                        let mut p = [0; 3];
                        p[axis] = plane as i32;
                        p[u] = col as i32;
                        p[v] = row as i32;
                        let block = read(p);
                        if crate::machine_art::special(block) {
                            if axis == 0 && positive {
                                crate::machine_art::device(
                                    &mut mesh,
                                    [
                                        (pos.x * WIDTH as i32 + p[0]) as f32,
                                        p[1] as f32,
                                        (pos.z * WIDTH as i32 + p[2]) as f32,
                                    ],
                                    block,
                                    [[1, 0], [-1, 0], [0, 1], [0, -1]].map(|[x, z]| {
                                        [-1, 0, 1].into_iter().any(|y| {
                                            matches!(
                                                read([p[0] + x, p[1] + y, p[2] + z]).launch_id(),
                                                27 | 28 | 66
                                            )
                                        })
                                    }),
                                );
                            }
                            mask[row * size[u] + col] = Block::Air;
                            continue;
                        }
                        p[axis] += if positive { 1 } else { -1 };
                        let outside = read(p);
                        mask[row * size[u] + col] = if outside == Block::Air
                            || crate::machine_art::special(outside)
                            || (outside == Block::Water && block != Block::Water)
                        {
                            block
                        } else {
                            Block::Air
                        };
                    }
                }
                for row in 0..size[v] {
                    for col in 0..size[u] {
                        let here = row * size[u] + col;
                        let block = mask[here];
                        if block == Block::Air {
                            continue;
                        }
                        let mut width = 1;
                        while col + width < size[u] && mask[here + width] == block {
                            width += 1;
                        }
                        let mut height = 1;
                        while row + height < size[v]
                            && mask[here + height * size[u]..here + height * size[u] + width]
                                .iter()
                                .all(|&b| b == block)
                        {
                            height += 1;
                        }
                        for r in 0..height {
                            mask[here + r * size[u]..here + r * size[u] + width].fill(Block::Air);
                        }
                        let corners = [[0, 0], [width, 0], [width, height], [0, height]];
                        let indices = if positive {
                            [0, 1, 2, 0, 2, 3]
                        } else {
                            [0, 2, 1, 0, 3, 2]
                        };
                        let color = color(block, axis, positive);
                        for index in indices {
                            let mut p = [0.0; 3];
                            p[axis] = (plane + usize::from(positive)) as f32;
                            p[u] = (col + corners[index][0]) as f32;
                            p[v] = (row + corners[index][1]) as f32;
                            p[0] += pos.x as f32 * WIDTH as f32;
                            p[2] += pos.z as f32 * WIDTH as f32;
                            let face = if axis == 1 {
                                if positive { 1 } else { 2 }
                            } else {
                                0
                            };
                            mesh.push(Vertex {
                                pos: p,
                                color,
                                tile: u32::from(block.launch_id()) * 3 + face,
                            });
                        }
                    }
                }
            }
        }
    }
    mesh
}
