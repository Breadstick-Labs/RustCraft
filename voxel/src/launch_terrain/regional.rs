//! Regional surface and underground details. Everything is a function of
//! signed world coordinates. Neighboring columns may be generated in any order.
use crate::climate::SEA_LEVEL;
use crate::climate::{Habitat, field, hash};
use crate::{Block, Column};
use Block::*;
use Habitat::*;

pub(super) fn cold(h: Habitat) -> bool {
    matches!(
        h,
        SnowyTaiga
            | SnowyBeach
            | SnowyPlains
            | IceSpikes
            | SnowySlopes
            | Grove
            | FrozenRiver
            | FrozenOcean
            | DeepFrozenOcean
            | FrozenPeaks
            | JaggedPeaks
    )
}

/// Evaluate the anchor's crust even when only the crown reaches this chunk.
/// Soft snow pockets and bare rock cannot hold a trunk.
pub(super) fn bare(seed: u64, h: Habitat, x: i64, z: i64) -> bool {
    matches!(
        h,
        Grove
            | WindsweptGravellyHills
            | WindsweptSavanna
            | OldGrowthPineTaiga
            | OldGrowthSpruceTaiga
    ) && matches!(
        crust(h, field(seed ^ 0xdf68, x, z, 11), 0),
        Some(PowderSnow | Stone | Gravel | MossyCobblestone)
    )
}

pub(super) fn crust(h: Habitat, noise: i32, patch: u64) -> Option<Block> {
    Some(match h {
        Beach | SnowyBeach => Sand,
        StonyShore | StonyPeaks => {
            if noise > 540 {
                Gravel
            } else {
                Stone
            }
        }
        WindsweptGravellyHills if noise > -440 => Gravel,
        WindsweptSavanna if noise > 390 => Stone,
        WindsweptSavanna if noise < -270 => CoarseDirt,
        DappledForest if noise > 425 => CoarseDirt,
        OldGrowthPineTaiga | OldGrowthSpruceTaiga if noise > 737 => MossyCobblestone,
        OldGrowthPineTaiga | OldGrowthSpruceTaiga if noise > -365 => {
            if patch.is_multiple_of(5) {
                CoarseDirt
            } else {
                Podzol
            }
        }
        Badlands | ErodedBadlands => RedSand,
        WoodedBadlands => {
            if noise < 0 {
                CoarseDirt
            } else {
                Grass
            }
        }
        SnowySlopes | Grove if noise < -660 => PowderSnow,
        JaggedPeaks if noise > 200 => Stone,
        IceSpikes | SnowySlopes | JaggedPeaks | Grove => Snow,
        FrozenPeaks => {
            if noise > 100 {
                PackedIce
            } else {
                Snow
            }
        }
        FrozenOcean | DeepFrozenOcean | ColdOcean | DeepColdOcean | DeepOcean | Ocean
            if noise < 300 =>
        {
            Gravel
        }
        River | FrozenRiver if noise < -455 => Clay,
        River | FrozenRiver if noise > 245 => Gravel,
        _ => return None,
    })
}

pub(super) fn strata(y: i32, bend: i32) -> Block {
    match (y + bend / 220).rem_euclid(21) {
        1 | 4 | 5 => OrangeTerracotta,
        11 => WhiteTerracotta,
        13..=14 => RedTerracotta,
        15 => BrownTerracotta,
        19 => YellowTerracotta,
        _ => Terracotta,
    }
}

pub(super) fn flowers(h: Habitat, patch: u64, noise: i32) -> Option<Block> {
    match h {
        Meadow | FlowerForest if patch.is_multiple_of(4) => Some(match noise {
            ..=-560 => LilyOfTheValley,
            -559..=-285 => Cornflower,
            -284..=-95 => OxeyeDaisy,
            -94..=100 => Poppy,
            101..=340 => AzureBluet,
            341..=520 => Flower,
            _ => Allium,
        }),
        Swamp if patch.is_multiple_of(36) => Some(BlueOrchid),
        CherryGrove if patch.is_multiple_of(4) => Some(petals(PinkPetals, patch)),
        BirchForest | OldGrowthBirchForest | Meadow if patch.is_multiple_of(9) && noise > -120 => {
            Some(petals(Wildflowers, patch))
        }
        Forest | BirchForest | OldGrowthBirchForest | DarkForest if patch.is_multiple_of(87) => {
            Some(LilyOfTheValley)
        }
        Taiga | OldGrowthPineTaiga | OldGrowthSpruceTaiga if patch.is_multiple_of(12) => Some(Fern),
        _ => None,
    }
}

fn petals(flower: Block, draw: u64) -> Block {
    flower.flower_patch((draw >> 15) as u8, 1 + ((draw >> 23) % 4) as u8)
}

/// Narrow leads interrupt the frozen shelf. The tallest compression ridges
/// have a blue core and a snow cap. Leave the bed and its ores intact.
pub(super) fn floe(
    column: &mut Column,
    [x, z]: [usize; 2],
    bed: i32,
    seed: u64,
    [wx, wz]: [i64; 2],
    deep: bool,
) {
    let shelf = field(seed ^ 0x109a, wx, wz, 31);
    let fracture = field(seed ^ 0x3803, wx, wz, 10);
    let ridge = shelf + fracture / 2;
    if ridge < 735 {
        if deep || shelf + fracture / 3 < -495 {
            column.set_signed(x, SEA_LEVEL, z, Water);
        }
        return;
    }
    let crest = SEA_LEVEL + 1 + (ridge - 735) / 135;
    let keel = (SEA_LEVEL - (crest - SEA_LEVEL) * 2).max(bed + 1);
    for y in keel..=crest {
        let layer = if y == crest {
            Snow
        } else if ridge > 1080 && (SEA_LEVEL - 2..=SEA_LEVEL).contains(&y) {
            BlueIce
        } else {
            PackedIce
        };
        column.set_signed(x, y, z, layer);
    }
}

/// Spires taper towards a jittered peak. Evaluate the one anchor covering
/// this point, keeping its entire footprint inside the same spacing cell.
pub(super) fn spire(seed: u64, x: i64, z: i64) -> i32 {
    let cell = hash(seed ^ 0xb157, x.div_euclid(13), 0, z.div_euclid(13));
    let dx = x.rem_euclid(13) - 4 - (cell % 5) as i64;
    let dz = z.rem_euclid(13) - 4 - ((cell >> 8) % 5) as i64;
    let r = dx * dx + dz * dz;
    (10 + ((cell >> 20) % 12) as i32 - 5 * r as i32).max(0)
}

/// Let the local water table cut gently across the gallery. Keep the
/// transition from deep rock to stone undisturbed.
pub(super) struct Basin {
    mid: i32,
    radius: i32,
    water: i32,
}

impl Basin {
    pub(super) fn new(seed: u64, x: i64, z: i64) -> Self {
        let size = field(seed ^ 0xac61, x, z, 49);
        let mid = -31 + field(seed ^ 0xd089, x, z, 79) / 110;
        let radius = (size - 320) / 53;
        let water = -32 + field(seed ^ 0xb492, x, z, 160) / 190;
        Self { mid, radius, water }
    }
    pub(super) fn fill(&self, y: i32) -> Option<Block> {
        if (y - self.mid).abs() > self.radius {
            None
        } else if y <= self.water {
            Some(Water)
        } else {
            Some(Air)
        }
    }
}

pub(super) fn ice_spire(column: &mut Column, [x, z]: [usize; 2], ground: i32, spire: i32) {
    for y in ground + 1..=ground + spire {
        column.set_signed(x, y, z, PackedIce);
    }
}
