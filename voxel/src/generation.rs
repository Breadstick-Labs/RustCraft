use crate::{Block, ChunkPos, Column, WIDTH};

const SEA: i64 = 55;

pub fn seed_from_text(text: &str) -> u64 {
    if let Ok(number) = text.parse::<i64>() {
        return number as u64;
    }
    text.bytes().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

fn hash(seed: u64, x: i64, z: i64) -> u64 {
    let mut n = seed
        ^ (x as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ (z as u64).wrapping_mul(0xd1b54a32d192ed03);
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}

fn noise(seed: u64, x: i64, z: i64, scale: i64) -> i64 {
    let (cx, cz) = (x.div_euclid(scale), z.div_euclid(scale));
    let weight = |c: i64| {
        let t = c.rem_euclid(scale) * 256 / scale;
        t * t * (768 - 2 * t) / 65536
    };
    let sample = |dx, dz| (hash(seed, cx + dx, cz + dz) >> 56) as i64;
    let lerp = |a, b, t| a + (b - a) * t / 256;
    lerp(
        lerp(sample(0, 0), sample(1, 0), weight(x)),
        lerp(sample(0, 1), sample(1, 1), weight(x)),
        weight(z),
    )
}

fn elevation(seed: u64, x: i64, z: i64) -> i64 {
    let h = 39 + noise(seed, x, z, 64) * 46 / 255 + noise(seed ^ 1, x, z, 14) * 8 / 255;
    // A gently tapered shoreline gives every seed dry starting ground.
    h.max(SEA + 3 - x.abs().max(z.abs()))
}

fn ground(seed: u64, x: i64, z: i64, column: &mut Column, lx: usize, lz: usize) {
    let height = elevation(seed, x, z);
    let tunnel = noise(seed ^ 2, x, z, 32) - 128;
    let passage = 24 + noise(seed ^ 3, x, z, 48) * 45 / 255;
    let thickness = (14 - tunnel.abs()).clamp(0, 10) / 2;
    let ore = hash(seed ^ 4, x, z);
    let seam = (4 + ore % 43) as i64;
    for y in 0..=height.max(SEA) {
        let block = match y {
            0 => Block::Bedrock,
            _ if y > height => Block::Water,
            _ if (x.abs().max(z.abs()) > 2 || y < height - 3)
                && thickness > 0
                && (y - passage).abs() < thickness =>
            {
                Block::Air
            }
            _ if y + 3 > height && height <= SEA + 1 => Block::Sand,
            _ if y == height => Block::Grass,
            _ if y + 3 >= height => Block::Dirt,
            _ if y == seam && ore & 7 == 0 => Block::CoalOre,
            _ if y == seam + 1 && ore & 3 == 1 => Block::Gravel,
            _ => Block::Stone,
        };
        column.set(lx, y as usize, lz, block);
    }
}

fn trees(seed: u64, x0: i64, z0: i64, column: &mut Column) {
    // Visit anchors across the border too. A canopy belongs to its tree even
    // when the two columns generate on different workers or in reverse order.
    for gz in (z0 - 2).div_euclid(8)..=(z0 + 17).div_euclid(8) {
        for gx in (x0 - 2).div_euclid(8)..=(x0 + 17).div_euclid(8) {
            let h = hash(seed ^ 5, gx, gz);
            if h & 3 != 0 {
                continue;
            }
            let x = gx * 8 + ((h >> 2) & 7) as i64;
            let z = gz * 8 + ((h >> 5) & 7) as i64;
            let base = elevation(seed, x, z);
            if base <= SEA + 1 || x.abs().max(z.abs()) <= 2 {
                continue;
            }
            // Skip a tree when the cave opens through its root.
            let thickness = (14 - (noise(seed ^ 2, x, z, 32) - 128).abs()).clamp(0, 10) / 2;
            if (base - (24 + noise(seed ^ 3, x, z, 48) * 45 / 255)).abs() < thickness {
                continue;
            }
            let top = base + 4 + ((h >> 8) & 1) as i64;
            for wz in z - 2..=z + 2 {
                for wx in x - 2..=x + 2 {
                    let (lx, lz) = (wx - x0, wz - z0);
                    if !(0..16).contains(&lx) || !(0..16).contains(&lz) {
                        continue;
                    }
                    let (lx, lz) = (lx as usize, lz as usize);
                    let radius = (wx - x).abs().max((wz - z).abs());
                    for wy in base + 1..=top + 1 {
                        let block = if radius == 0 && wy <= top {
                            Block::Log
                        } else if wy >= top - 2
                            && radius <= if wy >= top { 1 } else { 2 }
                            && column.get(lx, wy as usize, lz) == Block::Air
                        {
                            Block::Leaves
                        } else {
                            continue;
                        };
                        column.set(lx, wy as usize, lz, block);
                    }
                }
            }
        }
    }
}

impl Column {
    pub(crate) fn preview(seed: u64, pos: ChunkPos) -> Self {
        let (x0, z0) = (
            i64::from(pos.x) * WIDTH as i64,
            i64::from(pos.z) * WIDTH as i64,
        );
        let mut column = Column::empty();
        for z in 0..WIDTH {
            for x in 0..WIDTH {
                ground(seed, x0 + x as i64, z0 + z as i64, &mut column, x, z);
            }
        }
        trees(seed, x0, z0, &mut column);
        column.compact();
        column
    }
}

/// Standing cell at the seedÃ¢â‚¬â„¢s dry, unobstructed starting point.
pub(crate) fn preview_spawn(seed: u64) -> [i32; 3] {
    [0, elevation(seed, 0, 0) as i32 + 1, 0]
}
