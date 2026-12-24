use super::{Brush, flight, rim};
use crate::Block::*;

pub(super) fn igloo(b: &mut Brush) {
    // Circular cross sections contract into a low snow dome.
    for (y, r) in [24, 24, 23, 17, 10, 3].into_iter().enumerate() {
        for x in -4..=4 {
            for z in -4..=4 {
                let d = x * x + z * z;
                if d <= r {
                    let snow = y == 0 || y == 5 || d > r - 9;
                    b.set(x, y as i32, z, if snow { Snow } else { Air });
                    if y == 0 {
                        b.fill([x, -3, z], [x, -1, z], Snow);
                    }
                }
            }
        }
    }
    b.shell([-2, 0, -8], [2, 3, -3], Snow);
    b.fill([-2, -3, -8], [2, -1, -3], Snow);
    b.fill([-1, 1, -8], [1, 2, -2], Air);
    for x in [-4, 4] {
        b.fill([x, 2, -1], [x, 2, 1], Ice);
    }
    b.fill([-1, 1, -5], [1, 1, -3], LightBlueCarpet);
    b.set(0, 1, 3, Furnace);
    b.set(0, 2, 3, RedstoneTorch);
    b.set(2, 1, 2, CraftingTable);
    b.bed(2, 1, 0);
    b.set(2, 1, 1, LightBlueCarpet);
    b.interior(0, 2, 0);
    if b.variant() & 1 == 0 {
        b.chest(-2, 1, 1);
        b.focus(0, 1, 3);
        return;
    }

    // A return stair leads past an ice window into a basement infirmary.
    b.shell([-5, -8, -6], [5, -3, 6], StoneBricks);
    b.fill([-2, -4, 4], [2, -4, 5], SprucePlanks);
    b.fill([-2, -3, 4], [2, -1, 5], Air);
    b.fill([-2, 0, 4], [2, 0, 5], Snow);
    b.fill([-2, 1, 5], [2, 1, 5], Snow);
    flight(b, [1, -8, -4], 2, 4, SprucePlanks, SpruceSlab);
    flight(b, [-2, -4, 5], 2, -4, SprucePlanks, SpruceSlab);
    b.fill([-4, -7, 2], [-2, -5, 2], IronBars);
    b.fill([-2, -7, 3], [-2, -5, 5], IronBars);
    b.set(-3, -7, 4, InfestedStone);
    b.set(-4, -7, -2, CauldronFull);
    b.set(-4, -7, -1, Planks);
    b.set(-4, -6, -1, BrewingStand);
    b.chest(-3, -7, -3);
    b.set(0, -4, -5, Glowstone);
    b.focus(-4, -6, -1);
}

pub(super) fn hut(b: &mut Brush) {
    // A raised workroom, landing and narrow stair on piles.
    b.shell([-4, 3, -3], [4, 7, 4], SprucePlanks);
    b.fill([-4, 3, -5], [4, 3, -4], Planks);
    b.fill([-1, 4, -3], [1, 6, -3], Air);
    for s in [-1, 1] {
        for z in [-5, -3, 4] {
            b.fill([s * 4, -6, z], [s * 4, if z == -5 { 4 } else { 7 }, z], Log);
        }
        b.fill([s * 4, 5, -1], [s * 4, 5, 2], GlassPane);
        for x in 2..4 {
            b.set(x * s, 4, -5, Fence);
        }
    }
    for h in 0..=3 {
        let r = 5 - h;
        b.fill([-r, 7 + h, -5], [r, 7 + h, 5], DarkOakPlanks);
        for s in [-1, 1] {
            b.fill([r * s, 7 + h, -5], [r * s, 7 + h, 5], SpruceSlab);
        }
    }
    for i in 0..5 {
        let len = 1 + ((b.variant() >> (2 * i)) & 3) as i32;
        b.set(5, 7, i - 2, MossBlock);
        b.fill([5, 7 - len, i - 2], [5, 6, i - 2], Vines);
    }
    for x in [-1, 1] {
        b.fill([x, -6, -9], [x, 0, -9], Log);
    }
    flight(b, [-1, 0, -9], 3, 3, SprucePlanks, SpruceSlab);
    b.set(-3, 4, 3, CraftingTable);
    b.set(-3, 4, 2, CauldronFull);
    b.set(-3, 4, 1, SprucePlanks);
    b.set(-3, 5, 1, BrewingStand);
    b.set(3, 4, 3, Mycelium);
    b.set(3, 5, 3, RedMushroom);
    b.chest(3, 4, -1);
    b.set(0, 6, 3, Glowstone);
    b.interior(0, 5, 0);
    b.focus(-3, 4, 2);
}

pub(super) fn camp(b: &mut Brush) {
    let v = b.variant();
    let cloth = [GreenWool, OrangeWool, CyanWool, RedWool][(v as usize >> 2) & 3];
    let timber = if v & 1 == 0 { Log } else { SpruceLog };
    b.fill([-5, -3, -7], [5, 0, 8], Dirt);
    b.fill([-5, 0, -7], [5, 0, 8], CoarseDirt);
    b.fill([-3, 0, 0], [3, 0, 7], SprucePlanks);
    // Canvas arch with a light stripe above the looping hem.
    for s in [-1, 1] {
        for i in 0..=4 {
            let x = s * (4 - i);
            b.fill([x, 1 + i, 0], [x, 2 + i, 7], cloth);
            b.set(x, 1 + i, 0, Wool);
            b.fill([x, 1, 7], [x, 1 + i, 7], cloth);
        }
        b.fill([s * 4, 1, -1], [s * 4, 2, -1], Fence);
    }
    b.fill([0, 6, -1], [0, 6, 8], timber);
    b.fill([0, 1, 7], [0, 5, 7], timber);
    b.bed(1, 1, 4);
    b.fill([-2, 1, 2], [-1, 1, 4], GrayCarpet);
    b.chest(-1, 1, 6);
    b.set(-2, 1, 6, CraftingTable);
    b.set(0, 5, -1, Glowstone);
    rim(b, [0, 1, -4], 1, 1, CobblestoneSlab);
    b.set(0, 0, -4, Glowstone);
    b.set(0, 1, -4, CopperGrate);
    b.fill([-3, 1, -5], [-3, 1, -3], timber);
    b.fill([3, 1, -5], [3, 1, -3], SpruceSlab);
    // One cache may be hidden under a cracked tile next to the hearth.
    if (v >> 4) % 8 < 3 {
        b.set(2, 0, -4, CrackedStoneBricks);
        b.set(2, -1, -4, Air);
        b.chest(2, -2, -4);
    }
    b.interior(0, 2, 3);
    b.focus(0, 1, -4);
}
