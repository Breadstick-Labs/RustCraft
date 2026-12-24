//! Smaller landforms and the village kit. A common well and four roads
//! connect houses to working plots, even after a quarter-turn.
use super::{Brush, Kind, Kind::*};
use crate::Block::{self, *};

mod geode;

pub(super) fn build(b: &mut Brush, k: Kind) {
    match k {
        k if k.village() => village(b, k),
        DesertWell => {
            well(b, Sandstone);
            b.interior(0, 1, 0);
            b.focus(0, 0, 0);
        }
        Fossil => {
            let length = 4 + (b.variant() % 4) as i32;
            b.fill([-length, 2, 0], [length, 2, 0], CalcitePillarX);
            for x in (-length..=length).step_by(2) {
                let w = 2 + (length - x.abs()) / 3;
                b.fill([x, 2, -w], [x, 2, w], CalcitePillarZ);
                for z in [-w, w] {
                    b.fill([x, -1, z], [x, 1, z], CalcitePillar);
                }
                if x % 3 == 0 {
                    b.set(x, 2, 0, CoalOre);
                }
            }
            b.interior(0, 0, 1);
            b.focus(0, 2, 0);
        }
        Geode if b.trials() => geode::build(b),
        Geode => {
            for x in -6..=6 {
                for y in -6..=6 {
                    for z in -6..=6 {
                        let d = x * x + y * y + z * z;
                        let mat = match d {
                            0..=12 => Air,
                            13..=18 if (x * y + z) % 4 == 0 => PurpleStainedGlass,
                            13..=18 => Air,
                            19..=24 => PurpleTerracotta,
                            25..=32 => Calcite,
                            33..=40 => Deepslate,
                            _ => continue,
                        };
                        b.set(x, y, z, mat);
                    }
                }
            }
            b.fill([-1, -1, -6], [0, 0, -3], Air);
            b.set(0, -3, 0, PurpleStainedGlass);
            b.interior(0, 0, 0);
            b.focus(0, -3, 0);
        }
        Iceberg => {
            let height = 11 + (b.variant() % 9) as i32;
            for y in -5..=height {
                let r = if y < 0 {
                    10 + y / 2
                } else {
                    10 - y * 8 / height
                };
                for x in -r..=r {
                    for z in -r..=r {
                        let d = x * x + z * z + z * x / 2;
                        if d <= r * r && (d >= 6 || y >= height - 4 || y < 0) {
                            b.set(
                                x,
                                y,
                                z,
                                if y == height || y >= 0 && d > (r - 1) * (r - 1) {
                                    Snow
                                } else {
                                    Ice
                                },
                            );
                        }
                    }
                }
            }
            b.fill([-1, 0, -10], [1, 3, 0], Air);
            b.interior(0, 2, 0);
            b.focus(0, height - 1, 0);
        }
        _ => unreachable!("unknown feature {k:?}"),
    }
}

fn well(b: &mut Brush, stone: Block) {
    b.fill([-2, -2, -2], [2, 0, 2], stone);
    b.fill([-1, -1, -1], [1, 0, 1], Water);
    for x in [-2, 2] {
        for z in [-2, 2] {
            b.fill([x, 1, z], [x, 3, z], stone);
        }
    }
    b.fill([-2, 4, -2], [2, 4, 2], Slab);
    b.fill([-1, 4, -1], [1, 4, 1], stone);
    b.set(0, 5, 0, Slab);
}

fn village(b: &mut Brush, k: Kind) {
    let (wall, trim, roof) = match k {
        DesertVillage => (Sandstone, OrangeTerracotta, Sandstone),
        SavannaVillage => (AcaciaPlanks, Log, OrangeTerracotta),
        TaigaVillage => (SprucePlanks, Log, DarkOakPlanks),
        SnowyVillage => (SprucePlanks, Cobblestone, Snow),
        AbandonedVillage => (Planks, MossyCobblestone, DarkOakPlanks),
        _ => (Planks, Log, Cobblestone),
    };
    // Occupied village paths double as villager spawn markers.
    let path = if k == AbandonedVillage {
        MossyCobblestone
    } else {
        Gravel
    };
    for i in [-1, 0, 1] {
        b.fill([-22, 0, i], [22, 0, i], path);
        b.fill([i, 0, -22], [i, 0, 22], path);
    }
    well(
        b,
        if k == DesertVillage {
            Sandstone
        } else {
            Cobblestone
        },
    );
    for (n, (x, z)) in [
        (-9_i32, -10_i32),
        (9, 9),
        (-9, 10),
        (9, -10),
        (-18, 8),
        (18, -8),
    ]
    .into_iter()
    .enumerate()
    {
        if n >= 4 && b.variant() & (1 << (n + 2)) == 0 {
            continue;
        }
        let sign = z.signum();
        let door = z - 3 * sign;
        b.fill([x - 1, 0, 0.min(door)], [x + 1, 0, 0.max(door)], path);
        b.shell([x - 3, 0, z - 3], [x + 3, 4, z + 3], wall);
        b.fill([x - 3, 0, z - 3], [x + 3, 0, z + 3], Cobblestone);
        for dx in [-3, 3] {
            for dz in [-3, 3] {
                b.fill([x + dx, 1, z + dz], [x + dx, 4, z + dz], trim);
            }
            b.fill([x + dx, 2, z - 1], [x + dx, 2, z + 1], GlassPane);
        }
        b.fill([x, 1, door], [x, 2, door], Air);
        b.fill(
            [x - 1, 2, z + 3 * sign],
            [x + 1, 2, z + 3 * sign],
            GlassPane,
        );
        if k == DesertVillage {
            b.fill([x - 3, 4, z - 3], [x + 3, 4, z + 3], roof);
            for dx in [-3, 3] {
                for dz in [-3, 3] {
                    b.set(x + dx, 5, z + dz, trim);
                }
            }
        } else {
            for h in 0..=4 {
                for dx in [-4 + h, 4 - h] {
                    b.fill([x + dx, 4 + h, z - 4], [x + dx, 4 + h, z + 4], roof);
                }
                if h > 0 && h < 4 {
                    for dz in [-3, 3] {
                        b.fill([x - 3 + h, 4 + h, z + dz], [x + 3 - h, 4 + h, z + dz], wall);
                    }
                }
            }
        }
        b.set(
            x - 2,
            1,
            z + sign,
            if n == 0 {
                Stonecutter
            } else if n == 1 {
                Bookshelf
            } else {
                CraftingTable
            },
        );
        b.set(x + 2, 1, z + 2 * sign, Furnace);
        if n < 2 {
            b.chest(x + 2, 1, z);
        }
        if k == AbandonedVillage {
            b.set(x - 2, 2, z + sign, Cobweb);
            b.set(x, 2, door, Cobweb);
            b.set(x + 3, 2, z, Air);
            b.set(x, 8, z, Air);
        } else {
            b.door(x, 1, door, sign < 0);
            b.bed(x + 1, 1, z + 1);
            b.set(x, 3, z, Glowstone);
        }
    }
    for (x, z) in [(8, 17), (-8, -17)] {
        b.fill([x - 4, 0, z - 2], [x + 4, 0, z + 2], Log);
        b.fill([x - 3, 0, z - 1], [x + 3, 0, z + 1], Farmland);
        b.fill([x - 3, 0, z], [x + 3, 0, z], Water);
        for dz in [-1, 1] {
            b.fill([x - 3, 1, z + dz], [x + 3, 1, z + dz], Wheat);
        }
    }
    b.focus(-11, 1, -11);
    b.interior(-9, 2, -9);
}
