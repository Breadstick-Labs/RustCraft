//! New Nether terrain decorates the existing rock and lava. Anchor
//! selection uses world coordinates even outside the column being built.
use super::*;
use Block::*;

#[derive(Clone, Copy)]
pub struct HugeFungus {
    pub height: i32,
    seed: u64,
    warped: bool,
    thick: bool,
}

impl HugeFungus {
    /// The stem starts in the fungus cell. A cap covers its last log.
    pub fn new(fungus: Block, seed: u64, natural: bool) -> Option<Self> {
        let warped = match fungus {
            CrimsonFungus => false,
            WarpedFungus => true,
            _ => return None,
        };
        let mut height = 4 + ((seed >> 8) % 10) as i32;
        if (seed >> 20).is_multiple_of(12) {
            height *= 2
        }
        Some(Self {
            height,
            warped,
            seed,
            thick: natural && seed.is_multiple_of(16),
        })
    }
    /// Emit solid cells once, bottom up. Caller checks bounds and
    /// clearance and can hang vines under the completed crown.
    pub fn visit(self, mut put: impl FnMut([i32; 3], Block)) {
        let stem = if self.warped { WarpedStem } else { CrimsonStem };
        let wart = if self.warped {
            WarpedWartBlock
        } else {
            NetherWartBlock
        };
        let radius = if self.height >= 10 || self.thick {
            3
        } else {
            2
        };
        let start = (self.height - (3 + ((self.seed >> 16) as i32 & 3))).max(2);
        for y in 0..=self.height {
            let reach = if y < start {
                i32::from(self.thick)
            } else if y == self.height {
                radius - 1
            } else {
                radius
            };
            for x in -reach..=reach {
                for z in -reach..=reach {
                    let d = x.abs().max(z.abs());
                    let corner = x.abs() == z.abs();
                    let roll = hash(self.seed, x.into(), y.into(), z.into());
                    let b = if y < self.height
                        && (d == 0 || self.thick && d == 1 && (!corner || roll.is_multiple_of(4)))
                    {
                        stem
                    } else if y < start
                        || (y < self.height - 1 && d < radius)
                        || (corner && d == radius && !roll.is_multiple_of(3))
                        || (y == start && roll.is_multiple_of(4))
                    {
                        continue;
                    } else if (roll >> 8).is_multiple_of(15) {
                        Shroomlight
                    } else {
                        wart
                    };
                    put([x, y, z], b)
                }
            }
        }
    }
    pub fn hanging(self, [x, y, z]: [i32; 3]) -> i32 {
        if self.warped || y < 2 {
            return 0;
        }
        let roll = hash(self.seed ^ 151, x.into(), y.into(), z.into());
        if roll.is_multiple_of(7) {
            1 + ((roll >> 8) % 7) as i32
        } else {
            0
        }
    }
}

fn woodland(seed: u64, x: i64, z: i64) -> Option<Block> {
    match field(seed ^ 0x97ae, x, z, 54) + field(seed ^ 0x6af, x, z, 16) / 6 {
        ..=-380 => Some(WarpedNylium),
        360.. => Some(CrimsonNylium),
        _ => None,
    }
}
pub(crate) fn surface(seed: u64, x: i64, z: i64, fortified: bool) -> Option<(i32, Block)> {
    let soil = woodland(seed, x, z)?;
    let y = nether_floor(seed, x, z);
    if y < 31
        || field(seed ^ 249, x, z, 32) > 712
        || soul_sand(seed, x, z)
        || fortified && protected(seed, x, z)
    {
        return None;
    }
    Some((y, soil))
}
fn vines(c: &mut Column, x: usize, y: i32, z: usize, dy: i32, n: i32) {
    let free =
        |k: &i32| (1..127).contains(&(y + dy * k)) && c.get(x, (y + dy * k) as usize, z) == Air;
    let len = (1..=n).take_while(free).count() as i32;
    for i in 1..=len {
        c.set(
            x,
            (y + dy * i) as usize,
            z,
            Block::vine_segment(dy, (i == len).then_some((len - 1) as u8)),
        );
    }
}

fn crowns(g: crate::Generator, c: &mut Column, seed: u64, x0: i64, z0: i64) {
    // Six-block lattice with independent jitter. Include every anchor
    // whose three-cell crown might touch this column.
    for gx in (x0 - 6).div_euclid(6)..=(x0 + 18).div_euclid(6) {
        for gz in (z0 - 6).div_euclid(6)..=(z0 + 18).div_euclid(6) {
            let roll = hash(seed ^ 764, gx, 0, gz);
            let wx = gx * 6 + (roll % 4) as i64;
            let wz = gz * 6 + ((roll >> 8) % 4) as i64;
            let Some((y, soil)) = surface(seed, wx, wz, g.has_fortresses()) else {
                continue;
            };
            let fungus = if soil == CrimsonNylium {
                CrimsonFungus
            } else {
                WarpedFungus
            };
            let tree = HugeFungus::new(fungus, hash(roll, wx, 1, wz), true).unwrap();
            if y + tree.height + 1 >= 93 + field(seed ^ 164, wx, wz, 65) / 74 {
                continue;
            }
            let mut drape = Vec::new();
            tree.visit(|d @ [dx, dy, dz], b| {
                let x = wx + dx as i64;
                let z = wz + dz as i64;
                if !(x0..x0 + 16).contains(&x)
                    || !(z0..z0 + 16).contains(&z)
                    || g.has_fortresses() && protected(seed, x, z)
                {
                    return;
                }
                let (x, z, y) = ((x - x0) as usize, (z - z0) as usize, (y + dy + 1) as usize);
                if c.get(x, y, z) == Air {
                    c.set(x, y, z, b);
                    if b == NetherWartBlock && tree.hanging(d) > 0 {
                        drape.push((x, y as i32, z, tree.hanging(d)));
                    }
                }
            });
            for (x, y, z, n) in drape {
                vines(c, x, y, z, -1, n)
            }
        }
    }
}

pub fn groves(seed: u64, pos: ChunkPos) -> Column {
    groves_for(crate::Generator::NetherGroves, seed, pos)
}

pub(crate) fn groves_for(g: crate::Generator, seed: u64, pos: ChunkPos) -> Column {
    let mut c = nether_base(seed, pos, g.has_fortresses());
    let (x0, z0) = (i64::from(pos.x) * 16, i64::from(pos.z) * 16);
    crowns(g, &mut c, seed, x0, z0);
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            let (wx, wz) = (x0 + x as i64, z0 + z as i64);
            let Some((floor, soil)) = surface(seed, wx, wz, g.has_fortresses()) else {
                continue;
            };
            let y = floor as usize;
            if c.get(x, y, z) != Netherrack {
                continue;
            }
            c.set(x, y, z, soil);
            let r = hash(seed ^ 674, wx, 0, wz);
            if soil == CrimsonNylium && r.is_multiple_of(18) {
                let top = 95 + field(seed ^ 164, wx, wz, 65) / 74;
                vines(&mut c, x, top, z, -1, 1 + ((r >> 8) % 12) as i32);
            }
            if c.get(x, y + 1, z) != Air {
                continue;
            }
            let plant = match (soil, r % 100) {
                (CrimsonNylium, 0..=23) => CrimsonRoots,
                (CrimsonNylium, 24..=26) | (WarpedNylium, 0) => CrimsonFungus,
                (WarpedNylium, 1..=24) => WarpedRoots,
                (WarpedNylium, 25..=27) | (CrimsonNylium, 27) => WarpedFungus,
                (WarpedNylium, 28..=35) => NetherSprouts,
                (WarpedNylium, 36..=38) => {
                    vines(&mut c, x, floor, z, 1, 1 + ((r >> 8) % 6) as i32);
                    continue;
                }
                _ => continue,
            };
            c.set(x, y + 1, z, plant);
        }
    }
    c.compact();
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Generator;

    #[test]
    fn fungi_keep_their_open_base_and_solid_cap() {
        let mut heights = [false; 27];
        for seed in 0..2048 {
            let f = if seed & 1 == 0 {
                CrimsonFungus
            } else {
                WarpedFungus
            };
            let h = HugeFungus::new(f, hash(1825, seed, 3, 4), false).unwrap();
            let mut center = Vec::new();
            h.visit(|d @ [x, y, z], b| {
                assert!(x.abs().max(z.abs()) <= 3);
                assert!((0..=h.height).contains(&y));
                if x == 0 && z == 0 {
                    center.push(b)
                } else {
                    assert!(y >= 2)
                }
                if h.warped {
                    assert_eq!(h.hanging(d), 0)
                }
            });
            heights[h.height as usize] = true;
            assert_eq!(center.len(), h.height as usize + 1);
            assert!(matches!(
                center.pop(),
                Some(NetherWartBlock | WarpedWartBlock | Shroomlight)
            ));
            assert!(
                center
                    .iter()
                    .all(|&b| b == if h.warped { WarpedStem } else { CrimsonStem })
            );
        }
        for h in 4..=13 {
            assert!(heights[h] && heights[2 * h]);
        }
    }

    #[test]
    fn both_groves_generate_without_severing_vines_or_covering_fortresses() {
        use Generator::*;
        for id in 1..=13 {
            let g = Generator::from_version(id).unwrap();
            if g.is_overworld() {
                assert_eq!(g.nether(), Nether)
            }
        }
        assert_eq!(Woodlands.nether(), NetherGroves);
        assert_eq!(WoodlandsWilderness.nether(), NetherGroves);
        assert!(NetherGroves.is_nether() && !NetherGroves.is_overworld());
        let mut counts = vec![0; Block::ALL.len()];
        let mut crossings = 0;
        for seed in [1, 871, 445, 99] {
            let [ax, _, az] = Nether.spawn(seed);
            assert_eq!(NetherGroves.spawn(seed), [ax, 63, az]);
            for pos in (0..36)
                .map(|i| ChunkPos {
                    x: i % 6 * 7 - 20,
                    z: i / 6 * 7 - 16,
                })
                .chain([ChunkPos::at(ax, az)])
            {
                let old = Nether.column(seed, pos);
                let new = NetherGroves.column(seed, pos);
                for z in 0..WIDTH {
                    for x in 0..WIDTH {
                        let wx = i64::from(pos.x) * 16 + x as i64;
                        let wz = i64::from(pos.z) * 16 + z as i64;
                        let castle = protected(seed, wx, wz);
                        for y in 0..HEIGHT {
                            let was = old.get(x, y, z);
                            let b = new.get(x, y, z);
                            if castle || !matches!(was, Air | Netherrack) {
                                assert_eq!(b, was)
                            }
                            if b.nylium() {
                                assert_eq!(was, Netherrack)
                            } else if was != b {
                                assert_eq!(was, Air)
                            }
                            if matches!(x, 0 | 15) && matches!(b, NetherWartBlock | WarpedWartBlock)
                            {
                                crossings += 1;
                            }
                            counts[b as usize] += 1;
                            let dy = b.nether_vine();
                            if dy != 0 {
                                let back = new.get(x, (y as i32 - dy) as usize, z);
                                assert!(back.is_solid() || back.nether_vine() == dy);
                                assert_eq!(
                                    b.vine_age().is_none(),
                                    new.get(x, (y as i32 + dy) as usize, z).nether_vine() == dy
                                );
                                counts[Block::vine_segment(dy, Some(0)) as usize] += 1;
                            }
                        }
                    }
                }
            }
        }
        for b in [
            CrimsonNylium,
            WarpedNylium,
            CrimsonFungus,
            WarpedFungus,
            CrimsonRoots,
            WarpedRoots,
            NetherSprouts,
            Shroomlight,
            CrimsonStem,
            WarpedStem,
            NetherWartBlock,
            WarpedWartBlock,
            WeepingVines,
            TwistingVines,
        ] {
            assert!(counts[b as usize] > 0, "absent {b:?}");
        }
        assert!(crossings > 0);
    }
}
