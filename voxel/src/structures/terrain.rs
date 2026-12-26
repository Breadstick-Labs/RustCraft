use super::{Block, ChunkPos, Column, Generator, Kind::*, Site, WIDTH};
use crate::{
    World,
    climate::{Biome, SEA_LEVEL, field},
};

pub(super) const GATES: [[i32; 3]; 2] = [[60, 67, 0], [1152, 64, 0]];

/// Only the new End converts the two existing landing pads after the
/// dragon fight. Historical worlds retain their glowstone-only trigger.
pub fn uses_gateway_blocks(generator: Generator) -> bool {
    generator.has_furnished_end()
}

/// Trigger cells directly above the two generated pads.
pub fn gateway_cells() -> [[i32; 3]; 2] {
    GATES.map(|[x, y, z]| [x, y + 1, z])
}

/// Both endpoints are checked before either is written. Never restore a
/// missing floor or overwrite a player edit, even in an unloaded column.
pub fn gateway_sites(w: &mut World) -> Option<[[i32; 3]; 2]> {
    if !uses_gateway_blocks(w.generator()) {
        return None;
    }
    let sites = gateway_cells();
    for [x, y, z] in sites {
        if w.edited_block([x, y, z]).is_some()
            || w.edited_block([x, y - 1, z]).is_some()
            || w.get(x, y - 1, z) != Block::Glowstone
            || w.get(x, y, z) != Block::Air
            || w.get(x, y + 1, z) != Block::Air
        {
            return None;
        }
    }
    Some(sites)
}

pub fn gateway_index([x, y, z]: [i32; 3]) -> Option<usize> {
    gateway_cells().iter().position(|&p| p == [x, y, z])
}

/// Keep the original eastward route. Later victories choose the remaining
/// nineteen points on a radius-96 ring in a seed-stable order. Use integer
/// sites so a saved route cannot move with platform trigonometry.
pub fn gateway_pair(seed: u64, victory: u8) -> Option<[[i32; 3]; 2]> {
    if victory == 1 {
        return Some(gateway_cells());
    }
    if !(2..=20).contains(&victory) {
        return None;
    }
    let mut ring = [
        (91, 29),
        (77, 56),
        (56, 77),
        (29, 91),
        (-1, 96),
        (-30, 91),
        (-57, 77),
        (-78, 56),
        (-92, 29),
        (-96, -1),
        (-92, -30),
        (-78, -57),
        (-57, -78),
        (-30, -92),
        (0, -96),
        (29, -92),
        (56, -78),
        (77, -57),
        (91, -30),
    ];
    for i in (1..ring.len()).rev() {
        let draw = crate::climate::hash(seed, i as i64, 75, 96);
        ring.swap(i, (draw % (i as u64 + 1)) as usize);
    }
    let (x, z) = ring[usize::from(victory - 2)];
    // The local islands begin at a square boundary. Search along the ray
    // without loading columns. A void ray still gets a safe landing pad.
    let far = (1024..=2048)
        .step_by(16)
        .find_map(|r| {
            let (a, b) = (x * r / 96, z * r / 96);
            let (top, depth) = island(seed, i64::from(a), i64::from(b))?;
            (depth >= 6).then_some([a, top + 10, b])
        })
        .unwrap_or([x * 21, 75, z * 21]);
    Some([[x, 75, z], far])
}

/// A return step lands off the trigger. A player can disable either endpoint
/// by breaking its light or blocking the destination.
pub fn gateway_destination(world: &mut World, feet: [f32; 3]) -> Option<[f32; 3]> {
    gateway_destination_for(world, feet, gateway_cells())
}

pub fn gateway_destination_for(
    world: &mut World,
    feet: [f32; 3],
    pair: [[i32; 3]; 2],
) -> Option<[f32; 3]> {
    if !uses_gateway_blocks(world.generator())
        && (pair != gateway_cells()
            || !matches!(
                world.generator(),
                Generator::EndIslands | Generator::NaturalEnd | Generator::TallEnd
            ))
    {
        return None;
    }
    let [x, y, z] = feet.map(|v| v.floor() as i32);
    let i = pair.iter().position(|&p| p == [x, y, z])?;
    let [a, h, c] = pair[1 - i];
    let b = h - 1;
    if uses_gateway_blocks(world.generator())
        && (world.get(x, y, z) != Block::EndGateway || world.get(a, b + 1, c) != Block::EndGateway)
    {
        return None;
    }
    (world.get(x, y - 1, z) == Block::Glowstone
        && world.get(a, b, c) == Block::Glowstone
        && world.get(a + 1, b, c) == Block::Bedrock
        && world.get(a + 1, b + 1, c) == Block::Air
        && world.get(a + 1, b + 2, c) == Block::Air)
        .then_some([a as f32 + 1.5, b as f32 + 1., c as f32 + 0.5])
}

pub(crate) fn island(seed: u64, wx: i64, wz: i64) -> Option<(i32, i32)> {
    let d = wx.abs().max(wz.abs());
    if d < 1008 {
        return None;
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
    let top = 61 + shape.clamp(-200, 500) / 120;
    (depth > 0).then_some((top, depth))
}

pub(super) fn islands(seed: u64, pos: ChunkPos, col: &mut Column) {
    let x0 = i64::from(pos.x) * WIDTH as i64;
    let z0 = i64::from(pos.z) * WIDTH as i64;
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            if let Some((top, depth)) = island(seed, x0 + x as i64, z0 + z as i64) {
                for y in top - depth..=top {
                    col.set(x, y as usize, z, Block::EndStone);
                }
            }
        }
    }
}

/// Use the same anchor and structure exclusion for every column touched
/// by a fork. Branches extend by at most one cell at each of four levels.
pub(super) fn chorus(g: Generator, seed: u64, pos: ChunkPos, col: &mut Column) {
    const R: i64 = 4;
    const STEP: i64 = 14;
    let x0 = i64::from(pos.x) * WIDTH as i64;
    let z0 = i64::from(pos.z) * WIDTH as i64;
    if x0.abs().max(z0.abs()) + WIDTH as i64 + R < 1008 {
        return;
    }
    let sites = super::sites_near(g, seed, pos, 2 * R as i32);
    for gz in (z0 - R).div_euclid(STEP)..=(z0 + WIDTH as i64 - 1 + R).div_euclid(STEP) {
        for gx in (x0 - R).div_euclid(STEP)..=(x0 + WIDTH as i64 - 1 + R).div_euclid(STEP) {
            let bits = crate::climate::hash(seed ^ 0xc406, gx, 0, gz);
            // Leave at least one air cell between adjacent crowns.
            let x = gx * STEP + 4 + (bits % 5) as i64;
            let z = gz * STEP + 4 + ((bits >> 8) % 5) as i64;
            let Some((top, depth)) = island(seed, x, z) else {
                continue;
            };
            if depth < 6
                || sites.iter().any(|s| {
                    let [u, _, v] = s.origin;
                    (x - i64::from(u)).abs().max((z - i64::from(v)).abs())
                        <= i64::from(s.terrain_radius()) + R
                })
            {
                continue;
            }
            for ([dx, dy, dz], block) in crate::realms::chorus_tree(bits) {
                let lx = (x + i64::from(dx) - x0) as usize;
                let lz = (z + i64::from(dz) - z0) as usize;
                let y = (top + 1 + dy) as usize;
                if lx < WIDTH && lz < WIDTH && col.get(lx, y, lz) == Block::Air {
                    col.set(lx, y, lz, block);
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
    let submerged = s.submerged_portal(seed);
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
    ) || k == RuinedPortal && y < SEA_LEVEL && !submerged
    {
        return;
    }
    let ocean = submerged || matches!(k, OceanMonument | WarmOceanRuins | ColdOceanRuins);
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
                    // Keep existing ice caps intact where the new frame
                    // ends well below the surface.
                    let ceiling = if submerged {
                        y + s.profile().top
                    } else {
                        SEA_LEVEL
                    };
                    paint(y + 1, ceiling, Water);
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
