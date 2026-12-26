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
    isolated(plan::example(kind))
}

pub(super) fn isolated(site: super::Site) -> Preview {
    preview_at(SEED, site)
}

/// Build a preview of a real start from `sites_in`. Keep the terrain profile,
/// rotation, materials and seed used by that save, including historical ones.
pub fn preview_at(seed: u64, site: super::Site) -> Preview {
    let kind = site.kind;
    // Show constructed water features while keeping flooded rooms readable.
    let show_water = kind.village() || matches!(kind, DesertWell | AncientCity);
    let [a, y, c] = site.origin;
    let p = site.profile();
    let r = p.radius;
    let mut result = Preview {
        seed,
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
            let col = if matches!(kind, EndPlatform | EndSpike) {
                result.focus = match kind {
                    EndSpike => [
                        0,
                        crate::realms::pillars(seed)
                            .into_iter()
                            .find(|p| p[0] == a && p[2] == c)
                            .map_or(0, |p| p[1] - y),
                        0,
                    ],
                    _ => [0; 3],
                };
                site.generator.column(seed, pos)
            } else {
                let mut col = Column::empty_for(site.generator);
                (result.interior, result.focus) = brush::draw(seed, site, pos, &mut col);
                // Resolve submerged fittings before hiding room water in the preview.
                if site.generator.has_copper_veins() {
                    col.configure_currents(seed, pos, false);
                }
                col
            };
            for z in 0..WIDTH {
                for x in 0..WIDTH {
                    let wx = cx * 16 + x as i32;
                    let wz = cz * 16 + z as i32;
                    let dx = wx - a;
                    let dz = wz - c;
                    if dx.abs().max(dz.abs()) > r {
                        continue;
                    }
                    for dy in p.bottom..=p.top {
                        let b = col.get_signed(x, y + dy, z);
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

impl super::Site {
    /// Recover the original village or camp container from one stamped column.
    /// A blast can request its inventory after the block is already gone.
    pub fn original_container(self, seed: u64, [x, y, z]: [i32; 3]) -> Option<Block> {
        if !(self.kind.village() || self.kind == AbandonedCamp)
            || x.abs_diff(self.origin[0]).max(z.abs_diff(self.origin[2])) > self.radius() as u32
        {
            return None;
        }
        let mut column = Column::empty_for(self.generator);
        brush::draw(seed, self, ChunkPos::at(x, z), &mut column);
        let local = |n: i32| n.rem_euclid(WIDTH as i32) as usize;
        let block = column.get_signed(local(x), y, local(z));
        (block.is_barrel() || block.is_chest()).then_some(block)
    }

    /// The abandoned variant uses the same house tables as the occupied
    /// settlement. Only the savanna workshop adds a non-house chest.
    pub fn house_biome(self, seed: u64, p: [i32; 3]) -> Option<crate::climate::Biome> {
        if !self.kind.village() || !self.original_container(seed, p)?.is_chest() {
            return None;
        }
        if self.kind == SavannaVillage {
            let offset = super::Brush::turn_point([-17, 1, -10], self.variant);
            if p == std::array::from_fn(|i| self.origin[i] + offset[i]) {
                return None;
            }
        }
        let [x, _, z] = self.origin;
        Some(self.generator.base_surface(seed, x.into(), z.into()).biome)
    }
}
