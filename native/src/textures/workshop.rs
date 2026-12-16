//! Workshop materials share the same 16-pixel grid as exported texture packs.
use super::grain;
type Rgb = [u8; 3];

pub(super) fn plank(x: u32, y: u32) -> Rgb {
    // Two alternating courses meet at the half-slab seam. Break up
    // the long grain with a single small knot in the third board.
    let seam = [0, 8, 0, 8][(y / 4) as usize];
    let i = (x + seam) % 16;
    match (i, y % 4) {
        (0, _) => [118, 81, 51],
        (_, 3) => [132, 89, 54],
        (1..=11, 0) if y != 8 => [194, 149, 94],
        (9..=10, 1) if y == 9 => [133, 90, 54],
        (8..=11, 2) if y == 10 => [188, 135, 74],
        (1, 1) | (15, 2) => [150, 103, 63],
        (_, 0) => [182, 134, 81],
        _ => match grain(22, i / 3, y) % 6 {
            0 => [162, 117, 69],
            1 | 2 => [181, 133, 79],
            _ => [173, 126, 75],
        },
    }
}

// A small square speaker and a round, dark turntable. A slotted top
// and a brass spindle make the two music blocks readable from above.
pub(super) fn music(record: bool, face: u32, x: u32, y: u32) -> Rgb {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let rim = u.min(v);
    let grille = if (x + y).is_multiple_of(2) {
        [88, 53, 38]
    } else {
        [129, 79, 48]
    };
    match (face, rim) {
        (_, 0) => [75, 45, 34],
        (_, 1) if x == 1 || y == 1 => [184, 116, 62],
        (_, 1) => [114, 66, 41],
        (_, 2) if u == v => [218, 154, 74],
        (2, _) => plank(x, y),
        (1, _) if record => match (u, v) {
            (3..=7, 7) => [36, 27, 29],
            (3..=7, 6) if y == 9 => [208, 136, 63],
            (4..=7, 5) if y == 5 => [105, 53, 35],
            _ => [146, 77, 41],
        },
        (1, _) => match (u, v) {
            (4 | 5, 3..=6) | (7, 4..=7) => [83, 45, 37],
            (3, 3..=6) | (6, 4..=7) => [218, 138, 70],
            _ => [157, 90, 53],
        },
        _ if record => {
            let d = (7 - u).pow(2) + (7 - v).pow(2);
            match d {
                0..=1 => [232, 163, 66],
                2..=5 => [130, 58, 39],
                6..=11 => [47, 41, 44],
                12..=19 => [73, 61, 58],
                20..=24 => [48, 38, 34],
                _ => [151, 83, 44],
            }
        }
        (_, 2) => [85, 47, 34],
        _ => grille,
    }
}

pub(super) fn bundle(face: u32, x: u32, y: u32) -> Rgb {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    if face == 0 {
        // A single warning diamond on the paper band, still visible
        // at the small scale of an inventory slot.
        let mark = (7 - u) + (7 - v);
        return match (y, x % 4) {
            (5..=10, _) if mark <= 1 => [65, 43, 40],
            (5..=10, _) if mark == 2 => [151, 61, 44],
            (5..=10, _) => [239, 216, 174],
            (4 | 11, _) => [131, 44, 37],
            (_, 0) => [147, 45, 41],
            (_, 1) => [227, 91, 61],
            (_, 2) => [206, 69, 50],
            _ => [180, 55, 45],
        };
    }
    match (x % 4, y % 4) {
        _ if u.min(v) >= 6 => [67, 50, 47],
        (0 | 3, 0 | 3) => [128, 40, 37],
        (1 | 2, 1) => [232, 102, 65],
        (1 | 2, 2) => [177, 54, 41],
        _ => [205, 72, 49],
    }
}

pub(super) fn shelf(x: u32, y: u32) -> Rgb {
    // Two shelves of different-height volumes. Each spine has a
    // sunlit left edge and casts a little shade on its neighbour.
    let row = y % 8;
    if x == 0 || x == 15 || row == 0 {
        return if x == 15 {
            [103, 64, 40]
        } else {
            [165, 106, 59]
        };
    }
    let book = x.div_ceil(2) - 1;
    let (order, height) = if y < 8 {
        ([2, 1, 0, 5, 3, 2, 0], [5, 6, 4, 5, 5, 4, 6])
    } else {
        ([0, 3, 5, 2, 4, 0, 3], [6, 5, 6, 4, 6, 4, 5])
    };
    let i = book as usize;
    if row + height[i] < 8 {
        return [57, 36, 31];
    }
    let color = [
        [180, 61, 47],
        [56, 128, 121],
        [196, 128, 61],
        [102, 133, 64],
        [114, 73, 116],
        [60, 91, 126],
    ][order[i]];
    if row == 6 && (book + y / 8).is_multiple_of(3) {
        [231, 171, 92]
    } else if x.is_multiple_of(2) {
        color.map(|v| v - v / 4)
    } else {
        color
    }
}

pub(super) fn chest(face: u32, x: u32, y: u32) -> Rgb {
    if face == 0 && (6..=9).contains(&x) && (5..=10).contains(&y) {
        return match (x, y) {
            (6 | 9, _) | (_, 10) => [73, 53, 42],
            (7 | 8, 5 | 6) => [255, 215, 126],
            (7, 8 | 9) => [93, 62, 42],
            _ => [208, 142, 57],
        };
    }
    let edge = x.min(15 - x);
    let end = y.min(15 - y);
    let base = if face == 1 { x } else { y };
    match (edge, end) {
        (1, 1) => [197, 137, 78],
        (0, _) | (_, 0) => [72, 43, 30],
        (1, _) | (_, 1) => [100, 58, 34],
        _ if face != 1 && y == 6 => [79, 44, 28],
        _ if y == 2 || x == 2 || face != 1 && y == 7 => [224, 158, 77],
        _ if base == 10 || face == 1 && base == 5 => [145, 84, 39],
        _ if base == 11 || face == 1 && base == 6 => [205, 136, 64],
        _ if grain(54, x / 4, y).is_multiple_of(5) => [166, 98, 43],
        _ => [183, 112, 48],
    }
}

pub(super) fn strongbox(face: u32, x: u32, y: u32) -> Rgb {
    let dx = x.min(15 - x);
    if face == 0 {
        match (dx, y) {
            // A steel shackle and a broad brass lock with a dark keyhole.
            (6 | 7, 3) | (5, 4 | 5) => return [204, 209, 186],
            (6, 7..=8) | (7, 7..=9) => return [55, 35, 29],
            (5..=7, 6) => return [255, 232, 149],
            (5..=7, 7..=10) => return [231, 154, 51],
            (4..=7, 5..=11) => return [79, 48, 30],
            _ => {}
        }
    }
    match (dx, y) {
        (2, 2 | 13) => [222, 180, 96],
        (2, _) => [110, 110, 101],
        (1 | 3, _) => [50, 47, 47],
        (_, 6) if face != 1 => [60, 34, 29],
        (_, 7) if face != 1 => [186, 110, 54],
        (_, 0 | 15) | (0, _) => [65, 34, 24],
        _ if y % 4 == 3 => [94, 44, 30],
        _ => [141, 69, 39],
    }
}

pub(super) fn dispenser(face: u32, x: u32, y: u32) -> Rgb {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let edge = u.min(v);
    if face == 0 && u + v >= 7 && edge >= 2 {
        return if u + v >= 11 && edge >= 5 {
            if y == 10 { [74, 69, 64] } else { [37, 36, 42] }
        } else if u + v >= 9 && edge >= 4 {
            if y < 8 { [62, 60, 59] } else { [126, 129, 123] }
        } else if y < 8 {
            [187, 183, 169]
        } else {
            [84, 85, 89]
        };
    }
    match (u, v, edge) {
        (_, _, 0) => [71, 71, 72],
        (2, 2, _) => [213, 197, 147],
        (1..=3, 1..=3, _) => [84, 86, 88],
        (_, _, 1) => [153, 154, 144],
        (_, 5, _) if face != 0 && u > 3 => [98, 101, 102],
        _ => [124, 129, 126],
    }
}

pub(super) fn piston(sticky: bool, face: u32, x: u32, y: u32) -> Rgb {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let edge = u.min(v);
    if face == 1 {
        return match (u, v, edge) {
            (1, 1, _) => [236, 203, 129],
            (0..=2, 0..=2, _) => [81, 82, 78],
            (_, _, 0) => [93, 55, 34],
            (_, _, 1) => [217, 156, 85],
            (_, _, 2) => [117, 75, 40],
            (_, _, 3) if sticky => [85, 123, 44],
            _ if sticky && matches!((x, y), (4..=6, 4) | (4, 5..=6) | (10..=11, 9)) => {
                [205, 232, 122]
            }
            _ if sticky && grain(29, x / 2, y / 2).is_multiple_of(4) => [126, 171, 60],
            _ if sticky => [153, 193, 79],
            _ if y == 7 || x == 7 && y > 7 => [123, 74, 42],
            _ if y == 8 || y == 3 => [222, 158, 88],
            _ => [184, 117, 59],
        };
    }
    match (u, v) {
        (1, 1) => [209, 184, 119],
        (0, _) | (_, 0) | (2, _) => [66, 66, 67],
        (1, _) | (_, 1) => [151, 153, 145],
        (_, 2..=3) if face == 0 => [167, 102, 56],
        (_, 4) if face == 0 => [100, 62, 37],
        _ if edge == 5 => [87, 87, 85],
        _ => [114, 117, 114],
    }
}

pub(super) fn pumpkin(lit: bool, face: u32, x: u32, y: u32) -> Rgb {
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    if face == 1 {
        return match (u, v) {
            (7, 7) => [150, 144, 63],
            (6..=7, 6..=7) => [101, 82, 39],
            _ if u == v || u == 7 || v == 7 => [179, 79, 24],
            _ if u.abs_diff(v) == 1 => [242, 148, 42],
            _ => [212, 110, 28],
        };
    }
    if face == 0
        && matches!(
            (u, y),
            (3..=4, 4) | (3..=5, 5..=6) | (2, 9) | (2..=4, 10) | (4..=7, 11) | (6, 10)
        )
    {
        return if lit {
            if matches!(y, 6 | 11) {
                [255, 182, 48]
            } else {
                [255, 241, 152]
            }
        } else {
            [70, 37, 25]
        };
    }
    match (u, v) {
        (_, 0) => [165, 69, 19],
        (0 | 4, _) => [173, 76, 24],
        (1 | 5, _) => [241, 140, 39],
        _ => [219, 111, 26],
    }
}

pub(super) fn table(face: u32, x: u32, y: u32) -> Rgb {
    if face == 2 {
        return plank(x, y);
    }
    if face == 1 {
        return if matches!(x, 0 | 15) || matches!(y, 0 | 15) {
            [68, 43, 35]
        } else if x.is_multiple_of(5) || y.is_multiple_of(5) {
            [112, 66, 45]
        } else if x % 5 == 1 || y % 5 == 1 {
            [221, 157, 94]
        } else {
            [186, 119, 65]
        };
    }
    match (x, y) {
        (1 | 14, 1 | 11) => [212, 163, 91],
        (1 | 14, 4..=9 | 13..=15) => [122, 76, 44],
        (3 | 12, 5..=8) => [122, 76, 45],
        (3 | 12, 4 | 9) => [203, 132, 62],
        (_, 0..=2) | (0..=2 | 13..=15, _) | (_, 10..=11) => [95, 56, 37],
        (_, 3 | 12) => [61, 38, 32],
        (4..=11, 5..=8) => match (x, y) {
            (6..=9, 6) => [224, 167, 88],
            (6..=9, 7) => [92, 54, 31],
            (4 | 11, _) | (_, 8) => [122, 76, 45],
            _ => [167, 105, 55],
        },
        _ => [148, 88, 46],
    }
}

pub(super) fn furnace(lit: bool, face: u32, x: u32, y: u32) -> Rgb {
    let edge = x.min(15 - x);
    if face == 0 {
        if (3..=5).contains(&y) && edge >= 3 {
            return if y == 5 {
                [157, 151, 133]
            } else {
                [43, 40, 44]
            };
        }
        if (8..=13).contains(&y) && edge >= 2 + u32::from(y == 8) {
            return if !lit || edge == 2 || y == 8 {
                [44, 37, 40]
            } else if y == 13 {
                [154, 54, 30]
            } else if y + (x * 7) % 4 > 13 {
                [255, 219, 96]
            } else if y >= 10 || matches!(x, 5 | 10) {
                [249, 123, 37]
            } else {
                [144, 48, 29]
            };
        }
    }
    if face == 0 && matches!((edge, y), (2, 8) | (3, 7) | (1, 9..=12)) {
        [168, 167, 151]
    } else if edge == 0 || y == 15 || y == 7 || (x + (y / 4) * 3).is_multiple_of(9) && face != 0 {
        [78, 78, 78]
    } else if y == 0 || edge == 1 || y == 6 {
        [150, 147, 139]
    } else if grain(61, x / 3, y / 2).is_multiple_of(4) {
        [110, 109, 110]
    } else if y < 7 {
        [125, 123, 118]
    } else {
        [97, 98, 102]
    }
}
