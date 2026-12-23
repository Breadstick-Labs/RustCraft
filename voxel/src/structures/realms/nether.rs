use super::{Block::*, Brush};

pub(super) fn bastion(b: &mut Brush) {
    // Two wings shelter a sunken lava court. The gate bridge and
    // the west gallery both reach the treasury without crossing the lava.
    let wing = b.variant() % 4;
    b.fill([-12, 1, -12], [12, 16, 12], Air);
    b.fill([-12, -1, -12], [12, 0, 12], Blackstone);
    b.fill([-5, 0, -5], [5, 0, 5], Lava);
    b.fill([-1, 0, -15], [1, 0, -3], PolishedBlackstoneBricks);
    b.fill([-1, 1, -15], [1, 5, -12], Air);
    b.fill([-9, 0, -1], [2, 0, 1], PolishedBlackstoneBricks);
    b.fill([-2, 0, -3], [2, 0, 2], GildedBlackstone);
    b.fill([-1, 1, 1], [1, 1, 1], GoldBlock);
    b.chest(0, 2, 1);
    b.set(0, 1, 2, Glowstone);
    for s in [-1, 1] {
        let x = s * 12;
        b.fill([x, 0, -11], [x, 7, 11], PolishedBlackstoneBricks);
        b.fill([-12, 1, x], [12, 7, x], PolishedBlackstoneBricks);
        for z in [-10, -5, 0, 5, 10] {
            b.fill([x, 3, z], [x, 5, z], IronBars);
            b.fill([z, 3, x], [z, 5, x], IronBars);
            let col = s * 6;
            b.fill([col, -8, z], [col, 7, z], Basalt);
            b.set(col, 6, z, Glowstone);
            b.set(col, 7, z, ChiseledPolishedBlackstone);
            b.fill([col - 1, -8, z - 1], [col + 1, -2, z + 1], Blackstone);
        }
        for z in [-10, 10] {
            let x = s * 10;
            // One corner has collapsed, leaving only a stump.
            let top = if z < 0 && s == 1 {
                8
            } else {
                13 + ((b.variant() >> (z + 12)) % 3) as i32
            };
            b.fill([x - 2, -8, z - 2], [x + 2, -2, z + 2], Blackstone);
            b.shell(
                [x - 3, 7, z - 3],
                [x + 3, top, z + 3],
                CrackedPolishedBlackstoneBricks,
            );
            for i in [-1, 1] {
                for j in [-1, 1] {
                    b.fill(
                        [x + 3 * i, 7, z + 3 * j],
                        [x + 3 * i, top + 1, z + 3 * j],
                        PolishedBasalt,
                    );
                }
            }
            if top > 8 {
                b.fill(
                    [x - 1, 8, z - 3 * z.signum()],
                    [x + 1, 11, z - 3 * z.signum()],
                    Air,
                );
                b.fill(
                    [x - 1, 9, z + 3 * z.signum()],
                    [x + 1, 10, z + 3 * z.signum()],
                    IronBars,
                );
                b.fill([x + 3 * s, 9, z - 1], [x + 3 * s, 10, z + 1], IronBars);
                b.set(x, top, z, Glowstone);
            }
        }
        b.fill([s * 9 - 3, 7, -7], [s * 9 + 3, 7, 7], PolishedBlackstone);
        b.fill([s * 2, 1, -15], [s * 2, 1, -12], BlackstoneWall);
        b.fill([s * 3, -8, -13], [s * 3, 9, -11], PolishedBasalt);
        b.set(s * 3, 4, -13, GildedBlackstone);
    }
    b.fill([-2, 1, -12], [2, 5, -12], Air);
    b.fill([-3, 6, -13], [3, 6, -11], RedNetherBricks);
    b.set(0, 6, -13, ChiseledPolishedBlackstone);
    b.fill([-6, 7, 8], [6, 7, 11], Blackstone);
    b.fill([-6, 8, 11], [6, 8, 11], BlackstoneWall);
    for x in [-7, 7] {
        b.fill([x, 8, 9], [x, 10, 10], Air);
    }
    // Steps run along the west hall. Cut through the gallery at the top.
    for step in 0..14 {
        let z = step - 7;
        let y = step / 2 + 1;
        b.fill([-10, y + 1, z], [-8, y + 3, z], Air);
        b.fill([-10, 0, z], [-8, y - 1, z], RedNetherBricks);
        b.fill(
            [-10, y, z],
            [-8, y, z],
            if step % 2 == 0 {
                NetherBrickSlab
            } else {
                NetherBricks
            },
        );
    }
    b.fill([-6, 1, 0], [-6, 3, 0], Air);
    b.chest(10, 8, 9);
    match wing {
        0 => {
            b.fill([8, 1, -4], [10, 1, 4], SoulSand);
            b.fill([8, 2, -4], [10, 2, 4], NetherWart);
        }
        1 => {
            for z in [-5, 0, 5] {
                b.fill([8, 1, z], [11, 1, z], NetherFence);
                b.set(11, 2, z, Glowstone);
            }
        }
        2 => {
            b.fill([6, 1, 0], [6, 3, 0], Air);
            b.fill([3, 0, -1], [7, 0, 1], RedNetherBricks);
            b.fill([8, 1, -1], [10, 1, 1], GildedBlackstone);
            b.set(7, 1, 0, BlackstoneSlab);
            b.chest(9, 2, 0);
        }
        _ => {
            for z in [-3, 3] {
                b.set(9, 1, z, Furnace);
                b.set(10, 1, z, CraftingTable);
                b.fill([8, 3, z], [11, 3, z], CrimsonSlab);
            }
        }
    }
    b.interior(0, 2, -6);
    b.focus(0, 2, 1);
}

pub(super) fn fossil(b: &mut Brush) {
    // Calcite gives the old rib bones their pale weathered surface.
    let pairs = 3 + (b.variant() % 3) as i32;
    b.fill([0, 0, -pairs - 2], [0, 0, pairs + 1], Calcite);
    for z in (-pairs..pairs).step_by(2) {
        let width = 4 - z.abs() / 2;
        for s in [-1, 1] {
            for i in 1..=width {
                b.set(s * i, 0, z, Calcite);
            }
            let height = if z == -pairs && s < 0 { 1 } else { width + 1 };
            b.fill([s * width, 1, z], [s * width, height, z], CalcitePillar);
            if height > 1 {
                b.fill(
                    [s * (width - 1), height, z],
                    [s * (width - 1), height + 1, z],
                    Calcite,
                );
            }
        }
    }
    b.fill([-1, 0, pairs], [1, 2, pairs + 2], Calcite);
    b.fill([-1, 1, pairs + 1], [1, 1, pairs + 1], Air);
    b.fill([0, 2, pairs + 1], [0, 3, pairs + 1], CalcitePillar);
    b.interior(0, 2, 0);
    b.focus(0, 2, pairs + 1);
}

pub(super) fn portal(b: &mut Brush, nether: bool) {
    let stone = if nether {
        PolishedBlackstoneBricks
    } else {
        MossyStoneBricks
    };
    let post = if nether { Basalt } else { CrackedStoneBricks };
    for x in -6i32..=6 {
        for z in -6i32..=6 {
            let d = x * x + z * z;
            if d <= 18 || (d <= 36 && (b.variant().rotate_right((d + x + z) as u32) & 1 == 0)) {
                b.fill([x, -3, z], [x, 0, z], Netherrack);
                if d <= 18 {
                    b.fill([x, 1, z], [x, 5, z], Air);
                }
            }
        }
    }
    b.fill([-3, 0, -1], [3, 0, 1], stone);
    b.fill([-3, 1, 0], [-3, 6, 0], post);
    b.fill([-3, 6, 0], [0, 6, 0], stone);
    b.set(-2, 7, 0, GoldBlock);
    b.set(-3, 5, 0, Glowstone);
    b.fill([3, 1, 0], [3, 2, 0], post);
    // Retain the exact repairable 2×3 opening used by portals::ignite.
    b.fill([-1, 0, 0], [2, 0, 0], Obsidian);
    b.fill([-1, 1, 0], [-1, 4, 0], Obsidian);
    b.fill([2, 1, 0], [2, 1 + (b.variant() & 1) as i32, 0], Obsidian);
    b.set(0, 4, 0, Obsidian);
    b.set(4, 0, 2, Netherrack);
    b.set(3, 0, 2, Lava);
    b.set(2, 0, 2, Lava);
    b.chest(-3, 1, -2);
    b.interior(0, 2, 0);
    b.focus(0, 4, 0);
}
