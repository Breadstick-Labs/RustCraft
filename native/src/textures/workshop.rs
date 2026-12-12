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
        || (face == 0 && matches!(y, 2 | 6 | 15))
        || (face != 0 && matches!(y, 0 | 1 | 14 | 15))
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
