use super::{Block, ChunkPos, Column, Generator, Kind::*, Site, WIDTH};
use crate::{
    World,
    climate::{Biome, SEA_LEVEL, field},
};

pub(super) const GATES: [[i32; 3]; 2] = [[60, 67, 0], [1152, 64, 0]];

/// A return step lands off the trigger. A player can disable either endpoint
/// by breaking its light or blocking the destination.
pub fn gateway_destination(world: &mut World, feet: [f32; 3]) -> Option<[f32; 3]> {
    if !matches!(
        world.generator(),
        Generator::EndIslands | Generator::NaturalEnd | Generator::TallEnd
    ) {
        return None;
    }
    let [x, y, z] = feet.map(|v| v.floor() as i32);
    let i = GATES
        .iter()
        .position(|&[a, b, c]| x == a && z == c && y == b + 1)?;
    let [a, b, c] = GATES[1 - i];
    (world.get(x, y - 1, z) == Block::Glowstone
        && world.get(a, b, c) == Block::Glowstone
        && world.get(a + 1, b, c) == Block::Bedrock
        && world.get(a + 1, b + 1, c) == Block::Air
        && world.get(a + 1, b + 2, c) == Block::Air)
        .then_some([a as f32 + 1.5, b as f32 + 1., c as f32 + 0.5])
}

pub(super) fn islands(seed: u64, pos: ChunkPos, col: &mut Column) {
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            let wx = i64::from(pos.x) * 16 + x as i64;
            let wz = i64::from(pos.z) * 16 + z as i64;
            let d = wx.abs().max(wz.abs());
            if d < 1008 {
                continue;
            }
            let shape = field(seed ^ 32003, wx, wz, 96) + field(seed ^ 32004, wx, wz, 26) / 4;
            // Keep the far gate reachable even when its noise sample is void.
            let [gx, _, gz] = GATES[1];
            let distance = (wx - i64::from(gx)).abs().max((wz - i64::from(gz)).abs());
            let shape = if distance < 32 {
                shape.max(390 - distance as i32 * 20)
            } else {
                shape
            };
            let depth = ((shape + 215) / 32).min((d - 1008).min(22) as i32);
            if depth > 0 {
                let top = 61 + shape.clamp(-200, 500) / 120;
                for y in top - depth..=top {
                    col.set(x, y as usize, z, Block::EndStone);
                }
            }
        }
    }
}

// Grade before clipping a plan into the column. Underground rooms carve
// their own space so a deep start can never clear the hillside overhead.
pub(super) fn prepare(generator: Generator, seed: u64, s: Site, pos: ChunkPos, col: &mut Column) {
    use Block::*;
    let [a, y, c] = s.origin;
    let k = s.kind;
    if matches!(
        k,
        MonsterRoom
            | Mineshaft
            | Stronghold
            | AncientCity
            | TrialChambers
            | Fossil
            | Geode
            | BuriedTreasure
            | Iceberg
            | Shipwreck
    ) || k == RuinedPortal && y < SEA_LEVEL
    {
        return;
    }
    let ocean = matches!(k, OceanMonument | WarmOceanRuins | ColdOceanRuins);
    let r = s.radius();
    let edge = s.terrain_radius();
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            let wx = pos.x * 16 + x as i32;
            let wz = pos.z * 16 + z as i32;
            let d = (wx - a).abs().max((wz - c).abs());
            if d > edge {
                continue;
            }
            let (bottom, top) = (
                col.min_y() + 1,
                col.min_y() + col.occupied_height() as i32 - 1,
            );
            let mut paint = |lo: i32, hi: i32, mat| {
                for h in lo.max(bottom)..=hi.min(col.max_y() - 1) {
                    col.set(x, h as usize, z, mat);
                }
            };
            if k.generator().is_end() {
                paint(y - 4 - (r - d).min(14), y, EndStone);
                paint(y + 1, y + s.profile().top, Air);
            } else if k.generator().is_nether() {
                paint((y - 9).max(1), y, Netherrack);
                if k == NetherFossil {
                    paint(y, y, SoulSand);
                }
                paint(y + 1, y + s.profile().top, Air);
            } else {
                let base = generator.base_surface(seed, wx.into(), wz.into());
                if ocean {
                    paint(
                        base.height.min(y) - 2,
                        y,
                        if k == WarmOceanRuins { Sand } else { Gravel },
                    );
                    paint(y + 1, SEA_LEVEL, Water);
                } else if k == SwampHut {
                    paint(y + 1, top, Air);
                } else {
                    let y = if d > r {
                        if base.height <= SEA_LEVEL || base.height == y {
                            continue;
                        }
                        y + (base.height - y) * (d - r) / (edge - r + 1)
                    } else {
                        y
                    };
                    let (cap, foundation) = match base.biome {
                        Biome::Desert => (Sand, Sandstone),
                        Biome::IcePlains => (Snow, Dirt),
                        _ => (Grass, Dirt),
                    };
                    paint(y + 1, top, Air);
                    paint(base.height.min(y) - 2, y - 1, foundation);
                    paint(y, y, cap);
                }
            }
        }
    }
}
