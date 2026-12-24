//! Regional terrain. A watershed has one landform and one surface habitat.
//! Wind, moisture and drainage select vegetation without introducing steps
//! at their borders. Sample in signed world coordinates, independently of chunk load order.
use super::{Biome, Habitat, SEA_LEVEL, Surface, field};
use Habitat::*;

#[derive(Clone, Copy)]
pub(crate) struct Watershed {
    pub surface: Surface,
    pub habitat: Habitat,
    heat: i32,
    rain: i32,
    pub(crate) inland: i32,
    pub(crate) erosion: i32,
    aspect: i32,
}

impl Watershed {
    /// Caves can cross surface boundaries. Drift their edges with depth, but
    /// leave enough cover that a shallow river bed cannot turn into a cavern.
    pub(crate) fn at(&self, y: i32) -> Habitat {
        if !(-64..=62).contains(&y) || self.surface.height - y < 8 {
            return self.habitat;
        }
        let deep = (self.surface.height - y - 8).min(96);
        let fringe = (48 - deep).max(0) * 9;
        if y < 2 + self.inland / 40 && self.erosion < -350 - fringe && self.inland > 0 {
            DeepDark
        } else if self.rain > 445 + fringe + (y + 5).abs() {
            LushCaves
        } else if self.heat < -166 && self.aspect > 255 + self.inland / 3 + fringe + (y + 17).abs()
        {
            IceCaves
        } else if self.heat > 0 && self.aspect < -370 - fringe - (y + 4).abs() {
            SulfurCaves
        } else if self.inland > 390 + fringe + y.abs() {
            DripstoneCaves
        } else {
            self.habitat
        }
    }
}

// Keep historic palette consumers (ore bands, trees, structures) working.
// Use the specific habitat when a distinction affects ground or vegetation.
fn palette(habitat: Habitat) -> Biome {
    match habitat {
        WarmOcean => Biome::WarmOcean,
        Ocean | DeepOcean | LukewarmOcean | DeepLukewarmOcean | ColdOcean | DeepColdOcean
        | FrozenOcean | DeepFrozenOcean => Biome::Ocean,
        Beach | SnowyBeach | StonyShore => Biome::Plains,
        MushroomFields => Biome::MushroomIsland,
        River => Biome::River,
        FrozenRiver => Biome::FrozenRiver,
        Swamp => Biome::Swamp,
        MangroveSwamp => Biome::MangroveSwamp,
        Plains | SunflowerPlains | Meadow => Biome::Plains,
        Taiga | SnowyTaiga | OldGrowthPineTaiga | OldGrowthSpruceTaiga | Grove => Biome::Taiga,
        SnowyPlains | IceSpikes | SnowySlopes => Biome::IcePlains,
        Forest | FlowerForest | WindsweptForest => Biome::Forest,
        BirchForest | OldGrowthBirchForest => Biome::BirchGrove,
        DarkForest => Biome::DarkForest,
        PaleGarden => Biome::PaleGarden,
        CherryGrove => Biome::CherryGrove,
        DappledForest => Biome::DappledForest,
        Jungle | SparseJungle | BambooJungle => Biome::Jungle,
        Desert => Biome::Desert,
        Badlands | WoodedBadlands | ErodedBadlands => Biome::SandstoneBluffs,
        Savanna | SavannaPlateau | WindsweptSavanna => Biome::Savanna,
        WindsweptHills | WindsweptGravellyHills => Biome::ExtremeHills,
        StonyPeaks | JaggedPeaks | FrozenPeaks => Biome::HighPeaks,
        _ => unreachable!("underground and realm habitats do not form surface palettes"),
    }
}

fn ocean(heat: i32, deep: bool) -> Habitat {
    match (heat, deep) {
        (..=-435, true) => DeepFrozenOcean,
        (..=-435, false) => FrozenOcean,
        (..=-170, true) => DeepColdOcean,
        (..=-170, false) => ColdOcean,
        (..=205, true) => DeepOcean,
        (..=205, false) => Ocean,
        (_, true) => DeepLukewarmOcean,
        (..=485, false) => LukewarmOcean,
        _ => WarmOcean,
    }
}

fn vegetation(y: i32, heat: i32, rain: i32, erosion: i32, aspect: i32) -> Habitat {
    if heat > 500 {
        return if erosion >= -165 || y < 80 {
            Desert
        } else if rain > 180 {
            WoodedBadlands
        } else if aspect > 365 && rain < -215 {
            ErodedBadlands
        } else {
            Badlands
        };
    }
    if y >= 123 && erosion < -225 {
        return if heat > 160 {
            StonyPeaks
        } else if aspect < 0 {
            JaggedPeaks
        } else {
            FrozenPeaks
        };
    }
    if y >= 98 && heat < 60 && erosion < -150 {
        return if rain > 20 { Grove } else { SnowySlopes };
    }
    if heat < -435 {
        return if rain > 80 {
            SnowyTaiga
        } else if rain < -480 && aspect > 230 {
            IceSpikes
        } else {
            SnowyPlains
        };
    }
    if y >= 86 && erosion > 160 && aspect < -120 {
        return if heat > 210 {
            WindsweptSavanna
        } else if rain > 190 {
            WindsweptForest
        } else if aspect < -510 {
            WindsweptGravellyHills
        } else {
            WindsweptHills
        };
    }
    if heat > 210 {
        return if rain > 500 && aspect > 95 {
            BambooJungle
        } else if rain > 315 {
            Jungle
        } else if rain > 175 {
            SparseJungle
        } else if y >= 86 {
            SavannaPlateau
        } else {
            Savanna
        };
    }
    if y >= 88 && rain < 120 && heat > -315 {
        return if aspect > 295 && rain < -120 {
            CherryGrove
        } else {
            Meadow
        };
    }
    if heat < -155 {
        return if rain < -270 && aspect > 0 {
            DappledForest
        } else if rain < -135 {
            Plains
        } else if rain < 385 {
            Taiga
        } else if aspect > 0 {
            OldGrowthPineTaiga
        } else {
            OldGrowthSpruceTaiga
        };
    }
    if rain > 435 {
        if aspect > 395 && y > 76 {
            PaleGarden
        } else {
            DarkForest
        }
    } else if rain > 215 {
        if aspect > 330 {
            OldGrowthBirchForest
        } else {
            BirchForest
        }
    } else if rain > -95 {
        Forest
    } else if rain < -380 && aspect < -220 {
        FlowerForest
    } else if rain < -380 && aspect > 320 {
        SunflowerPlains
    } else {
        Plains
    }
}

fn ramp(value: i32, start: i32, span: i32) -> i32 {
    (value - start).clamp(0, span) * 1024 / span
}

fn blend(low: i32, high: i32, weight: i32) -> i32 {
    low + ((high - low) * weight + 512).div_euclid(1024)
}

// A column survey overlaps its neighbors and decoration reads much of
// it again. Memoize the last immutable rays, never the generated cells.
// Comparing the full key keeps wrapped slots and seed changes independent.
pub(crate) struct Rays<T>(Vec<Option<Ray<T>>>);
#[derive(Clone, Copy)]
struct Ray<T> {
    key: (u64, i64, i64),
    value: T,
}

impl<T: Copy> Rays<T> {
    pub(crate) fn new() -> Self {
        Self(vec![None; 32 * 32])
    }

    fn index(x: i64, z: i64) -> usize {
        ((z & 31) * 32 + (x & 31)) as usize
    }

    pub(crate) fn get(&self, seed: u64, x: i64, z: i64) -> Option<T> {
        self.0[Self::index(x, z)]
            .filter(|r| r.key == (seed, x, z))
            .map(|r| r.value)
    }

    pub(crate) fn sample(&mut self, seed: u64, x: i64, z: i64, generate: impl FnOnce() -> T) -> T {
        if let Some(value) = self.get(seed, x, z) {
            return value;
        }
        let value = generate();
        self.0[Self::index(x, z)] = Some(Ray {
            key: (seed, x, z),
            value,
        });
        value
    }
}

thread_local! {
    static REGIONS: std::cell::RefCell<Rays<Watershed>> = std::cell::RefCell::new(Rays::new());
}

pub(crate) fn watershed(seed: u64, x: i64, z: i64) -> Watershed {
    REGIONS.with_borrow_mut(|r| r.sample(seed, x, z, || region(seed, x, z)))
}

fn region(seed: u64, x: i64, z: i64) -> Watershed {
    let local = |salt, period| field(seed ^ salt, x, z, period);
    // Warp the long wavelengths together to keep coastlines, tributaries
    // and foothills aligned. Keep four fractional bits when warping the
    // field so neighboring samples can cross grid lines smoothly.
    let u = 16 * x + i64::from(local(0x205a, 128) * 2 / 3);
    let v = 16 * z + i64::from(local(0x94d3, 135) * 2 / 3);
    let regional = |salt, period| field(seed ^ salt, u, v, 16_i64 * period);
    let inland = (4 * regional(0x23fb, 465) + local(0x974c, 194)) / 5;
    let heat = (7 * regional(0x335e, 636) + local(0x9b74, 225)) / 8;
    let rain = (6 * regional(0x612e, 486) + local(0x30b5, 177)) / 7;
    let erosion = regional(0xda41, 355);
    let aspect = regional(0xf619, 271);
    let detail = local(0xa853, 24);
    let ridges = 1024 - regional(0x980f, 121).abs();
    let coast = ramp(inland, -220, 355);
    let rugged = ramp(-erosion, -140, 920);
    let spine = ridges * ridges / 17200;
    let rolling = local(0x2ba5, 72);
    let rise = (23 + spine) * rugged / 1024 + rolling / 120;
    let ground = 65 + inland / 20 + detail / 500;
    let hills = ground + coast * rise / 1024;
    // Flatten dry plateaus into benches, preserving a short eroded lip.
    let bench = 3 * hills.div_euclid(3);
    let dry = ramp(heat, 390, 210) * ramp(-erosion, 0, 420) / 1024;
    let mut height = blend(hills, bench, dry);
    let drainage = (regional(0x6a23, 238) + local(0x5817, 77) / 7).abs();
    let valley = SEA_LEVEL - 4 + drainage / 18 + drainage * drainage / 6600;
    height = height.min(valley);
    // Low erosion favors cliffs. High erosion deposits silt in sheltered
    // estuaries. Isolated oceanic rises are rare even on the abyssal plain.
    let wet = ramp(erosion, 335, 420) * ramp(rain, 0, 310) / 1024;
    if heat > -320 && inland > -240 {
        let shoal = ramp(11 - (height - SEA_LEVEL).abs(), 0, 8);
        height = blend(height, SEA_LEVEL + detail / 500, wet * shoal / 1024);
    }
    let island = ramp(-inland, 550, 195) * ramp(aspect, 450, 300) / 1024;
    height = blend(height, 73 + rolling / 180 + detail / 355, island);
    // One small, flat entry point. Grade both wet and high starting
    // regions without stamping a chunk-shaped patch into the first view.
    let distance = (x.abs().max(z.abs()) + x.abs().min(z.abs()) * 3 / 8).min(128) as i32;
    if distance < 128 {
        let start = 73 + field(seed ^ 0xf731, 0, 0, 96) / 144;
        // Grade the high side of the approach first, so a mountain spawn
        // does not become the floor of a steep circular pit.
        let approach = height.min(start + distance / 4);
        height = blend(approach, height, ramp(distance, 15, 113));
        height = blend(start, height, ramp(distance, 6, 72));
    }
    height = height.clamp(18, 244);
    let habitat = if distance <= 6 {
        Plains
    } else if island > 0 && height > SEA_LEVEL {
        MushroomFields
    } else if height < SEA_LEVEL && inland < -205 {
        ocean(heat, height <= 42)
    } else if height < SEA_LEVEL && drainage <= 90 {
        if heat < -435 { FrozenRiver } else { River }
    } else if wet > 460 && heat > -320 && inland > -240 && (60..=65).contains(&height) {
        if heat > 210 { MangroveSwamp } else { Swamp }
    } else if height < SEA_LEVEL {
        ocean(heat, height <= 42)
    } else if inland < -105 && height <= 66 {
        if erosion < -310 {
            StonyShore
        } else if heat < -435 {
            SnowyBeach
        } else {
            Beach
        }
    } else {
        vegetation(height, heat, rain, erosion, aspect)
    };
    Watershed {
        surface: Surface {
            height,
            biome: palette(habitat),
        },
        habitat,
        heat,
        rain,
        inland,
        erosion,
        aspect,
    }
}
