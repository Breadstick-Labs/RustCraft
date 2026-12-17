//! Local coordinates. The center of the lot is (0, 0) at the players' feet.
use super::*;
use Block::*;

impl Scene {
    pub(super) fn set(&mut self, x: i32, y: i32, z: i32, material: Block) {
        let p = self.origin + IVec3::new(x, y, z);
        self.world.set(p.x, p.y, p.z, material);
    }

    fn meadow(&mut self, rx: i32, rz: i32, check: &mut dyn FnMut() -> Result<()>) -> Result<()> {
        for x in -rx..=rx {
            check()?;
            for z in -rz..=rz {
                for y in -10..=20 {
                    self.set(
                        x,
                        y,
                        z,
                        match y {
                            ..=-2 => Dirt,
                            -1 => Grass,
                            _ => Air,
                        },
                    );
                }
                let noise =
                    (i64::from(x) * 527 + i64::from(z) * 359 + i64::from(x) * i64::from(z) * 41)
                        .rem_euclid(117);
                if z.abs() > 1 && noise < 18 {
                    self.set(
                        x,
                        0,
                        z,
                        match noise {
                            0..=3 => Rose,
                            4..=8 => Flower,
                            _ => TallGrass,
                        },
                    );
                }
            }
        }
        Ok(())
    }
    fn tree(&mut self, x: i32, z: i32, h: i32) {
        for y in h - 2..=h + 1 {
            let r = if y >= h { 1_i32 } else { 2 };
            for i in -r..=r {
                for j in -r..=r {
                    if (i.abs() != r || j.abs() != r) || (x + z + y + i + j).rem_euclid(3) == 1 {
                        self.set(x + i, y, z + j, Leaves);
                    }
                }
            }
        }
        for y in 0..h {
            self.set(x, y, z, Log);
        }
    }
    pub(super) fn build(&mut self, set: Set, check: &mut dyn FnMut() -> Result<()>) -> Result<()> {
        match set {
            Set::Breakwater | Set::Loom => self.build_circuit(set, check)?,
            Set::Meadow(x, z) => self.meadow(x, z, check)?,
            Set::Tree(x, z, h) => self.tree(x, z, h),
            Set::Ridge => {
                self.meadow(15, 8, check)?;
                for x in 16..22 {
                    for z in -8..=8 {
                        let top = -2 - (x - 16) / 2;
                        for y in -6..=top {
                            self.set(x, y, z, if y == top { Grass } else { Dirt });
                        }
                    }
                }
                for (x, z, h) in [(-6, -2, 6), (2, -5, 6), (7, 6, 7), (11, -6, 5), (-1, 6, 5)] {
                    self.tree(x, z, h);
                }
                for x in -3..=14 {
                    if x % 3 != 0 {
                        self.set(
                            x,
                            0,
                            if x % 4 == 0 || x % 5 == 1 { -3 } else { -2 },
                            if x % 2 == 0 { Flower } else { Rose },
                        );
                    }
                    if x % 3 == 2 {
                        self.set(x, 0, 2, Flower);
                    }
                }
            }
            Set::Grove => {
                self.meadow(13, 11, check)?;
                for x in -2..=3 {
                    for z in 0..=4 {
                        self.set(x, 0, z, Air);
                    }
                }
                for (x, z, h) in [
                    (-1, 0, 6),
                    (1, 0, 7),
                    (-6, -3, 5),
                    (-9, -6, 7),
                    (6, -5, 5),
                    (9, 0, 6),
                ] {
                    self.tree(x, z, h);
                }
                for x in [-4, -3, 3, 5] {
                    self.set(x, 0, 2, if x < 0 { Flower } else { Rose });
                }
            }
            Set::Bridge => self.bridge(),
            Set::Gate => self.gate(check)?,
            Set::Farm => {
                self.meadow(13, 14, check)?;
                for (x, z, h) in [(-6, -3, 6), (7, -8, 6), (-10, 6, 6)] {
                    self.tree(x, z, h);
                }
                for x in -5..=5 {
                    for z in -5..=4 {
                        self.set(
                            x,
                            0,
                            z,
                            if x == 5 || x == -5 || z == -5 || z == 4 {
                                Fence
                            } else {
                                Air
                            },
                        );
                    }
                }
                for x in -8..=5 {
                    for z in -12..=-6 {
                        self.set(x, -1, z, if x % 4 == 0 { Water } else { Farmland });
                        self.set(
                            x,
                            0,
                            z,
                            if x % 4 == 0 {
                                Air
                            } else {
                                Block::wheat(if z % 4 == 0 { 5 } else { 7 })
                            },
                        );
                    }
                }
                for x in [-4, 4] {
                    self.set(x, 0, -5, Log);
                    self.set(x, 1, -5, Torch);
                }
                for x in [-3, -2, 2, 3] {
                    self.set(x, 0, -4, Flower);
                }
            }
            Set::Portal => {
                self.meadow(11, 12, check)?;
                for x in -1..=2 {
                    for y in -1..=3 {
                        self.set(
                            x,
                            y,
                            -1,
                            if x == -1 || x == 2 || y == -1 || y == 3 {
                                Obsidian
                            } else {
                                NetherPortal
                            },
                        );
                    }
                }
                for x in -4..=4 {
                    for z in -2..=6 {
                        if z == -1 && (-1..=2).contains(&x) {
                            continue;
                        }
                        self.set(
                            x,
                            -1,
                            z,
                            if x.abs() <= 2 {
                                StoneBricks
                            } else {
                                MossyCobblestone
                            },
                        );
                        self.set(x, 0, z, Air);
                    }
                }

                for side in [-1, 1] {
                    self.tree(6 * side, -6, 7);
                    for z in [-1, 4] {
                        self.set(4 * side, 0, z, StoneBricks);
                        self.set(4 * side, 1, z, Fire);
                    }
                }
            }
            Set::Lot | Set::Cottage | Set::Interior => {
                self.meadow(13, 14, check)?;
                for x in -4..=10 {
                    for z in -5..=5 {
                        self.set(x, 0, z, Air);
                    }
                }
                for (x, z, h) in [(-8, -12, 6), (11, -11, 7), (-5, 13, 5)] {
                    self.tree(x, z, h);
                }
                if set != Set::Lot {
                    let mut cells = Vec::new();
                    cottage(|at, x, y, z, b| cells.push((at, x, y, z, b)));
                    cells.sort_by_key(|cell| cell.0);
                    for (_, x, y, z, b) in cells {
                        self.set(x, y, z, b);
                    }
                }
                if set == Set::Interior {
                    for x in -3..=3 {
                        self.set(
                            x,
                            0,
                            -4,
                            match x {
                                -2 => LitFurnace,
                                0 => CraftingTable,
                                2 => Chest,
                                _ => Planks,
                            },
                        );
                        if x.abs() == 3 {
                            for y in 1..=2 {
                                self.set(x, y, -4, Bookshelf);
                            }
                        }
                    }
                    self.set(0, 1, -4, Cake);
                    self.set(-3, 2, -3, WallTorchNorth);
                    for x in [-2, 0] {
                        self.set(x, 0, -3, BedHeadNorth);
                        self.set(x, 0, -2, BedFootNorth);
                    }
                }
            }
        }
        Ok(())
    }

    fn bridge(&mut self) {
        for x in -35..=35_i32 {
            for z in -22..=22_i32 {
                let edge = 15 + (x * x / 17 + x).rem_euclid(4);
                if z.abs() < edge {
                    for y in -22..=9 {
                        let cliff = if y < -7 && z.abs() + (-y - 7) / 5 >= edge {
                            Stone
                        } else {
                            Air
                        };
                        self.set(x, y, z, if y <= -22 { Water } else { cliff });
                    }
                } else if x.abs() <= 11 {
                    for y in -21..=9 {
                        self.set(
                            x,
                            y,
                            z,
                            match y {
                                ..=-3 => Stone,
                                -2 => Dirt,
                                -1 => Grass,
                                _ => Air,
                            },
                        );
                    }
                }
            }
        }
        for z in -21..=21 {
            for x in -2..=2_i32 {
                self.set(x, -1, z, if x.abs() == 2 { Log } else { Planks });
                if x.abs() == 2 {
                    if z % 5 == 0 {
                        for y in -22..=1 {
                            self.set(x, y, z, Log);
                        }
                        self.set(x, 2, z, Torch);
                    } else {
                        self.set(x, 0, z, Fence);
                    }
                }
            }
        }
        for x in [-8, 6, 10] {
            self.tree(x, -20, 6);
        }
    }

    fn gate(&mut self, check: &mut dyn FnMut() -> Result<()>) -> Result<()> {
        self.meadow(15, 18, check)?;
        for z in -18..=18 {
            for x in -3..=3_i32 {
                self.set(x, 0, z, Air);
                self.set(
                    x,
                    -1,
                    z,
                    if x.abs() == 3 {
                        Cobblestone
                    } else if (x * 13 + z * 37).rem_euclid(9) < 2 {
                        MossyCobblestone
                    } else {
                        StoneBricks
                    },
                );
            }
            if z % 5 == 0 {
                for side in [-1, 1] {
                    for y in 0..2 {
                        self.set(side * 4, y, z, Log);
                    }
                    self.set(side * 4, 2, z, Fire);
                    self.set(side * 3, -1, z, Glowstone);
                }
            }
        }
        for side in [-1, 1] {
            for x in 4..=13 {
                for z in -14..=-11 {
                    let top = if x < 8 { 9 } else { 5 };
                    for y in 0..=top {
                        if y != top || x % 2 == 0 {
                            self.set(x * side, y, z, StoneBricks);
                        }
                    }
                }
            }
            for y in 0..=8 {
                self.set(5 * side, y, -10, Log);
                self.set(7 * side, y, -10, Log);
            }
            for y in 4..=8 {
                self.set(
                    6 * side,
                    y,
                    -10,
                    if y == 6 { GoldBlock } else { NetherBricks },
                );
            }
            for z in [-6, 1, 8, 15] {
                for y in 0..=3 {
                    self.set(7 * side, y, z, StoneBricks);
                }
                self.set(7 * side, 4, z, Fire);
            }
            for z in [-5, 6, 13] {
                self.tree(12 * side, z, 7);
            }
        }
        for x in -3..=3_i32 {
            for y in 6..=8 {
                if y < 8 || x % 2 == 0 {
                    self.set(x, y, -11, StoneBricks);
                }
            }
            self.set(x, 5, -11, IronBars);
        }
        for y in 0..=7 {
            self.set(3, y, 9, Log);
        }
        Ok(())
    }
}

// The same blueprint can be placed in full or scheduled over a span of frames.
pub(super) fn cottage(mut place: impl FnMut(i32, i32, i32, i32, Block)) {
    for x in -4..=5_i32 {
        for z in -5..=5_i32 {
            let wall = x.abs() == 4 || z.abs() == 5;
            place(
                5 + (x + 4) * 2 + (z + 5) / 2,
                x,
                -1,
                z,
                if wall { StoneBricks } else { Planks },
            );
            if !wall || x > 4 {
                continue;
            }
            for y in 0..4 {
                let post = (x.abs() == 4 && matches!(z.abs(), 1 | 5)) || (z.abs() == 5 && x == 0);
                let opening =
                    (x.abs() == 4 && matches!(z.abs(), 2 | 3)) || (z.abs() == 5 && x.abs() == 2);
                let b = if post {
                    Log
                } else if x == 4 && z == 0 && y < 2 {
                    if y == 0 {
                        WoodDoorEast
                    } else {
                        UpperWoodDoorEast
                    }
                } else if opening && matches!(y, 1 | 2) {
                    Glass
                } else if y == 0 {
                    StoneBricks
                } else if y == 3 {
                    Log
                } else {
                    Planks
                };
                place(28 + y * 12 + (x + 4) + (z + 5) / 3, x, y, z, b);
            }
        }
    }
    for z in -5..=5_i32 {
        let rise = 5 - z.abs();
        for x in [-4, 4] {
            for y in 0..rise {
                place(
                    77 + y * 5 + rise,
                    x,
                    4 + y,
                    z,
                    if y == 1 && z == 0 {
                        Glass
                    } else if z == 0 || y == 0 {
                        Log
                    } else {
                        Planks
                    },
                );
            }
        }
    }
    for side in [-1, 1] {
        for x in -5..=5_i32 {
            for i in 0..=6 {
                let roof = match (x.abs() == 5, side) {
                    (true, 1) => StoneBrickStairsNorth,
                    (true, _) => StoneBrickStairs,
                    (false, 1) => BrickStairsNorth,
                    _ => BrickStairs,
                };
                place(
                    91 + i * 6 + (x + 5) / 2,
                    x,
                    3 + i,
                    side * (6 - i),
                    if i == 6 { StoneBricks } else { roof },
                );
            }
        }
        for y in 0..=8 {
            place(67 + y * 3, 6, y, side * 5, Log);
            place(137 - y * 2, 6, y, side * 5, Air);
        }
        for z in 2..=6 {
            for x in 6..=8 {
                place(
                    147 + x + z,
                    x,
                    0,
                    z * side,
                    if (z + x) % 2 == 0 { Rose } else { Flower },
                );
            }
            place(150 + z, 9, 0, z * side, Fence);
        }
        for x in 5..=9 {
            place(150 + x, x, 0, 7 * side, Fence);
        }
        for z in [1, 5] {
            // Torch states name the support, here the log at x = 4.
            place(143 + z, 5, 2, z * side, WallTorchWest);
        }
        place(162, 9, 0, side * 2, Log);
        place(163, 9, 1, side * 2, Torch);
        place(148, 2, 1, side * 2, Torch);
        place(147, 2, 0, side * 2, Planks);
    }
    for y in 4..=9 {
        place(
            130 + y,
            -2,
            y,
            -3,
            if y == 9 { StoneBricks } else { Bricks },
        );
    }
    for x in 6..=13 {
        for z in -1..=1 {
            place(
                153 + x,
                x,
                -1,
                z,
                if (x + z) % 5 == 0 {
                    StoneBricks
                } else {
                    Gravel
                },
            );
        }
    }
}
