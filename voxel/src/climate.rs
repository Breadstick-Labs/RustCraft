//! Seeded, integer-only climate and terrain sampling for the launch generator.
mod habitat;
mod watershed;
pub use habitat::Habitat;
pub(crate) use watershed::{Rays, Watershed, watershed};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Biome {
    Ocean,
    Plains,
    Desert,
    ExtremeHills,
    Forest,
    Taiga,
    Swamp,
    River,
    FrozenRiver,
    IcePlains,
    MushroomIsland,
    MushroomShore,
    BirchGrove,
    SandstoneBluffs,
    HighPeaks,
    Jungle,
    Savanna,
    DarkForest,
    MangroveSwamp,
    CherryGrove,
    PaleGarden,
    DappledForest,
    WarmOcean,
}

#[derive(Clone, Copy)]
pub struct Surface {
    pub biome: Biome,
    pub height: i32,
}

pub(crate) const SEA_LEVEL: i32 = 62;

pub(crate) fn hash(seed: u64, x: i64, y: i64, z: i64) -> u64 {
    let v = seed
        ^ (x as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ (y as u64).wrapping_mul(0xbf58476d1ce4e5b9)
        ^ (z as u64).wrapping_mul(0x94d049bb133111eb);
    mix(v)
}

/// The four original school habitats, in signed 96-cell regions. Zone
/// three hosts tropical fish and puffers but no cod or salmon.
pub fn ocean_zone(seed: u64, x: i64, z: i64) -> u8 {
    let region = (x.div_euclid(96) as u64).rotate_left(32) ^ u64::from(z.div_euclid(96) as u32);
    (mix(seed ^ region) % 4) as u8
}

fn mix(mut v: u64) -> u64 {
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d049bb133111eb);
    v ^ (v >> 31)
}

/// Smooth signed value field in [-1024, 1023]. Sampling never needs neighboring chunks.
pub(crate) fn field(seed: u64, x: i64, z: i64, scale: i64) -> i32 {
    let (ix, iz) = (x.div_euclid(scale), z.div_euclid(scale));
    let fade = |v: i64| {
        let t = v.rem_euclid(scale) * 1024 / scale;
        t * t * (3072 - 2 * t) / (1024 * 1024)
    };
    let lerp = |a: i64, b: i64, t: i64| a + (b - a) * t / 1024;
    let n = |dx, dz| (hash(seed, ix + dx, 0, iz + dz) >> 53) as i64 - 1024;
    lerp(
        lerp(n(0, 0), n(1, 0), fade(x)),
        lerp(n(0, 1), n(1, 1), fade(x)),
        fade(z),
    ) as i32
}

/// Same seepage field for the wall substrate and the later growth pass.
pub(crate) fn cave_patch(seed: u64, x: i64, z: i64) -> i32 {
    field(seed ^ 0xe4cf, x, z, 9)
}

pub fn surface(seed: u64, x: i64, z: i64) -> Surface {
    use Biome::*;
    let land = field(seed ^ 271, x, z, 240);
    let hills = field(seed ^ 152, x, z, 96);
    let heat = field(seed ^ 333, x, z, 310);
    let rain = field(seed ^ 535, x, z, 181);
    let stream = field(seed ^ 421, x, z, 89).abs();
    let detail = field(seed ^ 880, x, z, 26);
    let mut height = 67 + land / 35 + hills.max(0) / 70 + detail / 190;
    let biome = if land < -260 {
        let island = field(seed ^ 991, x, z, 76);
        if island > 716 {
            height = 65 + (island - 716) / 50;
            MushroomIsland
        } else if island > 654 {
            height = 62 + (island - 654) / 21;
            MushroomShore
        } else {
            height = height.min(59);
            Ocean
        }
    } else if stream < 35 && hills < 630 {
        height = SEA_LEVEL - 2 - stream / 20;
        if heat < -350 { FrozenRiver } else { River }
    } else if hills > 510 {
        height += (hills - 510) / 13;
        ExtremeHills
    } else if heat < -420 {
        IcePlains
    } else if heat < -130 && rain > -110 {
        Taiga
    } else if heat > 230 && rain < -90 {
        Desert
    } else if rain > 390 && height < 76 {
        height = SEA_LEVEL + detail / 400;
        Swamp
    } else if rain > 0 {
        Forest
    } else {
        Plains
    };
    height = height.clamp(4, 118);
    // Preserve safe feet and a gradual transition at the initial clearing.
    let distance = x.abs().max(z.abs());
    if distance < 16 {
        height = height.max(SEA_LEVEL + 3 - (distance / 3) as i32);
        if distance <= 4 {
            return Surface {
                biome: Plains,
                height,
            };
        }
    }
    Surface { biome, height }
}

#[test]
fn all_twelve_reachable_biomes_occur_in_a_seeded_corpus() {
    let mut found = std::collections::HashSet::new();
    for x in -90..90 {
        for z in -90..90 {
            found.insert(surface(519, x * 43, z * 43).biome);
        }
    }
    assert_eq!(found.len(), 12);
    for seed in [0, 1, 2, u64::MAX] {
        assert!(surface(seed, 0, 0).height > SEA_LEVEL);
    }
}
