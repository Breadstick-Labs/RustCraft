//! Small overlapping leaf clusters give moss a continuous surface at
//! distance. The transparent shapes are shared between pack palettes.
use super::grain;

const LOAM: [u32; 6] = [0x513626, 0x694732, 0x7b5239, 0x936446, 0xa97a59, 0xbc9271];
const MOSS: [u32; 6] = [0x374b20, 0x425b25, 0x50682b, 0x617931, 0x718a36, 0x849b3d];
const ASH: [u32; 6] = [0x535e54, 0x616a60, 0x6d766b, 0x787f74, 0x848d80, 0x969e90];
const BUD: [u32; 6] = [0x3a5215, 0x516b1a, 0x638423, 0x779833, 0x91b53d, 0xbad859];
const PETAL: [u32; 6] = [0x693063, 0x993d7c, 0xbd5097, 0xe060a6, 0xf582c5, 0xffb9dd];
const PINE: [u32; 6] = [0x352414, 0x49331a, 0x5d4020, 0x6d4e23, 0x88602d, 0xa97931];
const STEM: [u32; 6] = [0x243e1a, 0x335220, 0x436525, 0x53782d, 0x71933a, 0x92af44];

fn cluster(x: u32, y: u32, seed: u32) -> usize {
    let broad = grain(seed, x / 2, y / 2) % 5;
    let fine = grain(seed + 147, x, y) % 5;
    ((broad * 3 + fine * 2) / 4) as usize
}

fn flower(x: u32, y: u32) -> Option<u32> {
    for (cx, cy) in [(2, 3), (10, 1), (7, 8), (14, 10), (1, 13)] {
        let (dx, dy) = (x as i32 - cx, y as i32 - cy);
        if dx.abs() + dy.abs() <= 2 && dx.abs().max(dy.abs()) <= 1 {
            return Some(match (dx, dy) {
                (0, 0) => 0xf3c577,
                (-1, -1) | (1, 1) => return None,
                (_, -1) | (-1, 0) => PETAL[4],
                (_, 1) => PETAL[1],
                _ => PETAL[3],
            });
        }
    }
    None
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

fn leaves(i: u32, x: u32, y: u32) -> Option<u32> {
    let n = cluster(x, y, 55);
    if i == 7 || i == 8 {
        let moss = if i == 7 { MOSS } else { ASH };
        let fringe = cluster((x + grain(102, x, y) % 3) % 16, (y + x / 5) % 16, 31);
        return Some(
            moss[match grain(103, x, y) % 11 {
                0 => 5,
                1..=3 => fringe,
                _ => (n + fringe).div_ceil(2),
            }],
        );
    }

    if matches!(i, 13 | 15) && y >= 8 + grain(306, x / 2, 0) % 4 {
        return None;
    }
    if matches!(i, 15 | 16 | 19)
        && let Some(c) = flower(x, y)
    {
        return Some(c);
    }
    if i >= 18 {
        if grain(85, x, y) % 8 < 2 || (n == 0 && !x.is_multiple_of(3)) {
            return None;
        }
        return Some(STEM[n]);
    }
    Some(BUD[n.saturating_sub(usize::from(matches!(i, 13 | 15) && y >= 7))])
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
    // Undo the quadrant turn to paint in its local 8×8 coordinates.
    // Mirror the leaves independently so a full layer still has a facing.
    let (u, v) = rotate(x, y, 4 - quarter);
    let u = if quarter & 1 == 0 { u } else { 7 - u };
    let v = if quarter & 2 == 0 { v } else { 7 - v };
    let value = match (u, v) {
        (1..=3, 1) | (5, 5) | (5..=6, 4) => 4,
        (1, 2) | (2..=4, 3) | (4, 4) | (6, 6) => 2,
        (2..=4, 2) | (2..=3, 4) | (5, 6) => 5,
        (0, 6) | (3, 7) | (6, 1) | (7, 0) => 3,
        _ => return None,
    };
    Some(PINE[value])
}

// Three independent eight-texel pads share a tile. World-space UVs
// put two blades on the near half and the highest one across the middle.
fn small_pad(i: u32, x: u32, y: u32) -> Option<u32> {
    let (x, z) = rotate(x, y, i);
    let u = if z < 8 { (x + 4) % 8 } else { x % 8 };
    let v = z % 8;
    let edge = u.min(7 - u) == 0;
    let tip = v.min(7 - v) == 0;
    if edge && tip {
        return None;
    }
    let n = cluster(x, z, 73);
    Some(if edge || tip {
        BUD[1 + n / 2]
    } else if u == 3 || u.abs_diff(3) == v % 4 && v > 0 {
        BUD[2]
    } else {
        BUD[3 + n / 2]
    })
}

fn pad(i: u32, x: u32, y: u32) -> Option<u32> {
    let (x, y) = rotate(x, y, i);
    let margin = x.min(15 - x);
    let dy = y.min(15 - y);
    if margin + dy < 3
        || matches!(
            (x, y),
            (3..=4, 0) | (0, 5) | (15, 10) | (10..=11, 13..=14) | (11..=12, 15)
        )
    {
        return None;
    }
    let n = cluster(x, y, 92);
    Some(if margin == 0 || dy == 0 {
        BUD[1 + n / 2]
    } else if x == 7 || (x + y) % 10 == 1 && x > 7 || (16 - x + y) % 10 == 2 && x < 7 {
        BUD[2]
    } else if x == 8 {
        BUD[5]
    } else {
        BUD[3 + n / 2]
    })
}

// Use a different profile for a descending tip and an attached segment.
// The thick shoot crosses both tile edges only in the middle of a vine.
fn hanging(i: u32, x: u32, y: u32) -> Option<u32> {
    let stem = |row| match row {
        0..=2 | 13..=15 => 7,
        3..=5 | 11..=12 => 8,
        _ => 9,
    };
    let n = cluster(x, y, 7);
    if i == 20 || i <= 12 {
        let pale = i != 20;
        let sign = if pale { 1 } else { -1 };
        for (base, span) in [(2, 9), (5, 14), (9, 11), (13, 8)] {
            if y >= span && i != 12 {
                continue;
            }
            let at =
                |row| base + sign * [0, 1, 2, 1, 0, -1, -1, 0][((row + base as u32) % 8) as usize];
            let dx = x as i32 - at(y);
            if dx == 0
                || y > 0 && x as i32 == at(y - 1)
                || dx == 1 && y < span / 2
                || dx.abs() == 1 && (y + base as u32) % 5 == 2
            {
                return Some(if pale {
                    ASH[(1 + n).min(5)]
                } else {
                    [0x623b29, 0x925238, 0xad664b, 0xc78058, 0xe3a982, 0xe9bf90][n]
                });
            }
        }
        return None;
    }
    if i >= 42 {
        for (cx, cy) in [(5, 5), (11, 9), (4, 12)] {
            let (dx, dy) = (x as i32 - cx, y as i32 - cy);
            if dx.abs() <= 1 && dy.abs() <= 1 {
                return Some(match (dx, dy) {
                    (0, -1) | (-1, 0) => 0xffee98,
                    (_, 1) => 0xcd661e,
                    (1, _) => 0xe7871f,
                    _ => 0xffbb27,
                });
            }
            if dy == 0 && (x as i32 - cx).signum() != (x as i32 - stem(y)).signum() {
                return Some(PINE[n]);
            }
        }
    }
    if (x as i32 == stem(y) || y > 0 && x as i32 == stem(y - 1)) && (i % 2 == 1 || y < 14) {
        return Some(PINE[n.min(3)]);
    }
    // Anchor each leaf to a bend and give the two banks staggered tips.
    for (row, side, length) in [
        (1, 1, 4),
        (3, -1, 5),
        (6, 1, 5),
        (8, -1, 4),
        (10, 1, 5),
        (11, -1, 4),
    ] {
        let u = (x as i32 - stem(row)) * side;
        let v = y as i32 - row as i32;
        let top = (u - 1) / 2;
        if (1..=length).contains(&u) && (top..=top + 1 + i32::from(u == 3)).contains(&v) {
            return Some(BUD[(n + usize::from(v == top)).min(5)]);
        }
    }
    None
}

fn stem(i: u32, x: u32, y: u32) -> Option<u32> {
    let u = if i == 44 { 7 } else { 7 + (y / 3) % 2 };
    let d = x.abs_diff(u);
    let n = cluster(x, y, 7);
    if d <= 1 || (d <= 4 && (y + if x > u { 2 } else { 0 }) % 7 + d == 5) {
        Some(STEM[(n + usize::from(x <= u)).min(5)])
    } else {
        None
    }
}

fn spore(i: u32, x: u32, y: u32) -> Option<u32> {
    let n = cluster(x, y, 48);
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    match i {
        21 => {
            if y >= 14 || a + (y / 2) < 5 || y + a > 17 {
                return None;
            }
            Some(PETAL[(n + usize::from(y > 6)).min(5)])
        }
        22 => {
            if a + b < 6 || (a < 2 && b < 7) || (b < 2 && a < 7) {
                return None;
            }
            Some(if a + b > 12 {
                0xf5bb55
            } else if x.abs_diff(y) < 2 || (x + y).abs_diff(15) < 2 {
                STEM[n]
            } else {
                BUD[n]
            })
        }
        _ => {
            let z = i - 61;
            if [(3, 4), (10, 8), (6, 13)]
                .into_iter()
                .any(|(a, b)| x == (a + z * 3) % 16 && y == (b + z * 2) % 16)
            {
                Some(0x92e78d)
            } else {
                None
            }
        }
    }
}

pub(super) fn paint(i: u32, x: u32, y: u32) -> Option<u32> {
    let n = cluster(x, y, 9);
    match i {
        0..=6 => Some(soil(i, x, y)),
        7 | 8 | 13..=16 | 18 | 19 => leaves(i, x, y),
        // A continuing wall meets the fringe in the next cell without a gap.
        9 => Some(ASH[n]),
        10 => {
            let bottom = grain(141, x / 2, 0) % 6 + 6;
            (y >= bottom).then_some(ASH[n])
        }
        11 | 12 | 20 | 40..=43 => hanging(i, x, y),
        17 => Some(LOAM[cluster(x, y / 4, 31)]),
        21 | 22 | 61..=63 => spore(i, x, y),
        23 => {
            let d = x.min(15 - x);
            let side = u32::from(x > 7);
            let blade = (y + side + 7 - d) % 5;
            let vein = (6..=9).contains(&x) || blade == 1;
            let base = y >= 12 && d >= 4;
            let edge = 7 - d / 2 + side;
            (base || (d > 0 && y >= edge && (blade < 4 || vein))).then_some(
                [0x16391e, 0x255128, 0x33642f, 0x437838, 0x609047, 0x75ab52]
                    [(n + usize::from(vein)).min(5)],
            )
        }
        24..=39 => litter(i, x, y),
        44..=46 => stem(i, x, y),
        56..=59 => {
            // Opposite edges share a half-turn. Terrain UVs increase along
            // world X or Z, so mirror the run when it goes the other way.
            let t = if i.is_multiple_of(2) { x } else { 15 - x };
            let edge = if i < 58 {
                pad(48, t, 0)
            } else {
                pad(48, 15, t)
            };
            edge.map(|_| BUD[n.min(4)])
        }
        47 => Some(STEM[(cluster(x, y / 4, 29) + (x % 2) as usize).min(5)]),
        48..=51 => pad(i, x, y),
        52..=55 => small_pad(i, x, y),
        60 => Some(BUD[n.min(4)]),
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
