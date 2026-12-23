//! After landmark reservations and bubble currents, before edits.
use crate::{
    Block::{self, *},
    ChunkPos, Column, Generator, WIDTH,
    climate::{Biome, SEA_LEVEL, hash},
};

const SIDE: i64 = WIDTH as i64;

fn protected(g: Generator, x: i64, z: i64) -> bool {
    x.abs().max(z.abs()) <= g.spawn_reserve()
        || !g.has_watersheds() && crate::millwater::reshapes(x, z)
}

pub(super) fn place(g: Generator, seed: u64, pos: ChunkPos, col: &mut Column) {
    let (cx, cz) = (i64::from(pos.x), i64::from(pos.z));
    let (x0, z0) = (cx * SIDE, cz * SIDE);
    // A stand can spill across an edge or corner. Replay nearby centers but
    // validate every stalk against its own biome and uninterrupted water.
    for az in cz - 1..=cz + 1 {
        for ax in cx - 1..=cx + 1 {
            let patch = hash(seed ^ 0x6b65_6c70, ax, 0, az);
            if !patch.is_multiple_of(18) {
                continue;
            }
            let mx = ax * SIDE + ((patch >> 16) % 16) as i64;
            let mz = az * SIDE + ((patch >> 32) % 16) as i64;
            stand(g, seed, col, [x0, z0], [mx, mz]);
        }
    }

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

fn stand(g: Generator, seed: u64, col: &mut Column, [x0, z0]: [i64; 2], [mx, mz]: [i64; 2]) {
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
            let bed = g.base_surface(seed, wx, wz);
            if bed.biome == Biome::Ocean && col.get_signed(x, bed.height, z) == Sand {
                kelp(col, x, z, bed.height, draw);
            }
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
