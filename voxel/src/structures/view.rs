//! Isolate a reproducible, naturally accepted start for inspection.
use super::{Block, ChunkPos, Column, Kind, Kind::*, WIDTH, brush, plan};

pub(super) const SEED: u64 = 3905553;

pub struct Preview {
    pub seed: u64,
    pub origin: [i32; 3],
    pub radius: i32,
    /// Block and camera positions are relative to origin, in world orientation.
    pub blocks: Vec<([i32; 3], Block)>,
    pub focus: [i32; 3],
    pub interior: [i32; 3],
}

pub fn preview(kind: Kind) -> Preview {
    // Show constructed water features while keeping flooded rooms readable.
    let show_water = kind.village() || matches!(kind, DesertWell | AncientCity);
    let site = plan::example(kind);
    let [a, y, c] = site.origin;
    let p = kind.profile();
    let r = p.radius;
    let mut result = Preview {
        seed: SEED,
        origin: site.origin,
        radius: r,
        blocks: Vec::new(),
        interior: [0, 1, 0],
        focus: [0, 0, 0],
    };
    // Unlike a terrain start, the exit is an event. Show the same post-fight
    // plan before its placement is adjusted for the player's island edits.
    if kind == EndFountain {
        crate::realms::fountain([0; 3], |x, y, z, b| result.blocks.push(([x, y, z], b)));
        result.focus = [0, 4, 0];
        return result;
    }
    for cz in (c - r).div_euclid(16)..=(c + r).div_euclid(16) {
        for cx in (a - r).div_euclid(16)..=(a + r).div_euclid(16) {
            let pos = ChunkPos { x: cx, z: cz };
            let col = if matches!(kind, Wharf | Hall | EndPlatform | EndSpike) {
                result.focus = match kind {
                    Wharf => [0, 1, 0],
                    Hall => [2, 1, 0],
                    EndSpike => [0, crate::realms::pillars(SEED)[0][1] - y, 0],
                    _ => [0; 3],
                };
                kind.generator().column(SEED, pos)
            } else {
                let mut col = Column::empty();
                (result.interior, result.focus) = brush::draw(SEED, site, pos, &mut col);
                col
            };
            for z in 0..WIDTH {
                for x in 0..WIDTH {
                    let wx = cx * 16 + x as i32;
                    let wz = cz * 16 + z as i32;
                    let dx = wx - a;
                    let dz = wz - c;
                    if dx.abs().max(dz.abs()) > r
                        || kind == Wharf && (!(21..=32).contains(&wx) || !(-8..=5).contains(&wz))
                        || kind == Hall && (!(65..=78).contains(&wx) || wz.abs() > 6)
                    {
                        continue;
                    }
                    for dy in p.bottom..=p.top {
                        let b = col.get(x, (y + dy) as usize, z);
                        if b != Block::Air
                            && (show_water || b != Block::Water)
                            && !(kind == EndSpike && b == Block::EndStone)
                        {
                            result.blocks.push(([dx, dy, dz], b));
                        }
                    }
                }
            }
        }
    }
    result
}
