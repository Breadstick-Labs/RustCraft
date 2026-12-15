//! Generator v1 uses only integer math and the exact UTF-8 seed text.
use crate::geology::{BASALT, CLAY, EMPTY, GRAVEL, ICE, LAVA, ROCK, SAND, WATER};
use crate::world::{CELL_COUNT, H, W, World};

pub(crate) fn hash(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c9dc5, |h, &b| {
        (h ^ u32::from(b)).wrapping_mul(0x01000193)
    })
}

struct Dice(u32);
impl Dice {
    fn range(&mut self, lo: usize, hi: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e3779b9);
        let mut v = self.0;
        v = (v ^ (v >> 16)).wrapping_mul(0x85ebca6b);
        v = (v ^ (v >> 13)).wrapping_mul(0xc2b2ae35);
        lo + ((v ^ (v >> 16)) % (hi - lo + 1) as u32) as usize
    }
}

#[derive(Clone, PartialEq, Debug)]
struct Basin {
    center: usize,
    radius: usize,
    level: usize,
}

#[derive(Clone, PartialEq, Debug)]
struct Cave {
    x: usize,
    y: usize,
    rx: usize,
    ry: usize,
    pillar_gap: usize,
    liquid: u8,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Terrain {
    pub(crate) seed: String,
    pub(crate) ground: Vec<u8>,
    pub(crate) spawn: usize,
    basins: Vec<Basin>,
    caves: Vec<Cave>,
    vent: Option<(usize, usize)>,
    strata_offset: usize,
}

fn lerp(a: usize, b: usize, n: usize, d: usize) -> usize {
    (a * (d - n) + b * n) / d
}

impl Terrain {
    pub(crate) fn new(seed: &str) -> Self {
        let mut dice = Dice(hash(seed.as_bytes()));
        let mut ground = vec![0u8; W];
        let mut left = 0;
        let mut a = dice.range(38, 86);
        while left < W {
            let width = dice.range(26, 73);
            let b = dice.range(28, 92);
            for (n, h) in ground[left..W.min(left + width)].iter_mut().enumerate() {
                *h = lerp(a, b, n, width) as u8;
            }
            left += width;
            a = b;
        }
        let mut basins = Vec::new();
        for region in [0, 211, 422] {
            let center = region + dice.range(86, 141);
            let radius = dice.range(27, 49);
            let start = center - radius;
            let end = center + radius;
            let left = ground[start] as usize;
            let right = ground[end] as usize;
            let level = left.max(right) + 3;
            let floor = level + dice.range(9, 24);
            for (n, h) in ground[start..=end].iter_mut().enumerate() {
                let d = n.abs_diff(radius);
                let rim = if n < radius { left } else { right };
                *h = lerp(floor, rim, d * d, radius * radius) as u8;
            }
            basins.push(Basin {
                center,
                radius,
                level,
            });
        }
        let spawn = basins[0].center - basins[0].radius - 12;
        let terrace = ground[spawn];
        ground[spawn - 5..=spawn + 5].fill(terrace);
        let mut caves = Vec::new();
        for region in 0..5 {
            let x = region * 124 + dice.range(47, 80);
            let rx = dice.range(21, 39);
            let roof = usize::from(*ground[x - rx..=x + rx].iter().max().unwrap());
            let ry = dice.range(6, 13);
            let y = roof + dice.range(15, 28) + ry;
            caves.push(Cave {
                x,
                y,
                rx,
                ry,
                pillar_gap: dice.range(12, 21),
                liquid: if region % 2 == 0 { WATER } else { EMPTY },
            });
            caves.push(Cave {
                x: region * 124 + dice.range(46, 81),
                y: dice.range(199, 230),
                rx: dice.range(24, 42),
                ry: dice.range(9, 17),
                pillar_gap: dice.range(13, 22),
                liquid: LAVA,
            });
        }
        let vent = if dice.range(0, 4) == 0 {
            Some((W - dice.range(13, 28), dice.range(8, 17)))
        } else {
            None
        };
        Self {
            seed: seed.to_owned(),
            ground,
            spawn,
            basins,
            caves,
            vent,
            strata_offset: dice.range(0, 127),
        }
    }
}

impl World {
    pub(crate) fn generate(seed: &str) -> Self {
        let terrain = Terrain::new(seed);
        let mut cells = vec![EMPTY; CELL_COUNT];
        for x in 0..W {
            let surface = usize::from(terrain.ground[x]);
            let phase = (x + terrain.strata_offset) % 160;
            let fold = phase.abs_diff(80) / 8;
            for y in surface..H {
                let depth = y - surface;
                cells[y * W + x] = if x.abs_diff(terrain.spawn) <= 5 && depth < 6 {
                    ROCK
                } else if depth < 3 && phase < 21 {
                    SAND
                } else if depth < 3 && (59..85).contains(&phase) {
                    GRAVEL
                } else if depth < 3 && surface < 48 && phase > 105 {
                    ICE
                } else if (7..11).contains(&(depth + fold)) {
                    CLAY
                } else if y >= H - 6 {
                    BASALT
                } else {
                    ROCK
                };
            }
        }
        for basin in &terrain.basins {
            for x in basin.center - basin.radius..=basin.center + basin.radius {
                for y in basin.level..usize::from(terrain.ground[x]) {
                    cells[y * W + x] = WATER;
                }
            }
        }
        for cave in &terrain.caves {
            for x in cave.x - cave.rx..=cave.x + cave.rx {
                // Intact ribs transmit the roof load through the chamber floor.
                if (x + cave.rx - cave.x) % cave.pillar_gap < 7 {
                    continue;
                }
                let dx = x.abs_diff(cave.x) as i32;
                for y in cave.y - cave.ry..=cave.y + cave.ry {
                    let dy = y.abs_diff(cave.y) as i32;
                    let (rx, ry) = (cave.rx as i32, cave.ry as i32);
                    if (dx * ry).pow(2) + (dy * rx).pow(2) < (rx * ry).pow(2) {
                        cells[y * W + x] = if y >= cave.y + cave.ry / 3 {
                            cave.liquid
                        } else {
                            EMPTY
                        };
                    }
                }
            }
        }
        if let Some((center, depth)) = terrain.vent {
            for x in center - 2..=center + 2 {
                let surface = usize::from(terrain.ground[x]);
                for y in surface..surface + depth + 4 {
                    cells[y * W + x] = if y >= surface + depth { LAVA } else { EMPTY };
                }
            }
        }
        let mut world = Self {
            cells,
            rng: hash(seed.as_bytes()).max(1),
            terrain: terrain.into(),
            erosion: vec![0; CELL_COUNT],
            heat: vec![0; CELL_COUNT],
            bonds: vec![0; CELL_COUNT],
            tick: 0,
        };
        world.initialize_physics();
        world
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geology::STEAM;
    use crate::replay::Lab;
    #[test]
    fn seeded_geology_stands_and_preserves_the_water_inventory() {
        let mut vents = 0;
        let mut skylines = std::collections::HashSet::new();
        for n in 0..16 {
            let mut w = World::generate(&format!("strata {n}"));
            let x = w.terrain.spawn;
            let y = usize::from(w.terrain.ground[x]);
            for xx in x - 3..=x + 3 {
                for yy in y - 4..y {
                    assert_eq!(w.cells[yy * W + xx], EMPTY);
                }
                assert_eq!(w.cells[y * W + xx], ROCK);
            }
            assert!(skylines.insert(w.terrain.ground.clone()));
            vents += usize::from(w.terrain.vent.is_some());
            let deep = w.cells[H * W * 2 / 3..]
                .iter()
                .filter(|&&m| m == LAVA)
                .count();
            let all = w.cells.iter().filter(|&&m| m == LAVA).count();
            assert!(deep > 200 && deep * 10 >= all * 9);
            for cave in &w.terrain.caves {
                assert!(
                    (cave.x - cave.rx..cave.x + cave.rx).any(|x| w.cells[cave.y * W + x] == EMPTY)
                );
            }
            let before = w.cells.clone();
            let bonds = w.bonds.clone();
            for _ in 0..3 {
                w.resolve_structure();
            }
            assert_eq!(
                before.iter().zip(&w.cells).filter(|(a, b)| a != b).count(),
                0,
                "seed {n} moved"
            );
            assert_eq!(
                bonds.iter().zip(&w.bonds).filter(|(a, b)| a != b).count(),
                0,
                "seed {n} fractured"
            );
            let count = |w: &World| {
                w.cells
                    .iter()
                    .filter(|m| matches!(**m, WATER | STEAM | ICE))
                    .count()
            };
            let water = count(&w);
            let mut touched = vec![false; CELL_COUNT];
            for _ in 0..12 {
                w.advance(&mut touched);
            }
            assert_eq!(count(&w), water);
        }
        assert!((1..10).contains(&vents));
    }

    #[test]
    fn native_reference_fingerprints() {
        for (seed, initial, after_seven) in [
            ("Faultglass", 0x71a52a21, 0xc2af3619),
            ("Salt 🌊 / ᚠ", 0x2d26405b, 0xbb898b7b),
        ] {
            let mut lab = Lab::from_world(World::generate(seed));
            let checksum = |w: &World| {
                hash(
                    &[
                        w.cells.as_slice(),
                        w.bonds.as_slice(),
                        w.heat.as_slice(),
                        w.erosion.as_slice(),
                    ]
                    .concat(),
                )
            };
            assert_eq!(checksum(&lab.world), initial);
            for _ in 0..7 {
                lab.step();
            }
            assert_eq!(checksum(&lab.world), after_seven);
        }
    }
}
