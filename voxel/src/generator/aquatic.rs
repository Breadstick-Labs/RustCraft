//! After landmark reservations and bubble currents, before edits.
use crate::{
    Block::{self, *},
    ChunkPos, Column, Generator, WIDTH,
    climate::{Biome, Habitat, SEA_LEVEL, field, hash, watershed},
};

const SIDE: i64 = WIDTH as i64;

fn protected(g: Generator, x: i64, z: i64) -> bool {
    x.abs().max(z.abs()) <= g.spawn_reserve()
        || !g.has_watersheds() && crate::millwater::reshapes(x, z)
}

pub(super) fn place(g: Generator, seed: u64, pos: ChunkPos, col: &mut Column) {
    let (cx, cz) = (i64::from(pos.x), i64::from(pos.z));
    let (x0, z0) = (cx * SIDE, cz * SIDE);
    beds(g, seed, pos, col, g.min_y());
    // Probe a bounded sample of the galleries and upper tunnels. At a seam
    // use only supports from this column, never a cached or edited neighbor.
    for attempt in 0..32 {
        let bits = hash(seed ^ 0x1c4e, cx, attempt, cz);
        let x = bits as usize % WIDTH;
        let z = (bits >> 8) as usize % WIDTH;
        let y = ((bits >> 16) % 110) as i32 - 53;
        lichen(g, seed, col, [x0 + x as i64, z0 + z as i64], y, bits);
    }
}

/// Underground landmarks reserve the rooms and caves around them.
/// A bed above their roof can still support its normal stand of kelp.
pub(super) fn beds(g: Generator, seed: u64, pos: ChunkPos, col: &mut Column, roof: i32) {
    let (cx, cz) = (i64::from(pos.x), i64::from(pos.z));
    let (x0, z0) = (cx * SIDE, cz * SIDE);
    // A stand can spill across an edge or corner. Replay nearby centers but
    // validate every stalk against its own biome and uninterrupted water.
    for az in cz - 1..=cz + 1 {
        for ax in cx - 1..=cx + 1 {
            let patch = hash(seed ^ 0x6b65_6c70, ax, 0, az);
            if !patch.is_multiple_of(if g.has_watersheds() { 6 } else { 18 }) {
                continue;
            }
            let mx = ax * SIDE + ((patch >> 16) % 16) as i64;
            let mz = az * SIDE + ((patch >> 32) % 16) as i64;
            stand(g, seed, col, [x0, z0], [mx, mz], roof);
        }
    }

    if g.has_watersheds() {
        shallows(seed, col, x0, z0, g.spawn_reserve(), roof);
    }
}
fn stand(
    g: Generator,
    seed: u64,
    col: &mut Column,
    [x0, z0]: [i64; 2],
    [mx, mz]: [i64; 2],
    roof: i32,
) {
    for wz in z0.max(mz - 3)..=(z0 + SIDE - 1).min(mz + 3) {
        for wx in x0.max(mx - 3)..=(x0 + SIDE - 1).min(mx + 3) {
            let draw = hash(seed ^ 0x73ea, wx, 0, wz);
            if (wx - mx).pow(2) + (wz - mz).pow(2) > 10
                || !draw.is_multiple_of(3)
                || protected(g, wx, wz)
            {
                continue;
            }
            let x = (wx - x0) as usize;
            let z = (wz - z0) as usize;
            if col.get_signed(x, SEA_LEVEL, z) != Water {
                continue;
            }
            if g.has_watersheds() {
                let region = watershed(seed, wx, wz);
                let bed = region.surface.height;
                if bed > roof
                    && region.surface.biome == Biome::Ocean
                    && !matches!(
                        region.habitat,
                        Habitat::FrozenOcean | Habitat::DeepFrozenOcean
                    )
                    && matches!(col.get_signed(x, bed, z), Sand | Gravel)
                {
                    kelp(col, x, z, bed, draw);
                }
            } else {
                let bed = g.base_surface(seed, wx, wz);
                if bed.biome == Biome::Ocean && col.get_signed(x, bed.height, z) == Sand {
                    kelp(col, x, z, bed.height, draw);
                }
            }
        }
    }
}

// Plant around finished reefs, kelp and bubble currents. Scattered single
// blades give way to taller beds in sheltered, deeper water. The tide line
// stays clear for swimming in rivers and for lilies in the marshes.
fn shallows(seed: u64, col: &mut Column, x0: i64, z0: i64, reserve: i64, roof: i32) {
    use Habitat::*;
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            let cover = col.get_signed(x, SEA_LEVEL, z);
            let lily = col.get_signed(x, SEA_LEVEL + 1, z) == LilyPad;
            // A neighboring mangrove can replace the water under a pad.
            if lily && !cover.is_water_source() && cover != Ice {
                col.set_signed(x, SEA_LEVEL + 1, z, Air);
            }
            if cover != Water {
                continue;
            }
            let (wx, wz) = (x0 + x as i64, z0 + z as i64);
            let draw = hash(seed ^ 0x516a, wx, 0, wz);
            if draw % 16 >= 5 || wx.abs().max(wz.abs()) <= reserve {
                continue;
            }
            let region = watershed(seed, wx, wz);
            let bed = region.surface.height;
            if bed <= roof {
                continue;
            }
            let (threshold, tall) = match region.habitat {
                WarmOcean | LukewarmOcean => (-250, 4),
                DeepLukewarmOcean => (-250, 8),
                Ocean | River => (70, 4),
                DeepOcean => (70, 8),
                ColdOcean => (270, 4),
                DeepColdOcean => (170, 8),
                Swamp | MangroveSwamp => (-120, 2),
                _ => continue,
            };
            if !matches!(col.get_signed(x, bed, z), Sand | Gravel | Dirt | Mud | Clay)
                || col.get_signed(x, bed + 1, z) != Water
                || lily && bed + 1 == SEA_LEVEL
            {
                continue;
            }
            let depth = SEA_LEVEL - bed;
            let plant = if region.habitat == WarmOcean && (draw >> 12).is_multiple_of(48) {
                Block::sea_pickle(1 + ((draw >> 24) % 4) as u8, true)
            } else if field(seed ^ 0x97bd, wx, wz, 9) < threshold {
                continue;
            } else if depth >= 3
                && (draw >> 16) % 10 < tall
                && col.get_signed(x, bed + 2, z) == Water
            {
                col.set_signed(x, bed + 2, z, TallSeagrassUpper);
                TallSeagrass
            } else {
                Seagrass
            };
            col.set_signed(x, bed + 1, z, plant);
        }
    }
}

fn kelp(col: &mut Column, x: usize, z: usize, bed: i32, draw: u64) {
    // Leave water over the tip for further growth. Check the whole stalk
    // before writing even its first segment, including at a bubble current.
    let height = (2 + ((draw >> 16) % 9) as i32).min(SEA_LEVEL - 1 - bed);
    if height < 2 || !(1..=height + 1).all(|dy| col.get_signed(x, bed + dy, z) == Water) {
        return;
    }
    for dy in 1..height {
        col.set_signed(x, bed + dy, z, KelpPlant);
    }
    let age = height as u8 - 1 + ((draw >> 32) % 16) as u8;
    col.set_signed(x, bed + height, z, Block::kelp(age));
}

fn lichen(g: Generator, seed: u64, col: &mut Column, [wx, wz]: [i64; 2], y: i32, bits: u64) {
    let (x, z) = (wx.rem_euclid(SIDE) as usize, wz.rem_euclid(SIDE) as usize);
    let old = col.get_signed(x, y, z);
    if !matches!(old, Air | Water) || protected(g, wx, wz) {
        return;
    }
    // The first mask bit attaches to the floor. Natural patches hang from
    // ceilings or walls. Out-of-column reads yield air and cannot support one.
    for i in 0..5 {
        let face = 1 + ((bits >> 40) as usize + i) % 5;
        let [dx, dy, dz] = Block::LICHEN_FACES[face];
        let base = col.get_signed((x as i32 + dx) as usize, y + dy, (z as i32 + dz) as usize);
        if matches!(
            base,
            Stone | Deepslate | Tuff | Granite | Diorite | Andesite | Calcite | DripstoneBlock
        ) {
            if y + 4 < g.base_surface(seed, wx, wz).height {
                col.set_signed(x, y, z, Block::lichen(1 << face, old == Water));
            }
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shallows_preserve_existing_currents_and_living_beds() {
        let seed = 3905553;
        let (wx, wz) = (-1697i64, 397i64);
        let bed = watershed(seed, wx, wz).surface.height;
        let mut col = Column::empty_for(Generator::Watersheds);
        col.set_signed(0, bed, 0, Gravel);
        for y in bed + 1..=SEA_LEVEL {
            col.set_signed(0, y, 0, Water);
        }
        for obstacle in [
            BubbleColumn,
            WaterFlow7,
            WetHornCoral,
            KelpPlant,
            WetSeaPickle,
        ] {
            col.set_signed(0, bed + 1, 0, obstacle);
            shallows(seed, &mut col, wx, wz, 0, -64);
            assert_eq!(col.get_signed(0, bed + 1, 0), obstacle);
            assert_eq!(col.get_signed(0, bed + 2, 0), Water);
        }
        col.set_signed(0, bed + 1, 0, Water);
        shallows(seed, &mut col, wx, wz, 0, bed);
        assert_eq!(col.get_signed(0, bed + 1, 0), Water);
        shallows(seed, &mut col, wx, wz, wx.abs(), -64);
        assert_eq!(col.get_signed(0, bed + 1, 0), Water);
        shallows(seed, &mut col, wx, wz, 0, -64);
        assert_eq!(col.get_signed(0, bed + 1, 0), TallSeagrass);
        assert_eq!(col.get_signed(0, bed + 2, 0), TallSeagrassUpper);
    }

    #[test]
    fn reserved_columns_skip_otherwise_viable_cave_patches() {
        let pos = ChunkPos::at(-105, -109);
        assert!(!crate::structures::sites_in(Generator::Trials, 64, pos).is_empty());
        let mut col = Generator::Trials.column(64, pos);
        assert_eq!(col.get(7, 25, 3), Air);
        // The geode reservation is what prevents this exact draw.
        place(Generator::Trials, 64, pos, &mut col);
        assert_eq!(col.get(7, 25, 3), GlowLichen4);
    }

    #[test]
    fn kelp_excludes_warm_oceans_and_never_splits_a_stalk_around_an_obstruction() {
        let mut w = crate::World::with_generator(64, Generator::Trials);
        assert_eq!(w.surface(-469, -480).biome, Biome::WarmOcean);
        assert_eq!(w.get(-469, 58, -480), Sand);
        for y in 59..=62 {
            assert_eq!(w.get(-469, y, -480), Water);
        }

        let pos = ChunkPos::at(367, 11);
        let original = Generator::CopperVeins.column(64, pos);
        for mid in [BubbleColumn, WaterFlow7, WetSeaPickle, Stone] {
            let mut col = original.clone();
            col.set(15, 60, 11, mid);
            place(Generator::Trials, 64, pos, &mut col);
            assert_eq!(col.get(15, 59, 11), Water);
            assert_eq!(col.get(15, 60, 11), mid);
            assert_eq!(col.get(15, 61, 11), Water);
        }
    }
}
