use super::{Block::*, Brush};

pub(super) fn gateway(b: &mut Brush) {
    // Keep the entire landing free, even when the gateway is approached
    // diagonally. The central light marks the transport trigger.
    b.fill([-2, -2, -2], [2, 0, 2], EndStoneBricks);
    b.fill([-2, 1, -2], [2, 3, 2], Air);
    b.fill([-1, 0, -1], [1, 0, 1], Bedrock);
    b.set(0, 0, 0, Glowstone);
    b.fill([-1, 4, -1], [1, 4, 1], Bedrock);
    b.set(0, 5, 0, Bedrock);
    for x in [-2, 2] {
        for z in [-2, 2] {
            b.set(x, 1, z, Obsidian);
            b.set(x, 2, z, Glowstone);
        }
    }
    b.focus(0, 0, 0);
    b.interior(0, 2, 0);
}

pub(super) fn city(b: &mut Brush) {
    b.fill([-5, -6, -5], [5, -1, 5], EndStoneBricks);
    b.shell([-5, 0, -5], [5, 29, 5], EndStoneBricks);
    for i in [-1, 1] {
        for j in [-1, 1] {
            b.fill([i * 5, 0, j * 5], [i * 5, 30, j * 5], CrimsonStem);
            b.set(i * 5, 31, j * 5, Glowstone);
        }
    }
    for y in (0..=24).step_by(6) {
        for s in [-1, 1] {
            b.fill([s * 5, y + 2, -1], [s * 5, y + 4, 1], Glass);
            b.fill([-1, y + 2, s * 5], [1, y + 4, s * 5], Glass);
            b.fill([s * 6, y, -6], [s * 6, y, 6], CrimsonPlanks);
            b.fill([-6, y, s * 6], [6, y, s * 6], CrimsonPlanks);
            for i in [-5, 5] {
                b.set(i, y, s * 6, Glowstone);
                b.set(s * 6, y, i, Glowstone);
            }
        }
        b.fill([-1, y, -1], [1, y + 4, 1], QuartzPillar);
        b.fill([-1, y + 5, -1], [1, y + 5, 1], Glowstone);
    }
    b.fill([-4, 24, -4], [4, 24, 4], EndStoneBricks);
    b.fill([-4, 24, -3], [-3, 24, 2], Air);
    b.fill([-1, 25, -1], [1, 28, 1], Air);
    spiral(b);
    b.fill([-4, 1, -5], [-3, 3, -5], Air);
    b.fill([-4, 1, -7], [-3, 3, -6], Air);
    b.fill([-4, -2, -7], [-3, 0, -6], EndStoneBricks);
    // The winding stair lands at successive bridges on different faces.
    b.fill([4, 6, 3], [11, 6, 4], EndStoneBricks);
    b.fill([5, 7, 3], [5, 9, 4], Air);
    b.fill([3, 18, 4], [4, 18, 11], EndStoneBricks);
    b.fill([3, 19, 5], [4, 21, 5], Air);
    for i in [2, 5] {
        b.fill([6, 7, i], [10, 7, i], CrimsonSlab);
        b.fill([i, 19, 6], [i, 19, 10], CrimsonSlab);
    }
    pavilion(b, [14, 6, 3]);
    b.fill([11, 7, 3], [11, 9, 4], Air);
    pavilion(b, [3, 18, 14]);
    b.fill([3, 19, 11], [4, 21, 11], Air);
    // Spire and observatory.
    b.fill([-3, 29, -3], [3, 29, 3], CrimsonPlanks);
    b.fill([-2, 30, -2], [2, 30, 2], QuartzBricks);
    b.fill([-1, 31, -1], [1, 31, 1], CrimsonPlanks);
    b.set(0, 32, 0, Glowstone);
    b.set(0, 25, 0, EnchantingTable);
    b.chest(2, 25, 2);

    b.fill([-12, 12, -4], [-4, 12, -3], EndStoneBricks);
    b.fill([-5, 13, -4], [-5, 15, -3], Air);
    if b.variant() & 1 == 0 {
        airship(b);
    } else {
        pavilion(b, [-15, 12, -3]);
        b.fill([-12, 13, -4], [-12, 15, -3], Air);
    }
    b.interior(-2, 8, 2);
    b.focus(-12, 12, -3);
}

fn spiral(b: &mut Brush) {
    // Two 24-tread revolutions. Each step is two cells wide, and full
    // blocks under each slab keep the steps continuous from below.
    for step in 1..=48 {
        let face = ((step - 1) / 6) % 4;
        let d = (step - 1) % 6 - 2;
        let y = (step + 1) / 2;
        for r in 3..=4 {
            let (x, z) = match face {
                0 => (d, -r),
                1 => (r, d),
                2 => (-d, r),
                _ => (-r, -d),
            };
            b.set(x, y - 1, z, CrimsonPlanks);
            b.set(
                x,
                y,
                z,
                if step % 2 == 1 {
                    EndStoneBrickSlab
                } else {
                    EndStoneBricks
                },
            );
        }
    }
}

fn pavilion(b: &mut Brush, [x, y, z]: [i32; 3]) {
    b.shell([x - 3, y, z - 3], [x + 3, y + 5, z + 3], EndStoneBricks);
    for s in [-1, 1] {
        b.fill([x + 3 * s, y + 2, z - 1], [x + 3 * s, y + 3, z + 1], Glass);
        b.fill([x - 1, y + 2, z + 3 * s], [x + 1, y + 3, z + 3 * s], Glass);
        for t in [-1, 1] {
            b.fill(
                [x + 3 * s, y - 1, z + 3 * t],
                [x + 3 * s, y + 6, z + 3 * t],
                CrimsonStem,
            );
            b.set(x + 3 * s, y + 7, z + 3 * t, Glowstone);
        }
    }
    b.fill([x - 4, y + 5, z - 4], [x + 4, y + 5, z + 4], CrimsonPlanks);
    b.fill([x - 2, y + 6, z - 2], [x + 2, y + 6, z + 2], QuartzBricks);
    b.fill([x - 2, y - 1, z - 2], [x + 2, y - 1, z + 2], CrimsonPlanks);
    b.fill([x - 1, y - 2, z - 1], [x + 1, y - 2, z + 1], EndStoneBricks);
    b.set(x, y - 3, z, Glowstone);
    b.set(x, y + 5, z, Glowstone);
    b.chest(x - 1, y + 1, z + 1);
}

fn airship(b: &mut Brush) {
    // The berth opens at the middle of the starboard rail.
    for z in -11i32..=5 {
        let width = if z < -7 {
            z + 12
        } else if z > 3 {
            2
        } else {
            3
        };
        b.fill([-15 - width, 12, z], [-15 + width, 12, z], CrimsonPlanks);
        b.fill([-16, 11, z], [-14, 11, z], EndStoneBricks);
        b.set(-15, 10, z, CrimsonStem);
        if !(-4..=-3).contains(&z) {
            b.set(-15 + width, 13, z, QuartzSlab);
        }
        b.set(-15 - width, 13, z, QuartzSlab);
    }
    b.shell([-17, 12, 0], [-13, 16, 4], EndStoneBricks);
    b.fill([-15, 13, 0], [-15, 15, 0], Air);
    b.fill([-16, 14, 4], [-14, 14, 4], Glass);
    b.chest(-16, 13, 3);
    b.set(-14, 13, 3, BrewingStand);
    b.set(-15, 16, 2, Glowstone);
    b.fill([-15, 13, -6], [-15, 24, -6], CrimsonStem);
    b.fill([-20, 22, -6], [-10, 22, -6], SmoothQuartz);
    for y in 16..22 {
        let offset = (y - 16) / 2;
        b.fill([-19 + offset, y, -5], [-11, y, -5], PurpleWool);
        b.set(-16 + offset, y, -5, MagentaWool);
    }
    b.fill([-14, 24, -6], [-12, 24, -6], MagentaWool);
}
