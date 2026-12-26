//! Deterministic terrain for the two destination dimensions.
use crate::climate::{field, hash};
use crate::{Block, ChunkPos, Column, HEIGHT, WIDTH};

mod groves;
pub use groves::{HugeFungus, groves};
pub(crate) use groves::{groves_for, surface as grove_surface};
pub const END_ARRIVAL: [i32; 3] = [100, 50, 0];
pub const EXIT: [i32; 3] = [0, 65, 0];

/// The same footprint is used to check for obstructions and to draw the
/// reward after the dragon fight. No exit field exists on a fresh island.
pub fn fountain_disk([x, _, z]: [i32; 3]) -> impl Iterator<Item = (i32, i32, i32)> {
    (-3..=3).flat_map(move |i| {
        (-3..=3).filter_map(move |j| {
            let d = i * i + j * j;
            (d <= 12).then_some((x + i, z + j, d))
        })
    })
}

pub fn fountain(center: [i32; 3], mut set: impl FnMut(i32, i32, i32, Block)) {
    let [x, y, z] = center;
    for (i, j, d) in fountain_disk(center) {
        set(i, y - 1, j, Block::Bedrock);
        let field = (1..7).contains(&d);
        set(
            i,
            y,
            j,
            if field {
                Block::EndPortal
            } else {
                Block::Bedrock
            },
        );
    }
    for h in 1..4 {
        set(x, y + h, z, Block::Bedrock);
    }
    set(x, y + 4, z, Block::DragonEgg);
}

pub fn pillars(seed: u64) -> [[i32; 4]; 10] {
    const CENTERS: [(i32, i32); 10] = [
        (40, 0),
        (32, 24),
        (13, 38),
        (-13, 38),
        (-32, 24),
        (-40, 0),
        (-32, -24),
        (-13, -38),
        (13, -38),
        (32, -24),
    ];
    std::array::from_fn(|i| {
        let (x, z) = CENTERS[i];
        let h = hash(seed ^ 620, x.into(), 3, z.into());
        [
            x + (h % 5) as i32 - 2,
            78 + (h % 27) as i32,
            z + ((h >> 8) % 5) as i32 - 2,
            2 + ((h >> 16) % 3) as i32,
        ]
    })
}

pub fn end_column(seed: u64, pos: ChunkPos) -> Column {
    let mut c = Column::empty();
    let x0 = i64::from(pos.x) * 16;
    let z0 = i64::from(pos.z) * 16;
    let towers = pillars(seed);
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            let wx = x0 + x as i64;
            let wz = z0 + z as i64;
            if wx.abs().max(wz.abs()) <= 100 {
                let distance = wx * wx + wz * wz;
                let score = 5200 - distance + field(seed ^ 71, wx, wz, 24) as i64;
                if score > 0 {
                    let top = 61
                        + (score / 1700) as usize
                        + (field(seed ^ 72, wx, wz, 11) + 1024) as usize / 320;
                    let bottom = top - (score / 260).clamp(1, 21) as usize;
                    for y in bottom..=top {
                        c.set(x, y, z, Block::EndStone);
                    }
                }
                for &[cx, top, cz, r] in &towers {
                    let dx = wx - i64::from(cx);
                    let dz = wz - i64::from(cz);
                    if dx * dx + dz * dz <= i64::from(r * r) {
                        for y in 55..=top as usize {
                            c.set(x, y, z, Block::Obsidian);
                        }
                        if dx == 0 && dz == 0 {
                            c.set(x, top as usize, z, Block::Bedrock);
                        }
                    }
                }
            }
            if (wx - 100).abs() <= 2 && wz.abs() <= 2 {
                c.set(x, 49, z, Block::Obsidian);
                for y in 50..54 {
                    c.set(x, y, z, Block::Air);
                }
            }
        }
    }
    c.compact();
    c
}

fn fortress_offset(seed: u64, wx: i64, wz: i64) -> (i64, i64) {
    let (gx, gz) = (wx.div_euclid(240), wz.div_euclid(240));
    let h = hash(seed ^ 890, gx, 0, gz);
    let dx = wx.rem_euclid(240) - 80 - (h % 61) as i64;
    let dz = wz.rem_euclid(240) - 80 - ((h >> 8) % 61) as i64;
    (dx, dz)
}
/// Reserve both bridge axes, rooms, cage and the approach to each.
pub(crate) fn protected(seed: u64, x: i64, z: i64) -> bool {
    let (dx, dz) = fortress_offset(seed, x, z);
    (dx.abs() <= 9 && dz.abs() <= 44) || (dz.abs() <= 9 && dx.abs() <= 44)
}
const FORTRESS_FLOOR: usize = 62;
const SPAN: i64 = 43;
const CAGE: i64 = 39;
const CAGE_RADIUS: i64 = 5;

enum FortressPiece {
    Room,
    Cage,
    Bridge,
}

fn fortress_piece(dx: i64, dz: i64) -> Option<FortressPiece> {
    if dx.abs() <= 8 && dz.abs() <= 8 {
        Some(FortressPiece::Room)
    } else if (dx - CAGE).abs() <= CAGE_RADIUS && dz.abs() <= CAGE_RADIUS {
        Some(FortressPiece::Cage)
    } else if (dx.abs() < 4 && dz.abs() <= SPAN) || (dz.abs() < 4 && dx.abs() <= SPAN) {
        Some(FortressPiece::Bridge)
    } else {
        None
    }
}

/// Select the fortress population without generating terrain. Inside a piece
/// the floor can change. Between pieces only nether bricks qualify. Supports
/// below the double deck do not extend the volume down to the lava.
pub fn in_nether_fortress(
    generator: crate::Generator,
    seed: u64,
    [x, y, z]: [i32; 3],
    support: Block,
) -> bool {
    let floor = FORTRESS_FLOOR as i32;
    if !generator.has_fortresses() || !(floor - 1..=floor + 6).contains(&y) {
        return false;
    }
    let (dx, dz) = fortress_offset(seed, x.into(), z.into());
    fortress_piece(dx, dz).is_some()
        || support == Block::NetherBricks
            && (-SPAN..=CAGE + CAGE_RADIUS).contains(&dx)
            && dz.abs() <= SPAN
}

pub(crate) fn fortress(c: &mut Column, x: usize, z: usize, wx: i64, wz: i64, seed: u64) {
    let (dx, dz) = fortress_offset(seed, wx, wz);
    let Some(piece) = fortress_piece(dx, dz) else {
        return;
    };
    let floor = FORTRESS_FLOOR;
    for y in floor..floor + 7 {
        c.set(x, y, z, Block::Air);
    }
    c.set(x, floor - 1, z, Block::NetherBricks);
    c.set(x, floor, z, Block::NetherBricks);
    if wx.rem_euclid(10) < 3 && wz.rem_euclid(10) < 3 {
        for y in 15..floor {
            c.set(x, y, z, Block::NetherBricks);
        }
    }
    if matches!(piece, FortressPiece::Room) {
        c.set(x, floor + 6, z, Block::NetherBricks);
        if (dx.abs() == 8 && dz.abs() > 2) || (dz.abs() == 8 && dx.abs() > 2) {
            for y in floor + 1..floor + 6 {
                c.set(x, y, z, Block::NetherBricks);
            }
        } else if dx.abs() == 4 && dz.abs() < 6 {
            c.set(x, floor, z, Block::SoulSand);
            c.set(x, floor + 1, z, Block::NetherWart);
        }
    } else if dx == CAGE && dz == 0 {
        c.set(x, floor + 1, z, Block::Spawner);
    } else if (dx.abs() == 3 || dz.abs() == 3) && (dx.abs() > 8 || dz.abs() > 8) {
        c.set(x, floor + 1, z, Block::NetherFence);
    }
}

pub(crate) fn nether_floor(seed: u64, wx: i64, wz: i64) -> i32 {
    37 + field(seed ^ 162, wx, wz, 57) / 38 + field(seed ^ 165, wx, wz, 14) / 200
}

pub(crate) fn nether_ceiling(seed: u64, wx: i64, wz: i64) -> i32 {
    95 + field(seed ^ 164, wx, wz, 65) / 74
}

pub(crate) fn soul_sand(seed: u64, x: i64, z: i64) -> bool {
    field(seed ^ 154, x, z, 23) > 372
}

pub fn nether_column(seed: u64, pos: ChunkPos) -> Column {
    nether_base(seed, pos, true)
}

// A direct visit to unstructured terrain has no bridge beneath the old
// arrival point. Search dry ground with free headroom below the roof.
pub(crate) fn wilderness_spawn(seed: u64) -> [i32; 3] {
    use crate::Generator::RegionalNetherWilderness;
    for i in 0..64 {
        let h = hash(seed ^ 890, i, 0, 0);
        let pos = ChunkPos {
            x: ((h & 31) as i32) - 16,
            z: (((h >> 8) & 31) as i32) - 16,
        };
        let column = RegionalNetherWilderness.column(seed, pos);
        for z in 1..WIDTH - 1 {
            for x in 1..WIDTH - 1 {
                let (wx, wz) = (pos.x * 16 + x as i32, pos.z * 16 + z as i32);
                let y = nether_floor(seed, wx.into(), wz.into());
                if y >= 32
                    && column.get(x, y as usize, z).is_solid()
                    && column.get(x, y as usize, z) != Block::MagmaBlock
                    && (1..=3).all(|rise| column.get(x, y as usize + rise, z) == Block::Air)
                {
                    return [wx, y + 1, wz];
                }
            }
        }
    }
    // Above the roof is always solid underfoot even if all draws fail.
    [0, 128, 0]
}

fn nether_base(seed: u64, pos: ChunkPos, fortified: bool) -> Column {
    let mut c = Column::empty();
    let x0 = i64::from(pos.x) * 16;
    let z0 = i64::from(pos.z) * 16;
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            let wx = x0 + x as i64;
            let wz = z0 + z as i64;
            let floor = nether_floor(seed, wx, wz);
            let ceiling = nether_ceiling(seed, wx, wz);
            let column = field(seed ^ 249, wx, wz, 32) > 712;
            let mat = if soul_sand(seed, wx, wz) {
                Block::SoulSand
            } else {
                Block::Netherrack
            };
            let ore = hash(seed, wx, 70, wz);
            for y in 0..HEIGHT {
                let b = match y as i32 {
                    0 | 127 => Block::Bedrock,
                    v if v == floor => mat,
                    v if v <= floor || v >= ceiling || column => Block::Netherrack,
                    v if v < 32 => Block::Lava,
                    v if ore % 29 < 3 && v >= ceiling - 2 => Block::Glowstone,
                    _ => continue,
                };
                c.set(x, y, z, b);
            }
            if fortified {
                fortress(&mut c, x, z, wx, wz, seed);
            }
        }
    }
    c.compact();
    c
}

#[test]
fn arrival_platform_towers_and_void() {
    use std::collections::HashMap;
    let mut map = HashMap::new();
    let mut get = |x: i32, y: i32, z: i32| {
        let p = ChunkPos::at(x, z);
        map.entry(p).or_insert_with(|| end_column(25, p)).get(
            x.rem_euclid(16) as usize,
            y as usize,
            z.rem_euclid(16) as usize,
        )
    };
    assert_eq!(get(100, 49, 0), Block::Obsidian);
    assert_eq!(get(100, 50, 0), Block::Air);
    assert_eq!(get(240, 51, 300), Block::Air);
    for [x, y, z, _] in pillars(25) {
        assert_eq!(get(x, y, z), Block::Bedrock);
    }
}

mod wild_growth;
pub use wild_growth::{chorus_tree, huge_mushroom};
