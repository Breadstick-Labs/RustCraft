//! Merge adjacent visible faces before uploading a column to the GPU.
use rustcraft_voxel::{Block, ChunkPos, Column, HEIGHT, WIDTH};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub color: [f32; 3],
}

fn color(block: Block, axis: usize, positive: bool) -> [f32; 3] {
    let rgb = match block {
        Block::Grass if axis == 1 && positive => [0.43, 0.61, 0.26],
        Block::Grass => [0.52, 0.34, 0.22],
        Block::Dirt => [0.48, 0.34, 0.22],
        Block::Stone => [0.54, 0.56, 0.55],
        Block::Bedrock => [0.25, 0.26, 0.27],
        Block::CoalOre => [0.35, 0.35, 0.34],
        Block::Sand => [0.86, 0.77, 0.54],
        Block::Gravel => [0.55, 0.51, 0.48],
        Block::Water => [0.22, 0.52, 0.64],
        Block::Log => [0.41, 0.29, 0.17],
        Block::Leaves => [0.24, 0.45, 0.19],
        Block::Air => [0.0; 3],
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
                        p[axis] += if positive { 1 } else { -1 };
                        let outside = read(p);
                        mask[row * size[u] + col] = if outside == Block::Air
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
                            mesh.push(Vertex { pos: p, color });
                        }
                    }
                }
            }
        }
    }
    mesh
}
