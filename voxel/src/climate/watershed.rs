//! Regional terrain. A watershed has one landform and one surface habitat.
//! Wind, moisture and drainage select vegetation without introducing steps
//! at their borders. Sample in signed world coordinates, independently of chunk load order.
use super::{Biome, Habitat, SEA_LEVEL, Surface, field};
use Habitat::*;

#[derive(Clone, Copy)]
pub(crate) struct Watershed {
    pub surface: Surface,
    pub habitat: Habitat,
    pub(crate) inland: i32,
    pub(crate) erosion: i32,
    cave: Habitat,
    center: i16,
    reach: i16,
    dark_roof: i16,
}

impl Watershed {
    /// Caves occupy bounded layers beneath local relief. A deep, sheltered
    /// root can sit below the main cave layer in the same column.
    pub(crate) fn at(&self, y: i32) -> Habitat {
        if y < -64 || y > self.surface.height - 8 {
            self.habitat
        } else if y <= i32::from(self.dark_roof) {
            DeepDark
        } else if (y - i32::from(self.center)).abs() <= i32::from(self.reach) {
            self.cave
        } else {
            self.habitat
        }
    }
    /// Separate, non-overlapping height ranges for cave decoration.
    /// Leave the rock between the deep layer and an upland gallery alone.
    pub(crate) fn cave_layers(&self) -> [std::ops::Range<i32>; 2] {
        let top = self.surface.height - 7;
        let dark = (i32::from(self.dark_roof) + 1).min(top).max(-64);
        let center = i32::from(self.center);
        let reach = i32::from(self.reach);
        let middle = if self.cave.is_cave() {
            (center - reach).max(dark)..(center + reach + 1).min(top)
        } else {
            0..0
        };
        [-64..dark, middle]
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
    // Exposed savannas occupy low, eroded shelves. The cooler hills
    // form on the shoulders below the steepest mountain belts.
    if (heat > 210 && y >= 66 && erosion > 160 && aspect < -635)
        || (heat <= 210 && y >= 79 && (-305..-198).contains(&erosion) && aspect < -260)
    {
        return if heat > 210 {
            WindsweptSavanna
        } else if rain > 190 {
            WindsweptForest
        } else if aspect < -705 {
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
    let rugged = ramp(-erosion, -95, 780);
    let spine = ridges * ridges / 17200;
    let rolling = local(0x2ba5, 72);
    let rise = (27 + spine + inland.max(0) / 25) * rugged / 1024 + rolling / 133;
    let ground = 64 + inland.max(0) / 168 + detail / 362 + rolling / 319;
    // Weather the upper flanks where ridges rise above the foothills.
    // Only the most resistant inland ranges retain their full relief.
    let uplift = ramp(inland, -255, 342) * rise;
    let resistant = ramp(inland - erosion, 990, 205);
    let exposed = (uplift - 20 * 1024).max(0);
    let weathered = exposed * (1024 - resistant) / 1024 * 2 / 5;
    let hills = ground + (uplift - weathered) / 1024;
    // Flatten dry plateaus into benches, preserving a short eroded lip.
    let bench = 3 * hills.div_euclid(3);
    let dry = ramp(heat, 390, 210) * ramp(-erosion, 0, 420) / 1024;
    let upland = blend(hills, bench, dry);
    // Shelves roll over into deep basins beyond the continental margin.
    // Waves cut small coves across the wider sandy or rocky shoreline.
    let shelf = 48 + (inland + 327) / 70 + detail / 255 + rolling / 164;
    let basin = shelf - 8 * ramp(-inland, 425, 135) / 1024;
    let surf = ramp(inland + rolling / 17 + detail / 29 - rugged / 48, -252, 88);
    let mut height = blend(basin, upland, surf);
    // A meander has a deeper bed in the lowlands. The valley above it
    // widens smoothly where it reaches the floodplain.
    let drainage = (regional(0x6a23, 238) + local(0x5817, 77) / 7 + detail / 23).abs();
    let pool = (-aspect - 475).max(0) / 32;
    let channel = SEA_LEVEL - 11 + rolling / 105 + detail / 260 + inland / 230 - pool;
    let valley = channel + drainage / 10 + drainage * drainage / 1350 + (drainage - 65).max(0) / 10;
    let wet = ramp(erosion, 155, 360) * ramp(rain, -80, 320) / 1024 * ramp(heat, -390, 170) / 1024;
    let shelter = ramp(inland, -182, 64).min(ramp(426 - inland, 0, 125));
    let marsh = wet * shelter / 1024;
    // Sediment fills a stream where it enters a marsh. Terminate the
    // channel without cutting a dry ridge between the two water tables.
    let bed = blend(valley, valley.max(SEA_LEVEL - 2), marsh);
    height = height.min(bed);
    if marsh > 0 {
        let shoal = ramp(13 - (height - SEA_LEVEL).abs(), 0, 10);
        let level = marsh * shoal / 1024;
        height = blend(height, SEA_LEVEL + (detail + 104).div_euclid(650), level);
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
    // The habitat belt is wider than the instantaneous shoreline.
    // Exposed channel beds and submerged beaches keep their climate.
    let habitat = if distance <= 6 {
        Plains
    } else if island > 0 && height >= SEA_LEVEL {
        MushroomFields
    } else if inland < -220 && height < SEA_LEVEL {
        ocean(
            heat,
            inland < -485 && (distance == 128 || height < SEA_LEVEL - 8),
        )
    } else if marsh > 790 {
        if heat > 210 { MangroveSwamp } else { Swamp }
    } else if drainage < 66 {
        if heat < -435 { FrozenRiver } else { River }
    } else if inland < -151 && (erosion < -293 || aspect > -121) {
        if erosion < -293 {
            StonyShore
        } else if heat < -435 {
            SnowyBeach
        } else {
            Beach
        }
    } else {
        vegetation(height, heat, rain, erosion, aspect)
    };
    // Use regional relief for depth. Remove the small surface ripples
    // so a patch of rough ground doesn't fragment a cavern below it.
    let relief = height - detail / 362 - rolling / 319;
    let dark_roof = if erosion < -300 && inland > -142 {
        relief - 143 - (relief - 78).max(0) / 10
    } else {
        -65
    };
    // Humidity favors gardens. Far inland, limestone takes over. Cold
    // maritime slopes and dry, eroded lowlands occupy opposite aspects,
    // leaving a strip of ordinary rock between ice and sulfur outcrops.
    let lush = rain - 385 - (inland - 290).max(0) / 5;
    let cold = aspect - 235 - inland / 4;
    let sulfur = -aspect - 575;
    let (cave, reach) = if lush > 0 {
        (LushCaves, lush * 2 / 19)
    } else if heat < -417 && cold > 0 {
        (IceCaves, cold / 16)
    } else if erosion > -52 && sulfur > 0 && (-520..495).contains(&inland) && !habitat.is_river() {
        (SulfurCaves, sulfur * 2 / 17)
    } else if inland > 260 {
        (DripstoneCaves, (inland - 260) * 2 / 15)
    } else {
        (habitat, 0)
    };
    Watershed {
        surface: Surface {
            height,
            biome: palette(habitat),
        },
        habitat,
        inland,
        erosion,
        cave,
        center: (relief - 66) as i16,
        reach: reach.min(54) as i16,
        dark_roof: dark_roof as i16,
    }
}

#[test]
fn underground_bands_follow_relief_and_leave_the_surface_intact() {
    let mut count = [0; 5];
    let mut stacked = 0;
    let mut upland = 0;
    for x in -48..48 {
        for z in -48..48 {
            let r = watershed(3905553, 173 * x, 173 * z);
            let top = r.surface.height;
            for y in [i32::MIN, -65, top - 7, top, i32::MAX] {
                assert_eq!(r.at(y), r.habitat);
            }
            let mut bands = r.cave_layers().into_iter().flatten();
            let mut layer = None;
            let mut end = -65;
            let dark = r.at(-64) == DeepDark;
            if dark {
                assert!(!r.habitat.is_ocean());
                count[0] += 1;
            }
            for y in -64..=top {
                let key = r.at(y);
                if key.is_cave() {
                    assert_eq!(bands.next(), Some(y));
                }
                if key == DeepDark {
                    assert!(dark && layer.is_none());
                    assert!(y == -64 || r.at(y - 1) == DeepDark);
                } else if key.is_cave() {
                    if let Some(prior) = layer {
                        assert_eq!(prior, key);
                        assert_eq!(end + 1, y);
                    }
                    layer = Some(key);
                    end = y;
                }
            }
            assert_eq!(bands.next(), None);
            if let Some(key) = layer {
                if dark {
                    stacked += 1;
                }
                if end > 62 {
                    upland += 1;
                }
                match key {
                    LushCaves => count[1] += 1,
                    DripstoneCaves => {
                        assert!(!r.habitat.is_ocean());
                        count[2] += 1;
                    }
                    IceCaves => count[3] += 1,
                    SulfurCaves => {
                        assert!(!r.habitat.is_river());
                        count[4] += 1;
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
    assert!(stacked > 0 && upland > 0);
    let [dark, lush, stone, ice, sulfur] = count;
    assert!(ice > 0 && sulfur > 0);
    assert!(ice.max(sulfur) < dark.min(lush).min(stone));
}
