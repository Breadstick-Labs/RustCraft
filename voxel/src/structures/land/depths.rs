use super::{Brush, flight, rim};
use crate::Block::*;

pub(super) fn city(b: &mut Brush) {
    // Carve a high vault above the avenue. Lower side roofs hold the
    // crumbling courts. Leave the native rock enclosing the perimeter.
    b.fill([-21, -1, -21], [21, 0, 21], Deepslate);
    b.fill([-21, 1, -21], [21, 9, 21], Air);
    b.fill([-15, 10, -14], [15, 14, 18], Air);
    b.fill([-10, 15, -8], [10, 18, 13], Air);
    for s in [-1, 1] {
        b.fill([s * 4, 0, -20], [s * 4, 0, 18], PolishedDeepslate);
        b.fill([s * 3, 0, -20], [s * 3, 0, 18], CyanWool);
        b.fill([s * 5, 0, -20], [s * 5, 0, 18], Water);
        for z in [-16, -5, 6, 17] {
            b.fill([s * 4, 1, z], [s * 4, 5, z], DeepslateBricks);
            b.set(s * 4, 4, z, OxidizedCopperGrate);
            b.set(s * 4, 5, z, Glowstone);
            b.set(s * 4, 6, z, DeepslateTileSlab);
        }
        for z in [-12, 1, 12] {
            let x = 13 * s;
            let len = if z == 1 { 5 } else { 4 };
            let [a, c] = [x.min(0), x.max(0)];
            b.fill([a, 0, z - 1], [c, 0, z + 1], GrayWool);
            rim(b, [x, 1, z], 6, len, DeepslateBricks);
            b.fill([x - s * 6, 1, z - 1], [x - s * 6, 1, z + 1], Air);
            for d in [-1, 1] {
                b.fill(
                    [x + 6 * s, 2, z + d * len],
                    [x + 6 * s, 6, z + d * len],
                    CrackedDeepslateTiles,
                );
                b.fill(
                    [x - 5, 2, z + d * len],
                    [x + 5, 3, z + d * len],
                    DeepslateBricks,
                );
                let h = 3 + ((b.variant() >> (z + 12)) & 3) as i32;
                b.fill(
                    [x - 6 * s, 2, z + d * len],
                    [x - 6 * s, h, z + d * len],
                    ChiseledDeepslate,
                );
                if d == s {
                    b.fill(
                        [x - 3, 4, z + d * len],
                        [x + 3, 4, z + d * len],
                        DeepslateBrickSlab,
                    );
                }
            }
            b.fill([x + 4 * s, 1, z - 2], [x + 4 * s, 1, z + 2], DeepslateTiles);
            b.set(
                x + 4 * s,
                2,
                z,
                if z == 1 {
                    ChiseledDeepslate
                } else {
                    CyanGlazedTerracotta
                },
            );
            if z == 1 {
                b.set(x, 1, z, Spawner);
            } else {
                b.chest(x + 4 * s, 2, z + s);
            }
        }
    }
    // An inert arch rises from a raised dais, with its own colour
    // and profile so it cannot be mistaken for a traversable portal.
    b.fill([-8, 1, 4], [8, 2, 10], DeepslateTiles);
    flight(
        b,
        [-2, 0, 0],
        5,
        2,
        PolishedDeepslate,
        PolishedDeepslateSlab,
    );
    flight(
        b,
        [-2, 0, 14],
        5,
        -2,
        PolishedDeepslate,
        PolishedDeepslateSlab,
    );
    for s in [-1, 1] {
        let x = 6 * s;
        b.fill([x - 1, 3, 6], [x + 1, 12, 8], PolishedDeepslate);
        b.fill([x, 4, 6], [x, 11, 6], OxidizedCopper);
        b.set(x, 5, 6, Glowstone);
        b.set(x, 10, 6, Glowstone);
        b.fill([x - 2, 12, 5], [x + 2, 12, 9], ChiseledDeepslate);
        b.fill([x - 1, 13, 6], [x + 1, 15, 8], DeepslateBricks);
        b.set(x, 16, 7, OxidizedCopper);
    }
    b.fill([-5, 12, 6], [5, 14, 8], DeepslateTiles);
    b.fill([-3, 13, 6], [3, 13, 6], OxidizedCopper);
    b.set(0, 13, 6, Glowstone);
    b.set(0, 3, 7, ChiseledDeepslate);
    b.interior(0, 3, -7);
    b.focus(0, 13, 6);
}

pub(super) fn trail(b: &mut Brush) {
    let accent = if b.variant() & 1 == 0 {
        CyanGlazedTerracotta
    } else {
        YellowGlazedTerracotta
    };
    // Narrow sunken road with a kiln on one side, collapsed workshop
    // opposite, and a partially filled tower emerging above the surface.
    b.fill([-3, -10, -13], [3, -8, 13], StoneBricks);
    b.fill([-2, -7, -13], [2, -4, 13], Air);
    for z in -12i32..=12 {
        b.set(
            0,
            -8,
            z,
            if z % 3 == 0 {
                CrackedStoneBricks
            } else {
                Cobblestone
            },
        );
    }
    for s in [-1, 1] {
        let x = s * 8;
        b.shell([x - 4, -8, -2], [x + 4, -3, 6], Terracotta);
        b.fill([x.min(0), -7, 1], [x.max(0), -5, 3], Air);
        b.fill([x - 3, -8, -1], [x + 3, -8, 5], Bricks);
        for z in [-2, 6] {
            b.fill([x - 4, -5, z], [x + 4, -5, z], accent);
        }
        b.fill([x + 2 * s, -7, -1], [x + 2 * s, -6, 1], CoarseDirt);
        b.set(x + 2 * s, -5, 0, Gravel);
        b.chest(x + s, -7, 5);
    }
    b.fill([8, -7, -1], [10, -4, 1], Bricks);
    b.set(9, -7, 1, Furnace);
    b.set(9, -6, 1, CopperGrate);
    b.set(9, -5, 1, Glowstone);
    b.fill([-11, -7, 4], [-10, -7, 5], Bricks);
    b.set(-10, -7, 5, CraftingTable);
    b.set(-11, -6, 4, Cobweb);
    // A gapped parapet marks the excavation. The winding stair is
    // narrowed at its foot by a small gravel fall.
    b.shell([-4, -8, 6], [4, 2, 13], OrangeTerracotta);
    b.fill([-1, -7, 6], [1, -5, 6], Air);
    b.fill([-1, 1, 6], [1, 3, 9], Air);
    for y in [-6, -2, 1] {
        for x in [-4, 4] {
            b.fill([x, y, 6], [x, y, 13], accent);
        }
    }
    b.fill([-3, 2, 7], [3, 2, 12], Air);
    for x in -4i32..=4 {
        let h = 3 + ((b.variant() >> (x + 4)) % 3) as i32;
        b.fill(
            [x, 3, 13],
            [x, h, 13],
            if x % 2 == 0 { accent } else { Terracotta },
        );
    }
    b.fill([-3, -4, 11], [3, -4, 12], Bricks);
    flight(b, [-3, -8, 4], 2, 4, Bricks, BrickSlab);
    flight(b, [2, -4, 11], 2, -4, Bricks, BrickSlab);
    b.set(-3, -7, 3, Gravel);
    b.interior(0, -6, 2);
    b.focus(9, -7, 1);
}

pub(super) fn trial(b: &mut Brush) {
    // Corridor, vaulted atrium, observation gallery and two linked arenas.
    b.shell([-4, 0, -19], [4, 6, -8], PolishedTuff);
    b.shell([-8, 0, -9], [8, 11, 9], TuffBricks);
    b.shell([-4, 0, 8], [4, 6, 17], PolishedTuff);
    b.fill([-2, 1, -19], [2, 4, -8], Air);
    b.fill([-2, 1, 8], [2, 4, 9], Air);
    b.fill([-1, 0, -18], [1, 0, 16], OxidizedCutCopper);
    for z in [-16, -11, 12, 16] {
        b.fill([-3, 5, z], [3, 5, z], CutCopper);
        b.set(0, 5, z, Glowstone);
        for x in [-3, 3] {
            b.fill([x, 1, z], [x, 4, z], ChiseledTuff);
        }
    }
    for s in [-1, 1] {
        let x = 13 * s;
        b.shell([x - 6, 0, -6], [x + 6, 9, 6], TuffBricks);
        b.fill([x - 5, 0, -5], [x + 5, 0, 5], PolishedTuff);
        b.fill([x - 2, 0, -2], [x + 2, 0, 2], CutCopper);
        b.fill([7 * s, 1, -2], [7 * s, 5, 2], Air);
        b.fill([8 * s, 1, -2], [8 * s, 5, 2], Air);
        let band = if s == 1 {
            WaxedCutCopper
        } else {
            WaxedOxidizedCutCopper
        };
        for y in [6, 8] {
            rim(b, [x, y, 0], 6, 6, band);
        }
        for dx in [-4, 4] {
            for z in [-4, 4] {
                b.fill([x + dx, 1, z], [x + dx, 8, z], ChiseledTuffBricks);
                b.set(x + dx, 6, z, Glowstone);
                b.set(x + dx, 5, z, CopperGrate);
            }
        }
        b.set(x, 1, 0, Spawner);
        if (b.variant() & 1 == 0) == (s == 1) {
            b.set(x, 1, 3, ChiseledTuff);
            b.set(x + 3 * s, 1, 0, ChiseledTuff);
            b.set(x, 2, 3, Cobweb);
            b.set(x + 3 * s, 2, 0, Cobweb);
        }
        b.chest(x + 5 * s, 1, 0);
        b.fill([s * 6, 1, -7], [s * 6, 10, -7], WeatheredCutCopper);
        b.fill([s * 6, 1, 7], [s * 6, 10, 7], WeatheredCutCopper);
        flight(b, [s * 5 - 1, 0, -4], 2, 5, TuffBricks, TuffBrickSlab);
    }
    b.fill([-6, 5, 6], [6, 5, 7], OxidizedCutCopper);
    b.fill([-3, 6, 6], [2, 6, 6], CopperBars);
    b.chest(0, 6, 7);
    for x in [-2, 2] {
        b.fill([x, 6, 0], [x, 10, 0], CopperBars);
    }
    b.fill([-2, 5, 0], [2, 5, 0], CopperGrate);
    b.set(0, 5, 0, Glowstone);
    b.interior(0, 2, -4);
    b.focus(13, 1, 0);
}
