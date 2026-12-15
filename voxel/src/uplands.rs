//! New-world terrain. All fields use world coordinates and integer arithmetic
//! so the browser, native renderer and a host can sample them independently.
use crate::climate::{self, Biome, SEA_LEVEL, Surface, field};

// Fixed-point ramps keep changes in landform independent of biome boundaries.
fn ramp(value: i32, low: i32, high: i32) -> i32 {
    (value - low).clamp(0, high - low) * 1024 / (high - low)
}

fn blend(a: i32, b: i32, t: i32) -> i32 {
    (a * (1024 - t) + b * t + 512) / 1024
}

pub(super) fn surface(seed: u64, x: i64, z: i64) -> Surface {
    use Biome::*;
    // The wharf has its own approach and banks. Keep the original
    // clearing, then blend out radially, including on wilderness maps.
    let radius = x.abs().max(z.abs()) + 3 * x.abs().min(z.abs()) / 8;
    if radius <= 16 {
        return climate::surface(seed, x, z);
    }

    // Bend the sampling grid so watersheds, forests and dune fields can
    // curve around each other instead of following the chunk axes.
    let u = x + i64::from(field(seed ^ 0x6834, x, z, 83) / 42);
    let v = z + i64::from(field(seed ^ 0x7915, x, z, 91) / 42);
    let land = (3 * field(seed ^ 0x27d1, u, v, 232) + field(seed ^ 0x1397, x, z, 103)) / 4;
    let rain = (3 * field(seed ^ 0x7453, u, v, 129) + field(seed ^ 0x12aa, x, z, 48)) / 4;
    let heat = (3 * field(seed ^ 0x3615, u, v, 187) + field(seed ^ 0x5061, x, z, 65)) / 4;
    let detail = field(seed ^ 0x77b1, x, z, 21);
    let relief = field(seed ^ 0x5b24, u, v, 112);
    let ridge = 1024 - field(seed ^ 0x8226, u, v, 54).abs();
    let shore = ramp(land, -310, 80);
    let dry = ramp(heat - rain, 280, 850) * ramp(heat, 0, 280) / 1024;

    // A common floor beneath broad mountain belts and wind-cut plateaus.
    // Break the top of the dry range into three-block sandstone benches.
    let floor = 69 + land / 38 + detail / 300;
    let rise = ramp(relief, -120, 780) * (12 + ridge * ridge / 30800) / 1024;
    let shelf = (rise + 1) / 3 * 3;
    let upland = blend(rise, shelf, dry);
    let mut height = floor + shore * upland / 1024;
    // Compress only the summits to keep a silhouette below the build ceiling.
    if height > 106 {
        let excess = height - 106;
        height = 106 + excess * 16 / (16 + excess);
    }
    let stream = (field(seed ^ 0x8e23, u, v, 115) + field(seed ^ 0x395a, x, z, 40) / 6).abs();
    // Lower both banks gradually to a shared water level before classifying
    // the river. Cutting a channel only at the biome boundary leaves walls.
    let valley = SEA_LEVEL - 3 + stream / 19 + stream * stream / 8400;
    height = height.min(valley);
    let wetland = ramp(rain, 290, 660) * (1024 - ramp(height, 65, 76)) / 1024;
    if height >= SEA_LEVEL - 1 {
        height = blend(height, SEA_LEVEL + detail / 390, wetland);
    }

    // Small volcanic islands break through deep water. Grade the shore
    // first so a mushroom grove never sits on a sheer square pedestal.
    let island = if land < -290 {
        ramp(-land, 290, 510) * ramp(field(seed ^ 0x9f11, u, v, 63), 250, 820) / 1024
    } else {
        0
    };
    if island > 0 {
        height = blend(height, 72 + detail / 230, island);
    }
    if radius < 64 {
        let first = climate::surface(seed, x, z);
        let t = ramp(radius as i32, 16, 64);
        height = blend(first.height, height, t);
        if t < 256 + detail / 5 {
            return Surface {
                biome: first.biome,
                height,
            };
        }
    }
    let biome = if island > 0 && height >= SEA_LEVEL - 1 {
        if height > SEA_LEVEL + 1 {
            MushroomIsland
        } else {
            MushroomShore
        }
    } else if land < -250 && height <= SEA_LEVEL {
        Ocean
    } else if height < SEA_LEVEL && stream <= 83 {
        if heat < -320 { FrozenRiver } else { River }
    } else if height < SEA_LEVEL - 1 {
        Ocean
    } else if wetland > 315 && heat >= -200 && height <= SEA_LEVEL + 3 {
        Swamp
    } else if dry > 520 && height > 76 {
        SandstoneBluffs
    } else if dry > 220 && height > 83 {
        ExtremeHills
    } else if height >= 97 + heat / 100 + detail / 340 {
        HighPeaks
    } else if heat < -410 && rain < 60 {
        IcePlains
    } else if heat < -170 && rain >= -185 {
        Taiga
    } else if dry > 310 {
        Desert
    } else if height > 83 && relief > 270 {
        ExtremeHills
    } else if rain > 230 && heat > 0 {
        BirchGrove
    } else if rain > 20 {
        Forest
    } else {
        Plains
    };
    Surface {
        biome,
        height: height.clamp(36, 118),
    }
}
