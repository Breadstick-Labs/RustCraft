//! Small overlapping leaf clusters give moss a continuous surface at
//! distance. The transparent shapes are shared between pack palettes.
use super::grain;

const LOAM: [u32; 6] = [0x513626, 0x694732, 0x7b5239, 0x936446, 0xa97a59, 0xbc9271];

const ASH: [u32; 6] = [0x535e54, 0x616a60, 0x6d766b, 0x787f74, 0x848d80, 0x969e90];

const PINE: [u32; 6] = [0x352414, 0x49331a, 0x5d4020, 0x6d4e23, 0x88602d, 0xa97931];

// Petal, calyx, bush and litter. The following rows carry the
// four vine states, three stalk portraits and their growing shoot,
// then the leaf blades, bracts and rim.
static GARDEN: super::super::Sheet =
    super::super::Sheet::new(include_bytes!("../../../assets/classic/lush.png"), 4, 4);

fn plant(slot: u32, x: u32, y: u32) -> Option<u32> {
    let [r, g, b] = GARDEN.cutout(slot, x, y)?;
    Some(u32::from_be_bytes([0, r, g, b]))
}

fn cluster(x: u32, y: u32, seed: u32) -> usize {
    let broad = grain(seed, x / 2, y / 2) % 5;
    let fine = grain(seed + 147, x, y) % 5;
    ((broad * 3 + fine * 2) / 4) as usize
}

fn soil(i: u32, x: u32, y: u32) -> u32 {
    let fleck = grain(149, x, y);
    let [r, g, b] = super::super::grove::soil(x, y);
    let loose = u32::from_be_bytes([0, r, g, b]);
    match i {
        0 => {
            // Both strands meet themselves on the next course. Keep
            // the lateral rootlets fine enough to expose the earth.
            let [a, b] = [
                [3, 11],
                [3, 11],
                [4, 11],
                [4, 10],
                [5, 10],
                [5, 10],
                [5, 11],
                [4, 12],
                [3, 12],
                [2, 12],
                [2, 13],
                [2, 13],
                [3, 13],
                [4, 12],
                [4, 12],
                [3, 11],
            ][y as usize];
            if x == a || x == b {
                if fleck % 5 < 2 { 0xc6895a } else { 0xd8a272 }
            } else if matches!(
                (x, y),
                (2, 2)
                    | (1, 3)
                    | (0, 3)
                    | (6, 5)
                    | (7, 5)
                    | (8, 6)
                    | (12, 0)
                    | (13, 1)
                    | (9, 4)
                    | (8, 4)
                    | (11, 9)
                    | (10, 10)
                    | (9, 10)
                    | (4, 12)
                    | (5, 12)
                    | (6, 11)
                    | (1, 11)
                    | (0, 12)
                    | (14, 12)
                    | (15, 13)
            ) {
                0xc58c5c
            } else {
                loose
            }
        }
        1 => match (x, y) {
            (0, 3) | (2, 11) | (4, 4) | (5, 4) | (7, 14) | (10, 7) | (13, 1) | (14, 12) => 0x4a3023,
            (1, 3) | (3, 4) | (9, 6) | (11, 7) | (13, 2) | (6, 14) | (4, 3) | (14, 11) => 0x776a5f,
            (4, 11) | (5, 3) | (10, 6) | (12, 1) | (13, 11) => 0xa69a8d,
            _ if fleck % 7 < 2 => LOAM[cluster(x, y, 13).min(3)],
            _ => loose,
        },
        2 | 3 if i == 3 || y < [4, 5, 5, 3, 3, 6, 5, 3, 3, 4, 3, 4, 5, 5, 6, 4][x as usize] => {
            match (grain(173, x / 2, y / 2) % 9, fleck % 6) {
                (0, 1..=4) => 0xa75d1e,
                (1, 0..=3) | (2, 1) => 0x705c1b,
                _ => PINE[cluster(x, y, 13).min(4)],
            }
        }
        4 | 5 if i == 5 || y < [4, 3, 4, 4, 5, 3, 4, 5, 4, 3, 4, 4, 3, 5, 4, 5][x as usize] => {
            if i == 4 && fleck % 5 == 1 {
                0xc59f55
            } else {
                [0x866533, 0x957339, 0xa58140, 0xad8846, 0xb28d49, 0xbd9751][cluster(x, y, 5)]
            }
        }
        _ => loose,
    }
}

fn rotate(mut x: u32, mut y: u32, n: u32) -> (u32, u32) {
    for _ in 0..n % 4 {
        (x, y) = (y, 15 - x);
    }
    (x, y)
}

fn litter(i: u32, x: u32, y: u32) -> Option<u32> {
    let (x, y) = rotate(x, y, i);
    let quarter = match (x < 8, y < 8) {
        (true, true) => 0,
        (true, false) => 1,
        (false, false) => 2,
        (false, true) => 3,
    };
    if quarter > (i - 24) / 4 {
        return None;
    }
    plant(3, x, y)
}

// The small pads share a plane. Two sit at the back and the highest
// blade reaches forward over the seam between them.
fn pad(i: u32, x: u32, y: u32) -> Option<u32> {
    let (x, y) = rotate(x, y, i);
    plant(12 + u32::from(i >= 52), x, y)
}

pub(super) fn paint(i: u32, x: u32, y: u32) -> Option<u32> {
    let n = cluster(x, y, 9);
    match i {
        0..=6 => Some(soil(i, x, y)),
        7 | 8 | 11..=20 => super::super::canopy::floor(i, x, y),
        // A continuing wall meets the fringe in the next cell without a gap.
        9 => Some(ASH[n]),
        10 => {
            let bottom = grain(141, x / 2, 0) % 6 + 6;
            (y >= bottom).then_some(ASH[n])
        }
        21..=23 => plant(i - 21, x, y),
        40..=47 => plant(i - 36, x, y),

        24..=39 => litter(i, x, y),
        56..=59 => {
            // Opposite edges share a half-turn. Terrain UVs increase along
            // world X or Z, so mirror the run when it goes the other way.
            let t = if i.is_multiple_of(2) { x } else { 15 - x };
            let edge = if i < 58 {
                pad(48, t, 0)
            } else {
                pad(48, 15, t)
            };
            edge.and_then(|_| plant(15, x, y))
        }
        48..=55 => pad(i, x, y),
        60 => plant(14, x, y),
        61..=63 => {
            let step = i - 61;
            [(2, 4), (11, 6), (6, 13), (10, 11)]
                .into_iter()
                .any(|(u, v)| x == (u + step * 3) % 16 && y == (v + step * 2) % 16)
                .then_some(0x9bd981)
        }

        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_detached_roots_foliage_or_fruit() {
        for id in [11, 12, 20, 40, 41, 42, 43] {
            let mut mask = [[false; 16]; 16];
            for (y, row) in mask.iter_mut().enumerate() {
                for (x, cell) in row.iter_mut().enumerate() {
                    *cell = paint(id, x as u32, y as u32).is_some();
                }
            }
            assert!(mask[0].iter().any(|v| *v));
            assert_eq!(mask[15].iter().any(|v| *v), matches!(id, 12 | 41 | 43));
            // Every painted texel must connect to the ceiling, even without
            // relying on subpixel contact across opposite corners.
            let mut stack = (0..16).map(|x| (x, 0usize)).collect::<Vec<_>>();
            while let Some((x, y)) = stack.pop() {
                if x < 16 && y < 16 && std::mem::take(&mut mask[y][x]) {
                    stack.extend([
                        (x.wrapping_sub(1), y),
                        (x + 1, y),
                        (x, y.wrapping_sub(1)),
                        (x, y + 1),
                    ]);
                }
            }
            assert!(!mask.iter().flatten().any(|cell| *cell), "tile {id}");
        }
    }

    #[test]
    fn each_small_pad_has_a_continuous_lip_between_its_trimmed_corners() {
        for turn in 0..4 {
            for (cx, cz) in [(4, 12), (12, 12), (8, 4)] {
                for dz in 0..8 {
                    for dx in 0..8 {
                        let (x, z) = rotate(cx - 4 + dx, cz - 4 + dz, 4 - turn);
                        let corner = matches!(dx, 0 | 7) && matches!(dz, 0 | 7);
                        assert_eq!(paint(52 + turn, x, z).is_none(), corner);
                    }
                }
            }
        }
    }

    #[test]
    fn leaf_rim_ends_at_the_edge_of_the_blade_for_every_turn() {
        for turn in 0..4 {
            for side in 0..4 {
                let edge = (turn + side) % 4;
                let rim = 56 + 2 * (side % 2) + u32::from(edge >= 2);
                for n in 0..16 {
                    let [x, z] = [[n, 0], [15, n], [n, 15], [0, n]][edge as usize];
                    let has_leaf = paint(48 + turn, x, z).is_some();
                    for v in 0..16 {
                        assert_eq!(paint(rim, n, v).is_some(), has_leaf, "{turn} {side} {n}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_litter_addition_fills_one_more_quarter_without_moving_earlier_leaves() {
        let mut previous = [[None; 256]; 4];
        for layer in 0..4 {
            let mut rotations = Vec::new();
            for (turn, prior) in previous.iter_mut().enumerate() {
                let index = 24 + 4 * layer + turn as u32;
                let current = std::array::from_fn(|n| litter(index, n as u32 % 16, n as u32 / 16));
                let mut occupied = [0; 4];
                for (n, &token) in current.iter().enumerate() {
                    if let Some(c) = prior[n] {
                        assert_eq!(token, Some(c));
                    }
                    if token.is_some() {
                        occupied[n % 16 / 8 + 2 * (n / 128)] += 1;
                    }
                }
                assert_eq!(
                    occupied.iter().filter(|&&n| n != 0).count(),
                    (layer + 1) as usize,
                    "{index}: {occupied:?}"
                );
                assert!(occupied.iter().all(|&n| n == 0 || n >= 12));
                *prior = current;
                assert!(!rotations.contains(&current));
                rotations.push(current);
            }
        }
    }
}
