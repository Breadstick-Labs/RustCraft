//! Signed cave density in world coordinates. Large rooms come from a
//! relatively slow field. The intersection of two faster, folded fields
//! gives narrower passages, including shafts that join distant floors.
//! Keep the bed and hydraulic head separate from the shape of each opening.
use crate::Block;
use crate::climate::{Rays, Watershed, field, hash};

mod rock;
use rock::Rock;

type Sample = [i32; 3];

/// Horizontal interpolation weights are constant throughout a vertical ray.
struct Lattice {
    seed: u64,
    x: i64,
    z: i64,
    u: i32,
    v: i32,
}

fn fade(v: i64, period: i64) -> i32 {
    let t = (v * 1024 / period) as i32;
    (((t * t) >> 8) * (3072 - 2 * t)) >> 12
}

fn blend(a: Sample, b: Sample, t: i32) -> Sample {
    std::array::from_fn(|i| a[i] + (((b[i] - a[i]) * t) >> 10))
}

impl Lattice {
    fn new(seed: u64, x: i64, z: i64, period: i64) -> Self {
        Self {
            seed,
            x: x.div_euclid(period),
            z: z.div_euclid(period),
            u: fade(x.rem_euclid(period), period),
            v: fade(z.rem_euclid(period), period),
        }
    }

    fn plane(&self, layer: i64) -> Sample {
        let corner = |i, k| {
            let word = hash(self.seed, self.x + i, layer, self.z + k);
            [0, 22, 44].map(|shift| ((word >> shift) & 2047_u64) as i32 - 1024)
        };
        blend(
            blend(corner(0, 0), corner(1, 0), self.u),
            blend(corner(0, 1), corner(1, 1), self.u),
            self.v,
        )
    }
}

/// Bits 0..127 represent heights -64..63. Underground ponds have a
/// level surface, variable bed, and a rock seal where the head changes.
fn interval(low: i32, high: i32) -> u128 {
    if high < low {
        return 0;
    }
    (u128::MAX << (low + 64)) & (u128::MAX >> (63 - high))
}

#[derive(Default)]
struct WaterTable {
    water: u128,
    lava: u128,
    rock: u128,
}

impl WaterTable {
    fn new(seed: u64, x: i64, z: i64, r: &Watershed) -> Self {
        let local = |salt, scale| field(seed ^ salt, x, z, scale);
        // Groundwater tends to reach the sea along the coast. On drier
        // ground it forms lower, perched lakes instead.
        let pressure = local(0xae11, 94) - r.inland / 4;
        let bed = local(0x2083, 81) / 158 - 1;
        let head = |p| match p {
            170.. => 62,
            120.. => 21,
            _ => -64,
        };
        let upper = if r.erosion < -320 && r.inland >= 0 {
            0
        } else {
            interval(bed, head(pressure))
        };
        // Widen the seal by one block of head and erosion gradient.
        // Include the cell below the bed so a pond cannot hang above air.
        let shell = interval(bed - 1, head(pressure + 52)) & !upper;
        let mut water = upper;
        let mut lava = interval(-64, -54);
        let mut rock = if r.erosion < -352 && r.inland > 32 {
            0
        } else {
            shell
        };
        // A band of permeable seabed tracks the continental shelf.
        // Where it meets a fissure, let the water join the ocean.
        if r.inland < -76 {
            let shelf = 55 + (r.inland + 140).min(0).div_euclid(18);
            if r.inland < -108 {
                water |= interval(shelf, 62);
            }
            rock = (rock | interval(shelf - 3, 62)) & !water;
        }
        // Isolated deep pockets avoid the roots of the least eroded hills.
        let deep = local(0xbee1, 68);
        if deep > 560 {
            let floor = -43 + local(0x2a6b, 72) / 127;
            let top = -19;
            let melt = local(0x419e, 96);
            let liquid = if deep > 610 && r.erosion >= -300 && melt.abs_diff(230) > 18 {
                interval(floor, top)
            } else {
                0
            };
            if melt > 230 {
                lava |= liquid;
            } else {
                water |= liquid;
            }
            rock |= interval(floor - 1, top) & !liquid;
        }
        Self { water, lava, rock }
    }
}

/// One ray of openings. The upper half is always dry.
#[derive(Clone, Copy, Default)]
pub(crate) struct Caverns {
    lower: u128,
    upper: u128,
    water: u128,
    lava: u128,
}

thread_local! {
    static CAVES: std::cell::RefCell<Rays<Caverns>> = std::cell::RefCell::new(Rays::new());
}

impl Caverns {
    pub(super) fn sample(seed: u64, x: i64, z: i64, r: &Watershed) -> Self {
        CAVES.with_borrow_mut(|c| {
            c.sample(seed, x, z, || Self::sample_range(seed, x, z, r, -64, 191))
        })
    }

    /// Roots require an intact surface, including the outer cells of
    /// wide trees in neighboring chunks. Keep marginal wet soil bare.
    pub(super) fn breaches(seed: u64, x: i64, z: i64, r: &Watershed) -> bool {
        let y = r.surface.height;
        if y < 63 {
            return super::carver::reaches(seed, x, z, y);
        }
        Self::sample(seed, x, z, r).fill(y).is_some()
    }

    /// Bearing capacity of the raw column at the surface of a proposed
    /// foundation and the next three levels down. Even the nominal top
    /// may open into a flooded cave or a shaft.
    pub(crate) fn footing(seed: u64, x: i64, y: i32, z: i64) -> [bool; 4] {
        let r = crate::climate::watershed(seed, x, z);
        let caves = CAVES
            .with_borrow(|c| c.get(seed, x, z))
            .unwrap_or_else(|| Self::sample_range(seed, x, z, &r, y - 3, y));
        std::array::from_fn(|i| {
            let level = y - i as i32;
            level <= r.surface.height && caves.fill(level).is_none()
        })
    }

    /// Only the inclusive band y-1 through y+4 is valid for a survey.
    /// A cached full ray is interchangeable within that band.
    pub(crate) fn chamber(seed: u64, x: i64, y: i32, z: i64) -> Option<Self> {
        let r = crate::climate::watershed(seed, x, z);
        (r.surface.height >= y + 4).then(|| {
            CAVES
                .with_borrow(|c| c.get(seed, x, z))
                .unwrap_or_else(|| Self::sample_range(seed, x, z, &r, y - 1, y + 4))
        })
    }

    /// Use the same lattice and pressure boundaries for a narrow
    /// foundation survey without evaluating all 256 levels.
    fn sample_range(seed: u64, x: i64, z: i64, r: &Watershed, lo: i32, hi: i32) -> Self {
        let distance = x.abs().max(z.abs());
        let covered = (r.surface.height - 4).min(191);
        let roof = if distance > 16 {
            r.surface.height.min(191)
        } else {
            covered
        };
        let top = if roof >= 63 { roof } else { covered };
        let room = Lattice::new(seed ^ 0x91fb, x, z, 54);
        let seams = Lattice::new(seed ^ 0xe482, x, z, 28);
        let strata = Rock {
            strength: (distance - 16).clamp(0, 32) as i32,
            resistance: r.erosion / 12,
            column: field(seed ^ 0x5ab1, x, z, 13).abs(),
        };
        let first = (lo.max(-64) + 64) / 32;
        let mut coarse = room.plane(i64::from(first) - 2);
        let mut fine = seams.plane(i64::from(first) * 2 - 4);
        let mut previous = if first == 0 {
            -1024
        } else {
            strata.density(first * 32 - 64, coarse, fine)
        };
        let mut bits = [0_u128; 2];
        for i in first..=(top.min(hi) + 64) / 32 {
            let next = room.plane(i64::from(i) - 1);
            for half in 0..2 {
                let end = seams.plane(i64::from(i * 2 + half) - 3);
                for step in 1..=4 {
                    let j = half * 4 + step;
                    let y = i * 32 + j * 4 - 64;
                    let broad = blend(coarse, next, fade(i64::from(j), 8));
                    let small = blend(fine, end, fade(i64::from(step), 4));
                    let current = strata.density(y, broad, small);
                    if previous.max(current) > 0 {
                        let mut mask = 0;
                        for dy in 0..4 {
                            if y + dy - 4 <= top && previous * (4 - dy) + current * dy > 0 {
                                mask |= 1_u128 << dy;
                            }
                        }
                        bits[i as usize / 4] |= mask << ((y + 60) % 128);
                    }
                    previous = current;
                }
                fine = end;
            }
            coarse = next;
        }
        let cut = super::carver::at(seed, x, z);
        // A hydraulic head cannot alter solid rock or a high dry gallery.
        let table = if bits[0] | cut[0] == 0 {
            WaterTable::default()
        } else {
            WaterTable::new(seed, x, z, r)
        };
        // Below low tide a fissure can meet the sea only in saturated
        // rock. A dry tunnel keeps its roof. The central landing also
        // keeps its roof even if a course crosses the origin.
        let cap = interval(-64, covered.min(63)) | interval(63, 63);
        bits[0] &= cap;
        bits[0] |= cut[0] & interval(-64, roof.min(63)) & (cap | table.water);
        if roof >= 64 {
            bits[1] |= cut[1] & (u128::MAX >> (191 - roof));
        }
        Self {
            lower: bits[0] & !table.rock,
            upper: bits[1],
            water: table.water,
            lava: table.lava,
        }
    }

    pub(crate) fn fill(&self, y: i32) -> Option<Block> {
        if !(-64..192).contains(&y) {
            return None;
        }
        if y < 64 {
            let bit = 1_u128 << (y + 64);
            if self.lower & bit != 0 {
                return Some(if self.water & bit != 0 {
                    Block::Water
                } else if self.lava & bit != 0 {
                    Block::Lava
                } else {
                    Block::Air
                });
            }
        } else if self.upper & (1_u128 << (y - 64)) != 0 {
            return Some(Block::Air);
        }
        None
    }

    /// Upper galleries are dry. Keep Y72 and Y73 in both masks so
    /// floor and ceiling tests can see their neighbor across the boundary.
    pub(super) fn high_openings(&self) -> u128 {
        self.upper >> 8
    }

    /// Air in the lower wall decoration band, Y -54 through 73.
    pub(super) fn openings(&self) -> u128 {
        ((self.lower & !(self.water | self.lava)) >> 10) | (self.upper << 118)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::climate::{Habitat, watershed};

    #[test]
    fn narrow_room_surveys_match_whole_rays_across_lattice_planes() {
        let mut openings = 0;
        for seed in [64, 3905553, u64::MAX] {
            for i in -15..=15 {
                let (x, z) = (16 * i, 47 * i - 1);
                let r = watershed(seed, x, z);
                let c = Caverns::sample(seed, x, z, &r);
                for y in -58..=190 {
                    let part = Caverns::sample_range(seed, x, z, &r, y - 1, y + 4);
                    for h in y - 1..=y + 4 {
                        assert_eq!(part.fill(h), c.fill(h), "{seed} {x} {z} at {h}");
                        openings += usize::from(part.fill(h).is_some());
                    }
                }
            }
        }
        assert!(openings > 1000);
    }

    #[test]
    fn cached_survey_bands_match_misses_after_seed_and_coordinate_wrap() {
        for (seed, x, z) in [
            (64, -1, 33),
            (64, 31, -31),
            (3905553, 31, -31),
            (64, -1, 33),
        ] {
            let r = watershed(seed, x, z);
            let direct = Caverns::sample_range(seed, x, z, &r, -64, 191);
            for warm in [false, true] {
                if warm {
                    Caverns::sample(seed, x, z, &r);
                }
                for y in -58..=r.surface.height - 4 {
                    let survey = Caverns::chamber(seed, x, y, z).unwrap();
                    for h in y - 1..=y + 4 {
                        assert_eq!(survey.fill(h), direct.fill(h));
                    }
                }
                assert!(Caverns::chamber(seed, x, r.surface.height - 3, z).is_none());
                for y in r.surface.height - 5..=r.surface.height + 5 {
                    let band = Caverns::footing(seed, x, y, z);
                    for (i, bearing) in band.into_iter().enumerate() {
                        let h = y - i as i32;
                        assert_eq!(bearing, h <= r.surface.height && direct.fill(h).is_none());
                    }
                }
            }
        }
    }

    #[test]
    fn hydraulic_heads_are_sealed_across_signed_edges() {
        // Probe the potential fill, even where intact stone masks it.
        // An adjacent dry cell needs a wall, and a pond needs a bottom.
        let mut levels = [false; 3];
        let mut pockets = [false; 2];
        let mut deep_dark = false;
        for seed in [64, 3905553, u64::MAX] {
            for i in -128..128 {
                for [x, z] in [[16 * i, -417], [-245, 16 * i], [16 * i, 16 * i]] {
                    let r = watershed(seed, x, z);
                    let a = WaterTable::new(seed, x, z, &r);
                    let wet = a.water | a.lava;
                    assert_eq!(wet & a.rock, 0);
                    assert_eq!(a.water & a.lava, 0);
                    assert_eq!((wet >> 1) & !(wet | a.rock), 0);
                    for (index, y) in [-19, 21, 62].into_iter().enumerate() {
                        levels[index] |=
                            a.water & interval(y, y) != 0 && a.water & interval(y + 1, 63) == 0;
                    }
                    pockets[0] |= a.lava & interval(-52, -19) != 0;
                    pockets[1] |= a.water & interval(-52, -19) != 0;
                    if r.at(-19) == Habitat::DeepDark {
                        deep_dark = true;
                        assert_eq!(a.water & interval(-53, -19), 0);
                    }
                    for (dx, dz) in [(-1, 0), (0, -1), (1, 0), (0, 1)] {
                        let r = watershed(seed, x + dx, z + dz);
                        let b = WaterTable::new(seed, x + dx, z + dz, &r);
                        assert_eq!(
                            wet & !(b.water | b.lava | b.rock),
                            0,
                            "{seed} {x},{z} {dx},{dz}"
                        );
                        assert_eq!(a.water & b.lava | a.lava & b.water, 0);
                    }
                }
            }
        }
        assert_eq!(levels, [true; 3]);
        assert_eq!(pockets, [true; 2]);
        assert!(deep_dark);
    }

    #[test]
    fn a_surface_fracture_spans_the_signed_seam_and_rejects_roots() {
        let seed = u64::MAX;
        for x in [-65, -64] {
            let r = watershed(seed, x, -137);
            let y = r.surface.height;
            assert_eq!(y, 88);
            assert!(!super::super::carver::reaches(seed, x, -137, y));
            assert!(Caverns::breaches(seed, x, -137, &r));
            let c = Caverns::sample(seed, x, -137, &r);
            assert!((y - 5..=y).all(|h| c.fill(h) == Some(Block::Air)));
            assert_eq!(c.fill(y - 6), None);
        }
    }

    #[test]
    fn the_landing_keeps_its_roof_and_low_tide_only_admits_water() {
        let seed = 3905553;
        let mut joins = 0;
        for z in -180..=180 {
            for x in (-180..=180).step_by(3) {
                let r = watershed(seed, x, z);
                let y = r.surface.height;
                let c = Caverns::sample(seed, x, z, &r);
                if x.abs().max(z.abs()) <= 16 {
                    assert!((y - 3..=y).all(|h| c.fill(h).is_none()));
                }
                if y < 63
                    && let Some(block) = c.fill(y)
                {
                    assert_eq!(block, Block::Water);
                    assert!(Caverns::breaches(seed, x, z, &r));
                    joins += 1;
                }
            }
        }
        assert!(joins > 0);
    }

    #[test]
    fn signed_openings_track_only_dry_cells_across_both_masks() {
        let mut high = false;
        let mut low = false;
        let mut shafts = false;
        let mut tiers = false;
        for seed in [64, 3905553, u64::MAX] {
            for x in -1024..=1024 {
                let z = x * 7 + 1;
                let r = watershed(seed, x, z);
                let a = Caverns::sample(seed, x, z, &r);
                let air = a.openings();
                assert_eq!(a.fill(-65), None);
                assert_eq!(a.fill(192), None);
                if x.abs().max(z.abs()) <= 16 {
                    assert_eq!(a.fill(r.surface.height - 3), None);
                }
                assert_eq!(a.fill(r.surface.height + 1), None);
                let cut = super::super::carver::reaches(seed, x, z, r.surface.height);
                if r.surface.height >= 63 {
                    if cut {
                        assert_eq!(a.fill(r.surface.height), Some(Block::Air));
                    }
                    assert_eq!(
                        Caverns::breaches(seed, x, z, &r),
                        a.fill(r.surface.height).is_some()
                    );
                } else if let Some(fluid) = a.fill(r.surface.height) {
                    assert!(cut);
                    assert_eq!(fluid, Block::Water);
                }
                for y in -54..=73 {
                    assert_eq!(
                        air & (1_u128 << (y + 54)) != 0,
                        a.fill(y) == Some(Block::Air)
                    );
                }
                for y in 72..=191 {
                    assert_eq!(
                        a.high_openings() & (1_u128 << (y - 72)) != 0,
                        a.fill(y) == Some(Block::Air)
                    );
                }
                high |= air >> 118 != 0;
                low |= air as u32 != 0;
                shafts |= air & ((u32::MAX as u128) << 39) == ((u32::MAX as u128) << 39);
                tiers |= (air & !(air << 1)).count_ones() >= 3;
            }
        }
        assert!(high && low && shafts && tiers);
    }
}
