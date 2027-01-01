use super::{Brush, flight, rim};
use crate::Block::*;

pub(super) fn desert(b: &mut Brush) {
    let accent = if b.variant() & 1 == 0 {
        BlueTerracotta
    } else {
        CyanTerracotta
    };
    b.fill([-11, -4, -11], [11, 0, 11], Sandstone);
    // A skylight runs all the way from the stepped crown to the inlaid floor.
    for y in 1..=11 {
        let r = 12 - y;
        let stone = if y % 3 == 0 {
            CutSandstone
        } else {
            SmoothSandstone
        };
        b.fill([-r, y, -r], [r, y, r], stone);
        // The inner course bears the next step of the roof.
        if r > 1 {
            b.fill([2 - r, y, 2 - r], [r - 2, y, r - 2], Air);
        }
    }
    b.set(0, 11, 0, YellowStainedGlass);
    for d in [-1, 1] {
        for t in [-1, 1] {
            b.set(d, 12, t, SandstoneWall);
            let (x, z) = (d * 4, t * 4);
            b.fill([x, 1, z], [x, 7, z], CutSandstone);
            b.set(x, 1, z, ChiseledSandstone);
            b.set(x, 5, z, Glowstone);
        }
        // The front buttresses echo the floor medallion.
        let x = 5 * d;
        b.fill([x - 1, 1, -11], [x + 1, 7, -9], CutSandstone);
        b.fill([x - 1, 8, -11], [x + 1, 8, -9], RedSandstoneSlab);
        for y in 1..=7 {
            let w = i32::from((3..=5).contains(&y));
            b.fill([x - w, y, -11], [x + w, y, -11], OrangeTerracotta);
        }
        b.set(x, 4, -11, accent);
        b.set(x, 7, -11, ChiseledSandstone);
    }
    for x in -3i32..=3 {
        for z in -3i32..=3 {
            let tile = match x.abs() + z.abs() {
                0 | 2 => accent,
                1 | 3 => OrangeTerracotta,
                _ => ChiseledSandstone,
            };
            b.set(x, 0, z, tile);
        }
    }
    b.fill([-2, 1, -12], [2, 4, -7], Air);
    b.fill([-2, 0, -12], [2, 0, -10], SmoothSandstone);
    b.fill([-2, 5, -11], [2, 5, -8], RedSandstone);
    b.set(0, 5, -11, Glowstone);

    // Four caches ring an open pit. A stepping stone at the
    // north edge lets explorers climb out without mining the explosives.
    b.shell([-8, -7, -4], [6, -1, 9], CutSandstone);
    b.fill([-3, -9, -1], [3, -8, 5], Sandstone);
    b.fill([-2, -8, 0], [2, -7, 4], Air);
    b.fill([-1, -8, 1], [1, -8, 3], Tnt);
    b.set(0, -7, 2, StonePlate);
    b.set(0, -8, 0, ChiseledSandstone);
    for x in [-4, 4] {
        for z in [-2, 6] {
            b.set(x, -2, z, Glowstone);
            b.chest(x, -6, z);
        }
    }
    if b.fields() {
        // A sand drift below the collapsed east edge of the vault. Keep
        // its full width on the intact floor, clear of the TNT and caches.
        let mut sand: [(i32, i32); 9] =
            std::array::from_fn(|i| (3 + i as i32 % 3, 1 + i as i32 / 3));
        sand.sort_unstable_by_key(|&(x, z)| {
            crate::climate::hash(b.variant(), x.into(), -6, z.into())
        });
        let count = 5 + (b.variant() % 3) as usize;
        for (i, (x, z)) in sand.into_iter().enumerate() {
            b.set(x, -6, z, if i < count { DesertPyramidSand } else { Sand });
        }
        let (x, z) = sand[count];
        b.set(x, -5, z, DesertPyramidSand);
    }
    flight(b, [-7, -7, 6], 2, -7, CutSandstone, SandstoneSlab);
    b.interior(0, 2, -3);
    b.focus(0, -8, 2);
}

pub(super) fn jungle(b: &mut Brush) {
    b.fill([-9, -4, -9], [9, 0, 9], Cobblestone);
    // Terraces support an upper sanctuary. Its open arcade is reached from
    // the west stair, while the east one descends to a guarded mosaic.
    for y in 1..=5 {
        let r = 10 - y;
        b.fill(
            [-r, y, -r],
            [r, y, r],
            if y % 2 == 0 {
                MossyCobblestone
            } else {
                StoneBricks
            },
        );
        if y < 5 {
            b.fill([-5, y, -5], [5, y, 5], Air);
        }
    }
    b.fill([-1, 1, -10], [1, 3, -4], Air);
    b.fill([-1, 0, -10], [1, 0, -8], MossyStoneBricks);
    for s in [-1, 1] {
        for z in [-4, 0, 4] {
            b.fill([4 * s, 6, z], [4 * s, 9, z], MossyStoneBricks);
            b.set(4 * s, 7, z, ChiseledStoneBricks);
        }
        b.fill([2 * s, 1, -9], [2 * s, 4, -6], MossyStoneBricks);
        b.set(2 * s, 3, -9, Glowstone);
        b.set(2 * s, 4, -9, ChiseledStoneBricks);
        for x in [-6, 6] {
            b.fill([x, 1, 9 * s], [x, 2, 9 * s], MossBlock);
            b.set(x, 3, 9 * s, Fern);
        }
    }
    b.fill([-5, 9, -5], [5, 9, 5], StoneBricks);
    rim(b, [0, 9, 0], 5, 5, MossyCobblestone);
    b.fill([-3, 10, -3], [3, 10, 3], MossyStoneBricks);
    b.fill([-1, 11, -1], [1, 11, 1], ChiseledStoneBricks);
    b.set(0, 9, 0, Glowstone);
    for i in 0..6 {
        let x = i * 2 - 5;
        let z = if (b.variant() >> i) & 1 == 0 { -5 } else { 5 };
        let length = 1 + (i + 1) % 3;
        b.set(x, 9, z, MossBlock);
        b.fill([x, 9 - length, z], [x, 8, z], Vines);
    }
    b.fill([-1, 6, 2], [1, 6, 3], MossyStoneBricks);
    b.chest(0, 7, 3);
    b.shell([-7, -6, -7], [7, -1, 7], MossyCobblestone);
    b.fill([-1, -6, -2], [1, -6, 2], CyanGlazedTerracotta);
    b.fill([-1, -6, 0], [1, -6, 0], MossyStoneBricks);
    if b.configured_cages() {
        // The undercroft is a dispenser trap, not a monster room.
        b.set(-3, -5, 2, Dispenser);
    } else {
        b.set(-3, -5, 2, Spawner);
        b.set(-3, -5, 4, MossyStoneBricks);
        b.set(-5, -5, 2, MossyStoneBricks);
        b.set(-3, -4, 4, Cobweb);
        b.set(-5, -4, 2, Cobweb);
    }
    b.chest(-5, -5, 5);
    b.set(0, -4, -6, RedstoneTorch);
    b.set(0, -5, -6, ChiseledStoneBricks);
    flight(b, [-4, 0, -4], 2, 5, MossyStoneBricks, MossyStoneBrickSlab);
    b.fill([-5, 5, 6], [-2, 5, 6], MossyStoneBricks);
    b.fill([3, -1, -4], [4, 3, 5], Air);
    flight(b, [3, -6, 6], 2, -6, StoneBricks, StoneBrickSlab);
    b.interior(0, 2, 1);
    b.focus(-3, -5, 2);
}
