//! Shape cave strata and exposed faces without replacing ores or draining aquifers.
//! Trials retain their original lower sulfur and cinnabar pass.
use super::{Block, Column, Generator, WIDTH, field, galleries, hash, lower_tunnel, sulfur_cave};
use crate::climate::{Habitat, Surface, cave_patch, watershed};
mod frozen;
mod pillars;
use Block::{Cinnabar, Deepslate, Stone, Sulfur};

// A signed 3-D gradient lattice in world space. Sample block centers so
// lattice corners do not force the same material at regular intervals.
fn octave(seed: u64, x: i64, y: i64, z: i64, scale: i64) -> f64 {
    let [i, j, k] = [x, y, z].map(|v| v.div_euclid(scale));
    let [a, b, c] = [x, y, z].map(|v| (v.rem_euclid(scale) as f64 + 0.5) / scale as f64);
    let gradient = |dx, dy, dz| {
        let bits = hash(seed, i + dx, j + dy, k + dz);
        let (x, y, z) = (a - dx as f64, b - dy as f64, c - dz as f64);
        let (u, v) = match (bits >> 2) % 3 {
            0 => (x, y),
            1 => (x, z),
            _ => (y, z),
        };
        (if bits & 1 == 0 { u } else { -u }) + if bits & 2 == 0 { v } else { -v }
    };
    let blend =
        |lo: f64, hi: f64, t: f64| lo + (hi - lo) * (t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
    let row = |y, z| blend(gradient(0, y, z), gradient(1, y, z), a);
    let plane = |z| blend(row(0, z), row(1, z), b);
    blend(plane(0), plane(1), c)
}

fn gradient(seed: u64, x: i64, y: i32, z: i64) -> f64 {
    // Octaves -5, -4, -3 with modifiers [1, 0, 1]. Frequency doubles
    // and amplitude halves per octave, including the skipped middle one.
    let coarse = octave(seed ^ 0x6369_6e6e, x, y.into(), z, 32);
    let fine = octave(seed ^ 0x7375_6c66, x, y.into(), z, 8);
    1.181_750_783_395_565_4 * (coarse + 0.25 * fine)
}

fn rock(n: f64) -> Option<Block> {
    // Ordered, inclusive intervals with single-precision endpoints.
    let [lo, mid, hi] = [-0.4_f32, -0.1, 0.4].map(f64::from);
    if (lo..=mid).contains(&n) {
        Some(Cinnabar)
    } else if (0.0..=hi).contains(&n) {
        Some(Sulfur)
    } else if n >= hi {
        Some(Cinnabar)
    } else {
        None
    }
}

// Mining into a sulfur cave should reveal the same bands as its walls.
// Leave other deposits intact, including the ore bodies laid down earlier.
// The full stratum samples interior rock too. Dampen extremes to keep
// broad sulfur beds between cinnabar bands instead of speckling the wall.
const STRATUM_SCALE: f64 = 2.0 / 3.0;

fn sulfur_strata(
    column: &mut Column,
    [x, z]: [usize; 2],
    [wx, wz]: [i64; 2],
    seed: u64,
    band: std::ops::Range<i32>,
) {
    for y in band {
        if matches!(column.get_signed(x, y, z), Stone | Deepslate)
            && let Some(material) = rock(gradient(seed, wx, y, wz) * STRATUM_SCALE)
        {
            column.set_signed(x, y, z, material);
        }
    }
}

// One bit per open height, leaving room for both floor and ceiling. Replay
// the ground rules even across a seam. Out-of-column reads would return air.
const BOTTOM: i32 = -54;
const HIGH: i32 = BOTTOM + 126;
type Band = [[u128; WIDTH + 2]; WIDTH + 2];

#[derive(Default)]
pub(super) struct Openings {
    low: Band,
    high: Band,
}

impl Openings {
    // Each band carries an adjacent row, including at the shared seam.
    fn dry_band(&self, y: i32) -> Option<(&Band, u128)> {
        if (BOTTOM..=HIGH).contains(&y) {
            Some((&self.low, 1u128 << (y - BOTTOM)))
        } else if (HIGH + 1..HIGH + 127).contains(&y) {
            Some((&self.high, 1u128 << (y - HIGH)))
        } else {
            None
        }
    }

    pub(super) fn cavity(&self, x: usize, y: i32, z: usize) -> bool {
        self.dry_band(y)
            .is_some_and(|(mask, bit)| mask[z + 1][x + 1] & bit != 0)
    }

    /// Water and lava do not count towards air exposure.
    pub(super) fn on_wall(&self, x: usize, y: i32, z: usize) -> bool {
        self.dry_band(y)
            .is_some_and(|(mask, bit)| faces(mask, x, z) & bit != 0)
    }

    pub(super) fn record(&mut self, x: usize, z: usize, ray: &super::Caverns) {
        self.low[z][x] = ray.openings();
        self.high[z][x] = ray.high_openings();
    }

    pub(super) fn border(&mut self, seed: u64, [x0, z0]: [i64; 2]) {
        for z in 0..WIDTH + 2 {
            for x in 0..WIDTH + 2 {
                if (1..=WIDTH).contains(&x) && (1..=WIDTH).contains(&z) {
                    continue;
                }
                let (wx, wz) = (x0 + x as i64 - 1, z0 + z as i64 - 1);
                self.record(
                    x,
                    z,
                    &super::Caverns::sample(seed, wx, wz, &watershed(seed, wx, wz)),
                );
            }
        }
    }

    /// Look for the first complete dry chamber above the deep gardens.
    /// Ignore entrances from below Y3. A chamber crossing Y73 continues
    /// into the second mask without gaining an artificial ceiling.
    pub(super) fn garden(
        &self,
        x: usize,
        z: usize,
        mut eligible: impl FnMut([i32; 2]) -> bool,
    ) -> Option<[i32; 2]> {
        let low = self.low[z + 1][x + 1];
        let high = self.high[z + 1][x + 1];
        for (mask, base, skip) in [(low, BOTTOM, 3 - BOTTOM), (high, HIGH, 2)] {
            let mut starts = mask & !(mask << 1) & (u128::MAX << skip);
            while starts != 0 {
                let offset = starts.trailing_zeros();
                starts &= starts - 1;
                let first = base + offset as i32;
                let mut roof = first + (mask >> offset).trailing_ones() as i32;
                if base == BOTTOM && roof == HIGH + 2 {
                    roof += (high >> 2).trailing_ones() as i32;
                }
                let span = [first - 1, roof];
                if roof - first >= 7 && eligible(span) {
                    return Some(span);
                }
            }
        }
        None
    }
}

fn faces(openings: &Band, x: usize, z: usize) -> u128 {
    let here = openings[z + 1][x + 1];
    let sides =
        openings[z][x + 1] | openings[z + 2][x + 1] | openings[z + 1][x] | openings[z + 1][x + 2];
    (sides | (here << 1) | (here >> 1)) & !here
}

fn air(seed: u64, x: i64, z: i64) -> u128 {
    let cave = field(seed ^ 110, x, z, 39).abs();
    let tunnel = 19 + field(seed ^ 113, x, z, 71) / 49;
    let deep = galleries(seed, x, z, cave, tunnel);
    let mut open = 0;
    // Y <= -54 is lava. Lower tunnels top out at 19 + 1023 / 49 + 3.
    for y in BOTTOM + 1..=42 {
        let carved = deep(y) || y > 4 && lower_tunnel(cave, tunnel, y);
        if carved {
            open |= 1_u128 << (y - BOTTOM);
        }
    }
    open
}

// Set up the buried bands before ores are attempted. Exposed moss,
// dripstone and hanging decorations are applied to the remaining faces.
pub(super) fn strata(g: Generator, seed: u64, [x0, z0]: [i64; 2], column: &mut Column) {
    for z in 0..WIDTH {
        for x in 0..WIDTH {
            let (wx, wz) = (x0 + x as i64, z0 + z as i64);
            let r = watershed(seed, wx, wz);
            let [_, band] = r.cave_layers();
            if !band.is_empty() {
                match r.at(band.start) {
                    Habitat::IceCaves => {
                        frozen::place(seed, column, [x, z], [wx, wz], band, g.spawn_reserve())
                    }
                    Habitat::SulfurCaves => sulfur_strata(column, [x, z], [wx, wz], seed, band),
                    _ => {}
                }
            }
        }
    }
}

pub(super) fn place(
    g: Generator,
    seed: u64,
    [x0, z0]: [i64; 2],
    column: &mut Column,
    surfaces: &[[Surface; WIDTH]; WIDTH],
    openings: &mut Openings,
) {
    use std::array::from_fn;
    let selected: [[bool; WIDTH]; WIDTH] = from_fn(|z| {
        from_fn(|x| {
            let (wx, wz) = (x0 + x as i64, z0 + z as i64);
            g.has_watersheds()
                || wx.abs().max(wz.abs()) > Generator::Trials.spawn_reserve()
                    && !crate::millwater::reshapes(wx, wz)
                    && sulfur_cave(seed, wx, wz)
        })
    });
    if !selected.iter().flatten().any(|&yes| yes) {
        return;
    }

    if !g.has_watersheds() {
        openings.low = from_fn(|z| from_fn(|x| air(seed, x0 + x as i64 - 1, z0 + z as i64 - 1)));
    }
    for (z, row) in selected.iter().enumerate() {
        for (x, &eligible) in row.iter().enumerate() {
            if !eligible {
                continue;
            }
            let (wx, wz) = (x0 + x as i64, z0 + z as i64);
            // Leave the top bit of the lower mask and bottom bit of
            // the upper mask for the adjacent face test only.
            let low = faces(&openings.low, x, z) & (u128::MAX >> 1);
            let high = faces(&openings.high, x, z) & !1;
            let region = g.has_watersheds().then(|| watershed(seed, wx, wz));
            let mut patch = None;
            for (mut faces, base) in [(low, BOTTOM), (high, HIGH)] {
                while faces != 0 {
                    let y = base + faces.trailing_zeros() as i32;
                    faces &= faces - 1;
                    if y + 4 <= surfaces[z][x].height
                        && matches!(column.get_signed(x, y, z), Stone | Deepslate)
                    {
                        let material = match region.as_ref().map(|r| r.at(y)) {
                            None => rock(gradient(seed, wx, y, wz)),
                            Some(Habitat::LushCaves) => Some(Block::MossBlock),
                            Some(Habitat::DripstoneCaves) => {
                                // Even high cave tips need a patch score >= -35.
                                // Leave the drier faces as underlying stone.
                                let p = *patch.get_or_insert_with(|| cave_patch(seed, wx, wz));
                                (p >= pillars::EDGE).then_some(Block::DripstoneBlock)
                            }
                            Some(Habitat::DeepDark) if gradient(seed, wx, y, wz) > -0.12 => {
                                Some(Block::Sculk)
                            }
                            _ => None,
                        };
                        if let Some(material) = material {
                            column.set_signed(x, y, z, material);
                        }
                    }
                }
            }
            if let Some(p) = patch
                && p >= pillars::EDGE
                && let Some(region) = region
                && wx.abs().max(wz.abs()) > g.spawn_reserve()
            {
                let [_, band] = region.cave_layers();
                pillars::place(
                    seed,
                    column,
                    [x, z],
                    [wx, wz],
                    band,
                    p,
                    Block::DripstoneBlock,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Block::Air, ChunkPos, World};

    #[test]
    fn ore_exposure_reads_dry_air_across_both_vertical_and_horizontal_edges() {
        for y in [-53, 0, HIGH, HIGH + 1, HIGH + 2, 130] {
            for [dx, dy, dz] in [
                [1, 0, 0],
                [-1, 0, 0],
                [0, 1, 0],
                [0, -1, 0],
                [0, 0, 1],
                [0, 0, -1],
            ] {
                let mut openings = Openings::default();
                let (x, z) = (if dx < 0 { 0 } else { 15 }, if dz < 0 { 0 } else { 15 });
                let (u, v) = ((x + dx + 1) as usize, (z + dz + 1) as usize);
                let (x, z) = (x as usize, z as usize);
                assert!(!openings.on_wall(x, y, z));
                if y + dy <= HIGH + 1 {
                    openings.low[v][u] = 1u128 << (y + dy - BOTTOM);
                }
                if y + dy >= HIGH {
                    openings.high[v][u] = 1u128 << (y + dy - HIGH);
                }
                assert!(openings.on_wall(x, y, z));
                assert!(!openings.on_wall(7, y, 7));
                assert!(!openings.cavity(x, y, z));
                if dx == 0 && dz == 0 {
                    assert!(openings.cavity(x, y + dy, z));
                }
            }
        }
    }

    #[test]
    fn garden_roofs_cross_both_mask_edges_without_clipping() {
        for first in [2, 3, 63, 64, 66, 67, 72, 73, 74, 75, 182] {
            for len in 5..=10 {
                let mut air = Openings::default();
                let roof = first + len;
                for y in first..roof {
                    if y < HIGH + 2 {
                        air.low[1][1] |= 1 << (y - BOTTOM);
                    }
                    if y >= HIGH {
                        air.high[1][1] |= 1 << (y - HIGH);
                    }
                }
                let span = (first >= 3 && len >= 7).then_some([first - 1, roof]);
                assert_eq!(air.garden(0, 0, |_| true), span, "{first}..{roof}");
                assert_eq!(air.garden(0, 0, |_| false), None);
            }
        }
        // An earlier chamber outside the garden does not hide a later one.
        let mut air = Openings::default();
        air.low[1][1] = 255 << 60;
        air.high[1][1] = 255 << 8;
        assert_eq!(air.garden(0, 0, |[y, _]| y >= 64), Some([79, 88]));
    }

    #[test]
    fn upper_walls_cross_a_chunk_edge_but_stop_at_exposed_ore() {
        use super::super::column;
        use Block::{CoalOre, DripstoneBlock, MossBlock};
        // Sample before pointed growth and landmark placement.
        for g in [Generator::Watersheds, Generator::WatershedsWilderness] {
            for z in [-5424, -5425, -5424] {
                let col = column(64, ChunkPos::at(1841, z), g);
                let get = |x: i32, y| {
                    col.get_signed(x.rem_euclid(16) as usize, y, z.rem_euclid(16) as usize)
                };
                assert_eq!(get(1841, 74), DripstoneBlock);
                assert_eq!(get(1841, 75), Air);
                if z == -5424 {
                    assert_eq!(get(1840, 74), DripstoneBlock);
                    assert_eq!(get(1840, 75), Air);
                }
            }
            let col = column(64, ChunkPos::at(-3866, -7667), g);
            assert_eq!(
                [95, 96, 97].map(|y| col.get_signed(6, y, 13)),
                [MossBlock, Air, MossBlock]
            );
            for ([x, y, z], wall) in [
                ([1822, 75, -5410], DripstoneBlock),
                ([-3887, 101, -7629], MossBlock),
            ] {
                let col = column(64, ChunkPos::at(x, z), g);
                let sample = |dx: i32, dy| {
                    col.get_signed(
                        (x + dx).rem_euclid(16) as usize,
                        y + dy,
                        z.rem_euclid(16) as usize,
                    )
                };
                assert_eq!([sample(0, 0), sample(1, 0)], [CoalOre, wall]);
                assert_eq!([sample(0, 1), sample(1, 1)], [Air, Air]);
            }
        }
    }

    #[test]
    fn ordered_material_bands_keep_the_unpainted_gaps() {
        let [a, b, c] = [-0.4_f32, -0.1, 0.4].map(f64::from);
        assert_eq!(rock(a.next_down()), None);
        assert_eq!(rock(a), Some(Cinnabar));
        assert_eq!(rock(b), Some(Cinnabar));
        assert_eq!(rock(b.next_up()), None);
        assert_eq!(rock(-0.001), None);
        assert_eq!(rock(0.0), Some(Sulfur));
        assert_eq!(rock(c), Some(Sulfur));
        assert_eq!(rock(c.next_up()), Some(Cinnabar));
    }

    #[test]
    fn buried_sulfur_preserves_the_band_edges_and_ore_hosts() {
        use Block::*;
        let mut col = Column::empty_for(Generator::Watersheds);
        let keep = [
            CopperOre,
            DeepslateIronOre,
            Air,
            Water,
            Lava,
            Bedrock,
            Tuff,
            Calcite,
        ];
        let mut counts = [0; 3];
        for (x, wx) in [-17, -16, -1, 0, 15, 16].into_iter().enumerate() {
            for y in -54..=52 {
                let block = if (-4..4).contains(&y) {
                    keep[(y + 4) as usize]
                } else if y < 0 {
                    Deepslate
                } else {
                    Stone
                };
                col.set_signed(x, y, 0, block);
            }
            sulfur_strata(&mut col, [x, 0], [wx, -16], 64, -47..43);
            for y in -54..=52 {
                let b = col.get_signed(x, y, 0);
                let host = if y < 0 { Deepslate } else { Stone };
                if (-4..4).contains(&y) {
                    assert_eq!(b, keep[(y + 4) as usize]);
                } else if !(-47..43).contains(&y) {
                    assert_eq!(b, host);
                } else {
                    assert_eq!(
                        b,
                        rock(gradient(64, wx, y, -16) * STRATUM_SCALE).unwrap_or(host)
                    );
                    counts[match b {
                        Sulfur => 0,
                        Cinnabar => 1,
                        _ => 2,
                    }] += 1;
                }
            }
        }
        assert!(counts.iter().all(|&n| n > 0));
    }

    #[test]
    fn lower_faces_preserve_ores_and_unexposed_rock() {
        let pos = ChunkPos { x: -17, z: -20 };
        let base = super::super::column(64, pos, Generator::CopperVeins);
        let next = super::super::column(64, pos, Generator::Trials);
        let mut deep = [0; 2];
        let mut stone = false;
        for y in -64..44 {
            for z in 0..WIDTH {
                for x in 0..WIDTH {
                    let old = base.get_signed(x, y, z);
                    let new = next.get_signed(x, y, z);
                    // Legacy cave vines can differ on wasm32 above Y0.
                    if old == new || y >= 0 && !matches!(new, Cinnabar | Sulfur) {
                        continue;
                    }
                    assert!(matches!(old, Stone | Deepslate), "{old:?} at {x}/{y}/{z}");
                    assert!(matches!(new, Sulfur | Cinnabar));
                    stone |= old == Stone;
                    if y < -16 {
                        deep[usize::from(new == Cinnabar)] += 1;
                    }
                }
            }
        }
        // Independent replay below the lowest copper deposit.
        assert_eq!(deep, [239, 63]);
        assert!(stone);
        // This corner falls in the sulfur band, but neither edge is open.
        assert_eq!(rock(gradient(64, -272, -21, -320)), Some(Sulfur));
        assert_eq!(next.get_signed(0, -21, 0), Deepslate);
    }

    #[test]
    fn eligible_noise_alone_cannot_replace_lava_or_cross_the_region_boundary() {
        for (x, y, z, eligible, expected) in [
            (-1192, -54, -312, true, Block::Lava),
            (-234, -50, -241, false, Deepslate),
        ] {
            assert_eq!(rock(gradient(64, x, y, z)), Some(Sulfur));
            assert_eq!(sulfur_cave(64, x, z), eligible);
            let pos = ChunkPos::at(x as i32, z as i32);
            let col = super::super::column(64, pos, Generator::Trials);
            let (u, v) = (x.rem_euclid(16) as usize, z.rem_euclid(16) as usize);
            assert_eq!(col.get_signed(u, y + 1, v), Air);
            assert_eq!(col.get_signed(u, y, v), expected);
        }
    }

    #[test]
    fn seams_floors_and_mined_cells_survive_real_generation_and_reload() {
        let mut world = World::with_generator(64, Generator::Trials);
        // Only the adjacent column exposes these two walls. Generate the
        // host first, then reverse that order when replaying it.
        let owner = ChunkPos::at(-272, -310);
        for _ in 0..2 {
            assert_eq!(world.get(-272, -38, -310), Sulfur);
            assert_eq!(world.get(-257, -25, -305), Cinnabar);
            assert_eq!(world.get(-273, -38, -310), Air);
            assert_eq!(world.get(-257, -25, -304), Air);
            world.unload(owner);
        }
        // Both materials form floors with space to stand above them.
        let floors = [(-36, -319, Sulfur), (-39, -307, Cinnabar)];
        for (y, z, expected) in floors {
            assert_eq!(world.get(-272, y, z), expected);
            assert_eq!(world.get(-272, y + 1, z), Air);
            assert_eq!(world.get(-272, y + 2, z), Air);
            assert!(world.set(-272, y, z, Air));
        }
        world.unload(owner);
        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        let mut restored = World::from_bytes(&bytes).unwrap();
        assert_eq!(restored.generator(), Generator::Trials);
        for (y, z, _) in floors {
            assert_eq!(restored.get(-272, y, z), Air);
        }
        assert_eq!(restored.get(-272, -38, -310), Sulfur);
        assert_eq!(restored.get(-257, -25, -305), Cinnabar);
    }
}
