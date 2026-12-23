use super::{Brush, flight, rim};
use crate::Block::*;

pub(super) fn outpost(b: &mut Brush) {
    // A watchtower with a stone barracks at its base, two timber storeys
    // and a projecting upper walk. Staggered stairs leave a clear landing.
    b.fill([-5, -4, -5], [5, 0, 5], Cobblestone);
    for floor in [0, 4, 8] {
        let wall = if floor == 0 {
            MossyCobblestone
        } else {
            DarkOakPlanks
        };
        b.shell([-5, floor, -5], [5, floor + 4, 5], wall);
        for s in [-1, 1] {
            b.fill([5 * s, floor + 2, -1], [5 * s, floor + 3, 1], IronBars);
            b.fill([-1, floor + 2, 5 * s], [1, floor + 3, 5 * s], IronBars);
        }
        b.fill([-4, floor, -4], [4, floor, 4], BirchPlanks);
        b.set(
            0,
            floor + 1,
            3,
            if floor == 4 {
                CraftingTable
            } else {
                DarkOakLog
            },
        );
        b.set(0, floor + 2, 3, Torch);
    }
    b.fill([-1, 1, -5], [1, 3, -5], Air);
    b.fill([-6, 12, -6], [6, 12, 6], DarkOakPlanks);
    rim(b, [0, 13, 0], 6, 6, Fence);
    for x in [-5, 5] {
        for z in [-5, 5] {
            b.fill([x, 1, z], [x, 15, z], DarkOakLog);
            b.set(x, 14, z, Glowstone);
        }
    }
    for y in 0..=3 {
        b.fill(
            [y - 7, 16 + y, y - 7],
            [7 - y, 16 + y, 7 - y],
            DarkOakPlanks,
        );
        rim(b, [0, 16 + y, 0], 7 - y, 7 - y, SpruceSlab);
    }
    b.fill([-3, 20, -3], [3, 20, 3], SpruceSlab);
    flight(b, [-3, 0, -3], 2, 4, Planks, OakSlab);
    flight(b, [2, 4, 3], 2, -4, Planks, OakSlab);
    flight(b, [-3, 8, -3], 2, 4, Planks, OakSlab);
    b.chest(2, 13, 2);
    let flag = if b.variant() & 1 == 0 {
        RedWool
    } else {
        PurpleWool
    };
    for x in [-4, 4] {
        b.fill([x - 1, 9, -6], [x + 1, 11, -6], flag);
        b.set(x, 10, -6, LightGrayWool);
        b.set(x, 8, -6, flag);
    }
    // A broken holding pen and an archery range flank the tower.
    b.fill([8, -2, -4], [12, 0, 0], Cobblestone);
    for y in 1..=3 {
        rim(b, [10, y, -2], 2, 2, IronBars);
    }
    b.fill([10, 1, -4], [10, 2, -4], Air);
    b.fill([8, 4, -4], [12, 4, 0], SprucePlanks);
    for z in [0, 5] {
        b.fill([-10, -2, z], [-10, 2, z], Log);
        b.fill([-11, 2, z], [-9, 4, z], Wool);
        b.set(-10, 3, z, RedWool);
    }
    b.interior(0, 2, 0);
    b.focus(2, 13, 2);
}

pub(super) fn mansion(b: &mut Brush) {
    b.fill([-15, -5, -12], [15, 0, 12], Cobblestone);
    b.fill([-4, -3, -16], [4, 0, -13], StoneBricks);
    let runner = if b.variant() & 1 == 0 {
        RedCarpet
    } else {
        PurpleCarpet
    };
    // An open central gallery between the timber-framed wings. The top
    // suite is set back from the lower roof to form a walkable terrace.
    for (y, w, d) in [(0, 15, 12), (6, 15, 12), (12, 10, 9)] {
        b.shell([-w, y, -d], [w, y + 6, d], DarkOakPlanks);
        b.fill([1 - w, y, 1 - d], [w - 1, y, d - 1], BirchPlanks);
        rim(b, [0, y, 0], w + 1, d + 1, StoneBricks);
        for s in [-1, 1] {
            for x in -w..=w {
                let mat = if x % 5 == 0 {
                    DarkOakLog
                } else {
                    LightGrayStainedGlassPane
                };
                let (lo, hi) = if x % 5 == 0 { (1, 5) } else { (2, 4) };
                b.fill([x, y + lo, d * s], [x, y + hi, d * s], mat);
            }
            for z in 1 - d..d {
                if z % 4 == 0 {
                    b.fill([w * s, y + 1, z], [w * s, y + 5, z], DarkOakLog);
                } else {
                    b.fill(
                        [w * s, y + 2, z],
                        [w * s, y + 4, z],
                        LightGrayStainedGlassPane,
                    );
                }
            }
            let x = s * 5;
            b.fill([x, y + 1, 1 - d], [x, y + 5, d - 1], DarkOakPlanks);
            for z in [-5, 5] {
                b.fill([x, y + 1, z - 1], [x, y + 3, z + 1], Air);
                b.set(x, y + 4, z, Glowstone);
            }
            b.fill(
                [x.min(s * w) + 1, y + 1, 0],
                [x.max(s * w) - 1, y + 5, 0],
                SprucePlanks,
            );
            b.fill([x + s * 2, y + 1, 0], [x + s * 2, y + 3, 0], Air);
        }
        b.fill([-1, y + 1, 1 - d], [1, y + 1, d - 1], runner);
        for z in [-6, 6] {
            b.set(0, y + 5, z, IronBars);
            b.fill([-1, y + 4, z], [1, y + 4, z], Glowstone);
        }
    }

    // Split the lower staircase around the runner. The return leads
    // directly into the recessed upper landing.
    for x in [-4, 3] {
        flight(b, [x, 0, -5], 2, 6, DarkOakPlanks, DarkOakSlab);
    }
    flight(b, [-1, 6, 5], 3, -6, DarkOakPlanks, DarkOakSlab);
    b.fill([-1, 13, 9], [1, 15, 9], Air);
    // Keep the upper flight free of chandelier fittings.
    b.fill([-1, 16, -6], [1, 17, -6], Air);
    b.fill([-2, 1, -12], [2, 4, -12], Air);
    for x in [-4, 4] {
        b.fill([x, 1, -15], [x, 5, -15], DarkOakLog);
        b.set(x, 4, -15, Glowstone);
    }
    b.fill([-5, 6, -16], [5, 6, -12], DarkOakPlanks);
    b.fill([-2, 7, -12], [2, 9, -12], Air);
    rim(b, [0, 7, -14], 5, 2, Fence);
    b.fill([-2, 7, -12], [2, 7, -12], Air);
    rim(b, [0, 13, 0], 15, 12, DarkOakSlab);
    for h in 0..=5 {
        b.fill(
            [h - 11, 18 + h, h - 10],
            [11 - h, 18 + h, 10 - h],
            DarkOakPlanks,
        );
        rim(b, [0, 18 + h, 0], 11 - h, 10 - h, SpruceSlab);
    }
    b.fill([-1, 18, -1], [1, 23, 1], CyanStainedGlass);
    rooms(b);
    b.interior(0, 2, -8);
    b.focus(8, 14, 7);
}

fn rooms(b: &mut Brush) {
    // Dining room and kitchen.
    b.fill([8, 1, -9], [11, 1, -3], SprucePlanks);
    for z in [-8, -6, -4] {
        for x in [7, 12] {
            b.set(x, 1, z, SpruceSlab);
        }
        b.set(9, 2, z, Torch);
    }
    b.fill([13, 1, 2], [13, 1, 8], StoneBricks);
    b.set(13, 1, 3, Furnace);
    b.set(13, 1, 5, CauldronFull);
    b.set(13, 1, 7, CraftingTable);
    b.chest(12, 1, 9);

    // Storage racks and a dark room off the ground floor.
    for x in [-13, -10, -7] {
        b.fill([x, 1, -9], [x, 3, -5], SpruceLog);
        b.set(x, 4, -5, Cobweb);
    }
    b.set(-10, 1, 7, Spawner);
    b.chest(-13, 1, 9);

    // Bedrooms and workrooms above.
    for s in [-1, 1] {
        for x in [8, 11] {
            b.bed(s * x, 7, -8);
            b.set(s * x, 7, -6, LightGrayCarpet);
        }
        b.fill([s * 13, 7, 2], [s * 13, 9, 9], Bookshelf);
        b.set(s * 10, 7, 5, if s == 1 { EnchantingTable } else { Jukebox });
        b.fill([s * 8, 7, 3], [s * 8, 7, 7], SpruceSlab);
    }
    // A narrow gap behind the top-floor shelves leads to the cache.
    b.fill([6, 13, 2], [8, 16, 2], Bookshelf);
    b.fill([6, 13, 4], [6, 16, 7], Bookshelf);
    b.fill([8, 13, 4], [9, 16, 4], Bookshelf);
    b.fill([8, 13, 7], [9, 13, 7], DarkOakPlanks);
    b.chest(8, 14, 7);
    b.set(9, 14, 7, Torch);
    // A small reading desk in the front study.
    b.fill([7, 13, -7], [9, 13, -7], SprucePlanks);
    b.set(7, 14, -7, Torch);
    b.set(8, 13, -5, SpruceSlab);
    b.fill([9, 13, -4], [9, 15, -2], Bookshelf);
    b.fill([-8, 13, -7], [-8, 13, -3], DarkOakPlanks);
    b.set(-8, 14, -4, BrewingStand);
    b.set(-8, 14, -6, Cauldron);
    b.fill([-9, 13, 4], [-7, 13, 6], BlueCarpet);
    b.set(-8, 13, 5, EnchantingTable);
}
