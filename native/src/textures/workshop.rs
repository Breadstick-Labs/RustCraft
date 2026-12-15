//! Workshop materials share the same 16-pixel grid as exported texture packs.
use super::grain;
type Rgb = [u8; 3];

pub(super) fn plank(x: u32, y: u32) -> Rgb {
    let row = y / 4;
    let i = (x + 7 * row) % 16;
    if y % 4 == 3 || i == 0 {
        return [113, 76, 47];
    }
    if i == 1 && y % 4 == 1 {
        return [137, 91, 54];
    }
    let grain = grain(22, i / 4, y) % 11;
    if y.is_multiple_of(4) {
        [191, 146, 91]
    } else if grain <= 2 {
        [157, 110, 66]
    } else {
        [174, 127, 76]
    }
}

pub(super) fn shelf(x: u32, y: u32) -> Rgb {
    let k = y % 8;
    if k == 0 || x == 0 || x == 15 {
        return [149, 95, 56];
    }
    if k == 1 {
        return [79, 48, 37];
    }
    let roll = grain(6, x.div_ceil(2), y / 8);
    if k < 2 + roll % 3 {
        return [52, 35, 35];
    }
    let color = [
        [167, 57, 43],
        [52, 120, 130],
        [187, 124, 60],
        [93, 128, 74],
        [104, 69, 113],
        [60, 83, 116],
        [185, 72, 49],
    ][(roll / 5 % 7) as usize];
    if k == 5 && roll.is_multiple_of(3) {
        [219, 159, 90]
    } else if x.is_multiple_of(2) {
        color.map(|v| v - v / 4)
    } else {
        color
    }
}

pub(super) fn chest(face: u32, x: u32, y: u32) -> Rgb {
    if face == 0 && (6..=9).contains(&x) && (5..=9).contains(&y) {
        return match (x, y) {
            (6 | 9, _) | (_, 9) => [73, 53, 42],
            (7 | 8, 5 | 6) => [255, 213, 112],
            (7, 8) => [97, 65, 42],
            _ => [204, 144, 58],
        };
    }
    if matches!(x, 0 | 1 | 14 | 15)
        || (face != 1 && matches!(y, 2 | 6 | 15))
        || (face == 1 && matches!(y, 0 | 1 | 14 | 15))
    {
        [81, 48, 33]
    } else if matches!(y, 3 | 7) || x == 2 {
        [209, 145, 69]
    } else if matches!(y, 5 | 11 | 14) {
        [134, 77, 40]
    } else {
        [172, 101, 49]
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
        (1 | 14, 1 | 11) => [224, 156, 67],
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
    if edge == 0 || y == 15 || y == 7 || (x + (y / 4) * 3).is_multiple_of(9) && face != 0 {
        [78, 78, 78]
    } else if y == 0 || edge == 1 || y == 6 {
        [150, 147, 139]
    } else if y < 7 {
        [119, 119, 116]
    } else {
        [97, 98, 102]
    }
}
