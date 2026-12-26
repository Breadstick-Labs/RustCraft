//! Sample every stand from world coordinates before clipping its canopy.
//! A chunk must never need to load its neighbor to determine a shared tree.
use super::{Biome, Block, Column, SEA_LEVEL, WIDTH, field, hash};
use crate::climate::Habitat;
use crate::{climate::Surface, trees::Tree};

pub(crate) mod cocoa;

/// Replay a seven-cell forest grid square without advancing any other draws.
pub(super) fn anchor(seed: u64, gx: i64, gz: i64) -> (u64, [i64; 2]) {
    let h = hash(seed ^ 27, gx, 0, gz);
    let ax = gx * 7 + (h % 7) as i64;
    let az = gz * 7 + ((h >> 16) % 7) as i64;
    (h, [ax, az])
}

fn giant_jungle(h: u64) -> bool {
    (h >> 35).is_multiple_of(4)
}

fn jungle_bush(h: u64) -> bool {
    h & 2 == 0
}

fn relief(seed: u64, x: i64, z: i64, tall: bool) -> Surface {
    let mut s = crate::uplands::surface(seed, x, z);
    // Expand the high country beyond the original spawn clearing, grading
    // the change over four chunks. Rivers and lowland biomes stay continuous.
    if tall && s.height > 96 {
        let excess = s.height - 96;
        let weight = (x.abs().max(z.abs()) - 32).clamp(0, 64) as i32;
        s.height += excess * excess * weight / 320;
    }
    s
}

pub(crate) fn surface(generator: super::Generator, seed: u64, x: i64, z: i64) -> Surface {
    use Biome::*;
    let mut s = relief(seed, x, z, generator.min_y() < 0);
    if x.abs().max(z.abs()) < generator.spawn_reserve() {
        return s;
    }
    let belt = || field(seed ^ 0xb13c, x, z, 77);
    s.biome = match s.biome {
        Swamp if belt() > 0 => MangroveSwamp,
        Plains if s.height > SEA_LEVEL + 1 && belt() >= 335 => Savanna,
        Forest | BirchGrove if s.height > SEA_LEVEL => {
            let location = belt();
            match location {
                _ if s.height >= 78 && location > 235 => CherryGrove,
                435.. => Jungle,
                ..=-625 => PaleGarden,
                -624..=-350 => DarkForest,
                145..=285 => DappledForest,
                _ => s.biome,
            }
        }
        _ => s.biome,
    };
    s
}

/// Opt in only the new stands. Existing biomes keep their original trees.
pub(super) fn stand(
    generator: crate::Generator,
    column: &mut Column,
    seed: u64,
    [[x0, z0], [ax, az]]: [[i64; 2]; 2],
    (surface, habitat): (Surface, Option<Habitat>),
    h: u64,
    colonies: &mut super::apiary::Colonies,
) -> bool {
    use Biome::*;
    use Block::*;
    // A broad oak covers most of its seven-cell planting grid. Place
    // clustered stands with clearings so crowns can meet without filling
    // every narrow gap with another dense canopy.
    let broad_oak = || match field(seed ^ 0x6d19, ax, az, 26) {
        510.. => 1,
        -125..=509 => 2,
        _ => 5,
    };
    let large_conifer = matches!(
        habitat,
        Some(Habitat::OldGrowthPineTaiga | Habitat::OldGrowthSpruceTaiga)
    ) && (h >> 21).is_multiple_of(6);
    let (sapling, chance, wide) = match surface.biome {
        Taiga if large_conifer => (SpruceSapling, 1, true),
        Savanna if habitat.is_some() && (h >> 35).is_multiple_of(5) => (Sapling, 5, false),
        Savanna => (AcaciaSapling, 5, false),
        DarkForest => (DarkOakSapling, broad_oak(), true),
        PaleGarden => (PaleOakSapling, broad_oak(), true),
        CherryGrove => (CherrySapling, 2, false),
        DappledForest if habitat.is_some() && (h >> 36).is_multiple_of(23) => {
            (SpruceSapling, 2, false)
        }
        DappledForest => (PoplarSapling, 2, false),
        Jungle => (JungleSapling, 1, giant_jungle(h)),
        MangroveSwamp => (MangrovePropagule, 2, false),
        _ => return false,
    };
    let ravine = |x, z| {
        habitat.is_none()
            && field(seed ^ 171, x, z, 180) > 428
            && field(seed ^ 160, x, z, 94).abs() < 65
    };
    if !(h >> 24).is_multiple_of(chance) || ravine(ax, az) {
        return true;
    }
    let y = surface.height;
    if habitat.is_some() && y <= SEA_LEVEL && sapling != MangrovePropagule {
        return true;
    }
    // A 2x2 trunk needs soil under every log, even when only the last
    // corner of its canopy is visible in this column.
    if wide {
        for (x, z) in [(ax + 1, az), (ax, az + 1), (ax + 1, az + 1)] {
            let other = if generator.has_watersheds() {
                let region = crate::climate::watershed(seed, x, z);
                if super::regional::bare(seed, region.habitat, x, z)
                    || super::Caverns::breaches(seed, x, z, &region)
                {
                    return true;
                }
                region.surface
            } else {
                relief(seed, x, z, column.min_y() < 0)
            };
            if (other.height - y).abs() > 1 || other.height <= SEA_LEVEL || ravine(x, z) {
                return true;
            }
        }
    }
    let mangrove = sapling == MangrovePropagule;
    let stem = if mangrove {
        y.max(SEA_LEVEL) + 2 + ((h >> 40) % 3) as i32
    } else {
        y + 1
    };
    let mut tree = Tree::from_sapling(sapling, wide, h).unwrap();
    // Give the pines a high crown above a long clear stem. A spruce
    // retains the lower skirt, including on the far side of a chunk seam.
    let pine = large_conifer && habitat == Some(Habitat::OldGrowthPineTaiga);
    if large_conifer {
        tree.height += ((h >> 29) % 8) as i32 + if pine { 3 } else { 0 };
    } else if habitat.is_some() && sapling == JungleSapling && !wide && jungle_bush(h) {
        tree.height = 2;
    }
    if stem + tree.height >= column.max_y() {
        return true;
    }
    let local = |dx: i32, dz: i32| {
        let x = (ax - x0 + i64::from(dx)) as usize;
        let z = (az - z0 + i64::from(dz)) as usize;
        (x < WIDTH && z < WIDTH).then_some((x, z))
    };
    if mangrove {
        // Root branches fan out from the first log, carry the water they
        // pass through, and become muddy as they enter a soft bank.
        for [dx, dz] in [[0, 0], [1, 0], [0, 1], [-1, 0], [0, -1]] {
            let span = if dx == 0 && dz == 0 { 0 } else { 2 };
            for i in span.min(1)..=span {
                let Some((x, z)) = local(dx * i, dz * i) else {
                    continue;
                };
                let head = stem - 1;
                let depth = if i < span { 0 } else { 8 };
                for level in (head - depth..=head).rev() {
                    let b = column.get(x, level as usize, z);
                    let root = if b == Mud {
                        MuddyMangroveRoots
                    } else if b.is_solid() {
                        break;
                    } else {
                        MangroveRoots.with_waterlogged(b == Water)
                    };
                    column.set(x, level as usize, z, root);
                }
            }
        }
    }
    let emit = |[dx, dy, dz]: [i32; 3], b: Block| {
        if pine && b.natural_leaves() && dy < tree.height - 5 {
            return;
        }
        let Some((x, z)) = local(dx, dz) else { return };
        let level = (stem + dy) as usize;
        let old = column.get(x, level, z);
        // Soil under the low corner of a broad trunk may be one block
        // lower than its northwest anchor.
        if wide && dy == 0 && !column.get(x, level - 1, z).is_solid() {
            column.set(x, level - 1, z, b);
        }
        if old == Air
            || (!b.natural_leaves() && (old.natural_leaves() || !old.is_solid() || old == Grass))
        {
            column.set(x, level, z, b);
        }
    };
    if generator.has_copper_veins() && sapling == PaleOakSapling {
        tree.visit_pale(h, emit);
    } else {
        tree.visit(emit);
    }
    if habitat == Some(Habitat::DappledForest)
        && sapling == PoplarSapling
        && let Some((x, z)) = local(0, 0)
    {
        // Keep the shelf with its supporting stem. If the first side is
        // hidden by a branch or crosses a seam, try the next exposed face.
        for i in 0..=usize::from((h >> 38).is_multiple_of(3)) {
            let y = stem + 1 + 2 * i as i32;
            if column.get_signed(x, y, z) != PoplarLog {
                continue;
            }
            for turn in 0..4 {
                let first = ((h >> (32 + 4 * i)) % 4) as u8;
                let shelf = Block::shelf_mushroom(first + turn, false);
                let [dx, _, dz] = shelf.support().unwrap();
                if let Some((u, v)) = local(-dx, -dz)
                    && column.get_signed(u, y, v) == Air
                {
                    column.set_signed(u, y, v, shelf);
                    break;
                }
            }
        }
    }
    if mangrove || sapling == JungleSapling && tree.height > 2 {
        for [dx, dz] in [[2, 0], [0, 2], [-2, 0], [0, -2]] {
            let Some((x, z)) = local(dx, dz) else {
                continue;
            };
            let mix = hash(h, dx.into(), 1, dz.into());
            let mut level = (stem + tree.height) as usize;
            while level > stem as usize && !column.get(x, level, z).natural_leaves() {
                level -= 1;
            }
            let leaves = if mangrove {
                MangroveLeaves
            } else {
                JungleLeaves
            };
            if column.get(x, level, z) != leaves {
                continue;
            }
            while column.get(x, level - 1, z) == leaves {
                level -= 1;
            }
            let pendant = mangrove && mix.is_multiple_of(2);
            let length = if pendant {
                1
            } else {
                1 + ((mix >> 3) % 4) as usize
            };
            for dy in 1..=length {
                if column.get(x, level - dy, z) != Air {
                    break;
                }
                let hanging = if pendant { HangingPropagule4 } else { Vines };
                column.set(x, level - dy, z, hanging);
            }
        }
    }
    colonies.offer([ax, az], surface.biome, habitat, stem, stem + tree.height);
    true
}
