//! Ground cover on the finished woodland floor. Only single-block fruit
//! can grow over a buried landmark. Surface reservations stay clear.
use crate::climate::{Habitat, SEA_LEVEL, field, hash, watershed};
use crate::{Block, Column};
use Block::*;
use Habitat::*;

fn shore(seed: u64, wx: i64, wz: i64) -> bool {
    [(0, 1), (1, 0), (0, -1), (-1, 0)]
        .into_iter()
        .any(|(dx, dz)| {
            let bank = watershed(seed, wx + dx, wz + dz);
            bank.surface.height < SEA_LEVEL
                && !matches!(bank.habitat, FrozenRiver | FrozenOcean | DeepFrozenOcean)
        })
}

pub(super) fn plant(
    seed: u64,
    [wx, wz]: [i64; 2],
    col: &mut Column,
    [x, z]: [usize; 2],
    reserve: i64,
    roof: Option<i32>,
) {
    let draw = hash(seed ^ 0x53d7, wx, 0, wz);
    if !draw.is_multiple_of(5) {
        return;
    }
    let region = watershed(seed, wx, wz);
    let h = region.habitat;
    let floor = region.surface.height;
    if roof.is_some_and(|top| floor <= top) {
        return;
    }
    let y = floor + 1;
    let soil = col.get_signed(x, floor, z);
    if !matches!(soil, Grass | CoarseDirt | Podzol | Mud | Dirt) {
        return;
    }
    let target = col.get_signed(x, y, z);
    if target != Air && !(h == SnowyTaiga && target == SnowLayer) {
        return;
    }
    let patch = field(seed ^ 0x1f9b, wx, wz, 7);
    let rare = field(seed ^ 0xc0b5, wx, wz, 24);
    let berries = if h == SnowyTaiga { 870 } else { 660 };
    let roll = draw >> 17;
    if roof.is_none()
        && h == DappledForest
        && roll.is_multiple_of(12)
        && wx.abs().max(wz.abs()) > reserve + 5
    {
        // Reject a whole trunk if it would hang over a drop, cross a
        // reservation or intersect another plant. The local footprint
        // also guarantees a neighboring column never sees half a log.
        let along_x = roll & 64 != 0;
        let log = if along_x { PoplarLogX } else { PoplarLogZ };
        let length = 3 + ((roll >> 20) % 3) as usize;
        let span = (0..length).map(|i| if along_x { (x + i, z) } else { (x, z + i) });
        if span.clone().all(|(a, b)| {
            a < crate::WIDTH
                && b < crate::WIDTH
                && matches!(col.get_signed(a, floor, b), Grass | CoarseDirt)
                && col.get_signed(a, y, b) == Air
                && watershed(seed, wx + (a - x) as i64, wz + (b - z) as i64).habitat
                    == DappledForest
        }) {
            for (a, b) in span {
                col.set_signed(a, y, b, log);
            }
            return;
        }
    }
    let plant = match h {
        Swamp if patch > 535 || floor == SEA_LEVEL && shore(seed, wx, wz) => FireflyBush,
        MangroveSwamp if soil != Mud && patch > 525 => DeadBush,
        _ if floor == SEA_LEVEL && patch > 140 && shore(seed, wx, wz) => FireflyBush,
        BambooJungle | Jungle if patch > 585 && roll.is_multiple_of(3) => Melon,
        SparseJungle if patch > 745 && roll.is_multiple_of(6) => Melon,
        Taiga | OldGrowthPineTaiga | OldGrowthSpruceTaiga | SnowyTaiga => match patch {
            430.. if rare > berries => SweetBerryBush3,
            355.. => LargeFern,
            ..=-480 if soil == Podzol => {
                if roll.is_multiple_of(4) {
                    RedMushroom
                } else {
                    BrownMushroom
                }
            }
            -90.. if soil != Grass => Fern,
            _ => return,
        },
        Forest | DarkForest | FlowerForest | BirchForest | OldGrowthBirchForest if patch > 493 => {
            match rare {
                ..=-275 => RoseBush,
                -274..=270 => Lilac,
                _ => Peony,
            }
        }
        CherryGrove | Plains | SunflowerPlains | Meadow if patch > 377 => DoubleTallGrass,
        Savanna | SavannaPlateau if patch > 135 => DoubleTallGrass,
        Jungle | SparseJungle | BambooJungle if patch > 108 => Fern,
        Jungle | SparseJungle | BambooJungle | Savanna | SavannaPlateau | WindsweptSavanna
            if patch < -180 =>
        {
            GrassTuft
        }
        DappledForest | DarkForest
            if patch < -405
                && (y + 1..=y + 9)
                    .filter(|&i| col.get_signed(x, i, z).natural_leaves())
                    .count()
                    >= 3 =>
        {
            BrownMushroom
        }
        _ if soil == Grass
            && !matches!(h, CherryGrove | DappledForest | MangroveSwamp | Meadow)
            && rare < -835
            && patch < -530
            && roll.is_multiple_of(6) =>
        {
            Pumpkin
        }
        _ => return,
    };
    if roof.is_some() && !matches!(plant, Melon | Pumpkin | SweetBerryBush3) {
        return;
    }
    if let Some(([_, top, _], upper)) = plant.meadow_partner([0, y, 0]) {
        if !col.contains_y(top) || col.get_signed(x, top, z) != Air {
            return;
        }
        col.set_signed(x, top, z, upper);
    }
    col.set_signed(x, y, z, plant);
}
