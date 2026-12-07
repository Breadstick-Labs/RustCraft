//! Fixed terrain used by the original physics and replay regression tests.
use crate::geology::{CLAY, EMPTY, GRAVEL, ICE, LAVA, ROCK, SAND, WATER};
use crate::world::{H, W, World};
use crate::worldgen::Terrain;

fn surface(x: usize) -> usize {
    const POINTS: &[(usize, usize)] = &[
        (0, 72),
        (18, 64),
        (34, 70),
        (49, 51),
        (62, 48),
        (76, 31),
        (86, 36),
        (99, 61),
        (109, 55),
        (121, 74),
        (134, 90),
        (153, 94),
        (178, 92),
        (190, 83),
        (204, 69),
        (217, 53),
        (226, 56),
        (241, 36),
        (252, 43),
        (266, 60),
        (281, 53),
        (298, 64),
        (319, 70),
        (341, 84),
        (363, 112),
        (386, 117),
        (413, 109),
        (437, 77),
        (458, 66),
        (484, 46),
        (503, 49),
        (525, 20),
        (550, 23),
        (564, 32),
        (589, 27),
        (606, 47),
        (639, 61),
    ];
    let i = POINTS.partition_point(|&(px, _)| px < x).max(1);
    let (a, lo) = POINTS[i - 1];
    let (b, hi) = POINTS[i];
    (lo * (b - x) + hi * (x - a)) / (b - a) + ((x * 13 / 7) ^ (x / 3)) % 3
}

impl World {
    pub(crate) fn island() -> Self {
        let mut cells = vec![EMPTY; W * H];
        for x in 0..W {
            let ground = surface(x);
            for y in 0..H {
                let dx = x as f64 - 162.0;
                let dy = y as f64 - 124.0;
                let wave = (x as f64 * 0.16).sin() * 2.4 + (x as f64 * 0.34).sin();
                let chamber = dx * dx / (71. * 71.) + (dy + wave).powi(2) / (25. * 25.) < 1.;
                cells[y * W + x] = if y < ground {
                    if ((111..203).contains(&x) && y >= 75) || ((331..435).contains(&x) && y >= 94)
                    {
                        WATER
                    } else {
                        EMPTY
                    }
                } else if (330..436).contains(&x) && y - ground < 8 {
                    CLAY
                } else if (446..503).contains(&x) && y - ground < 8 {
                    GRAVEL
                } else if (503..610).contains(&x) && y - ground < 12 {
                    ICE
                } else if x > 246
                    && x % 48 >= 6
                    && ((x as f64 - 428.) / 153.).powi(2)
                        + ((y as f64 - 182. - (x as f64 * 0.057).sin() * 8.) / 29.).powi(2)
                        < 1.
                {
                    if y > 202 { LAVA } else { EMPTY }
                } else if chamber && !(124..129).contains(&x) && !(191..196).contains(&x) {
                    if y >= 133 { LAVA } else { EMPTY }
                } else if (23..52).contains(&x) && y - ground < 4 {
                    SAND
                } else {
                    ROCK
                };
            }
        }
        let mut world = Self {
            bonds: vec![0; W * H],
            heat: vec![0; W * H],
            cells,
            erosion: vec![0; W * H],
            tick: 0,
            rng: 0x37b4_816f,
            terrain: Terrain::new("caldera fixture").into(),
        };
        world.initialize_physics();
        world
    }
}
