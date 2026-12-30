//! Workshop materials share the same 16-pixel grid as exported texture packs.
use super::grain;
type Rgb = [u8; 3];

// The courses break at four and eight texels for stairs and slabs.
// Let the latewood cross the repeating edge, with one closed knot.
pub(super) fn plank(x: u32, y: u32) -> Rgb {
    const GRAIN: [&[u8; 16]; 16] = [
        b"0244444333334553",
        b"1333322233444443",
        b"1233334444333332",
        b"0111222111122111",
        b"4433355431344444",
        b"3333322230333333",
        b"3223443331332222",
        b"1111221110111111",
        b"4455444333344444",
        b"3322333322333333",
        b"4433223444444333",
        b"1221111111122111",
        b"4433144333445554",
        b"3333033222333433",
        b"2333133334443332",
        b"1111011122111111",
    ];
    let swatch = GRAIN[y as usize][x as usize] - b'0';
    [
        [111, 81, 50],
        [133, 99, 61],
        [150, 115, 72],
        [166, 132, 83],
        [180, 145, 96],
        [192, 158, 108],
    ][swatch as usize]
}

// The two instruments share a walnut case. Only the record player
// has a hollow slot and a turned speaker cone.
pub(super) fn music(record: bool, face: u32, x: u32, y: u32) -> Rgb {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let edge = u.min(v);
    let light = x == edge || y == edge;
    if edge == 0 {
        return if light { [83, 48, 36] } else { [54, 33, 29] };
    }
    let vein = grain(25, x / 3, y / 2) % 5;
    if edge == 1 || face == 2 {
        return match (light, vein) {
            (true, 0..=1) => [161, 102, 71],
            (true, _) => [142, 86, 55],
            (false, 0) => [126, 75, 51],
            _ => [110, 63, 42],
        };
    }
    if record && face == 1 {
        return match (u, y) {
            (3.., 7) => [24, 17, 17],
            (3.., 8) => [44, 26, 23],
            (3.., 6) | (2, 7 | 8) => [91, 47, 33],
            (3.., 9) => [197, 128, 85],
            _ => match (y, vein) {
                (4 | 11, _) | (_, 0) => [119, 62, 42],
                (_, 1 | 2) => [143, 79, 53],
                _ => [161, 93, 63],
            },
        };
    }
    if record {
        match (7 - u).pow(2) + (7 - v).pow(2) {
            0..=1 => return [143, 80, 54],
            2..=5 => return [58, 32, 29],
            6..=9 => return [81, 48, 37],
            10..=13 => return [111, 60, 43],
            _ => {}
        }
    }
    // Small diagonal weave on the lid, deeper apertures on the sides.
    let hole = (x + y).is_multiple_of(2);
    match (face == 1, hole, vein) {
        (false, true, 0) => [57, 33, 29],
        (false, true, _) => [75, 41, 32],
        (true, true, _) => [90, 51, 38],
        (_, false, 0 | 1) => [135, 78, 51],
        (_, false, _) => [151, 91, 62],
    }
}

pub(super) fn bundle(face: u32, x: u32, y: u32) -> Rgb {
    if face == 0 {
        // The warning occupies the upper part of the band. It remains
        // readable over the gunmetal edge of an explosive cart.
        const LABEL: [&[u8; 16]; 5] = [
            b".TTTTT.N..N.TTT.",
            b"...T...NN.N..T..",
            b"...T...N.NN..T..",
            b"...T...N..N..T..",
            b"...T...N..N..T..",
        ];
        if (4..9).contains(&y) {
            return if LABEL[(y - 4) as usize][x as usize] == b'.' {
                if x.is_multiple_of(4) {
                    [207, 193, 180]
                } else {
                    [244, 235, 213]
                }
            } else if y == 4 {
                [63, 51, 55]
            } else {
                [39, 32, 39]
            };
        }
        let sticks = [[137, 32, 34], [232, 74, 50], [201, 46, 38], [177, 37, 36]];
        return match y {
            3 => [239, 202, 178],
            9 => [205, 184, 165],
            10 => [127, 30, 32],
            0 | 14 => sticks[x as usize % 4].map(|v: u8| v.saturating_add(14)),
            _ => sticks[x as usize % 4],
        };
    }
    let rim = (x.min(15 - x), y.min(15 - y));
    if face == 1 {
        match rim {
            (7, 7) => return [37, 30, 37],
            (6, 6..=7) | (7, 6) => return [86, 72, 71],
            (5, 7) | (7, 5) => return [164, 155, 142],
            _ => {}
        }
    }
    match (x % 4, y % 4) {
        (0 | 3, 0 | 3) => [99, 29, 35],
        (1 | 2, 1 | 2) => {
            if face == 1 {
                [148, 45, 40]
            } else {
                [194, 55, 43]
            }
        }
        (0, _) | (_, 0) => [247, 100, 68],
        _ => [195, 48, 38],
    }
}

pub(super) fn shelf(x: u32, y: u32) -> Rgb {
    let row = y % 8;
    if row == 0 || row == 7 || x == 0 || x == 15 {
        let oak = plank(x, y);
        return if row == 7 || x == 15 {
            oak.map(|v| v - v / 5)
        } else {
            oak
        };
    }
    // Short books and occasional single-width bindings break up the
    // rhythm at a distance. Paired capitals share a spine colour.
    let spines = if y < 8 {
        b"RrOBbGgRrTtYBb"
    } else {
        b"BbRrTtRrYGgRrO"
    };
    let i = (x - 1) as usize;
    let height = if y < 8 {
        [6, 6, 5, 5, 5, 4, 4, 6, 6, 5, 5, 4, 6, 6]
    } else {
        [5, 5, 6, 6, 5, 5, 4, 4, 5, 6, 6, 5, 5, 6]
    }[i];
    if row + height < 7 {
        return [54, 34, 27];
    }
    let spine = spines[i];
    let pigment = match spine.to_ascii_uppercase() {
        b'R' => [171, 47, 36],
        b'B' => [53, 85, 151],
        b'G' => [84, 137, 60],
        b'T' => [39, 132, 130],
        b'O' => [193, 84, 39],
        _ => [212, 160, 58],
    };
    let band = matches!(
        (y, x),
        (2, 1 | 2 | 12) | (5, 8 | 9) | (10, 3 | 4) | (13, 5 | 6 | 12 | 13)
    );
    let color = if band { [226, 173, 85] } else { pigment };
    if spine.is_ascii_lowercase() {
        color.map(|v| v - v / 3)
    } else if row == 1 {
        color.map(|v| v - v / 4)
    } else {
        color
    }
}

pub(super) fn chest(face: u32, x: u32, y: u32) -> Rgb {
    let edge = x.min(15 - x);
    if face == 0 && (5..=10).contains(&y) {
        match (edge, y) {
            (7, 5) => return [245, 249, 243],
            (7, 6..=8) => {
                return if x == 7 {
                    [196, 203, 201]
                } else {
                    [148, 159, 164]
                };
            }
            (7, _) | (6, 6..=9) => return [59, 45, 40],
            _ => {}
        }
    }
    let top = face == 1;
    let lip = if top { y.min(15 - y) } else { y.min(16 - y) };
    match (edge, lip) {
        (0..=1, _) | (_, 0..=1) => [55, 36, 27],
        (2, 2) => [94, 60, 37],
        (2, _) if x > 7 => [104, 63, 31],
        (2, _) => [134, 83, 42],
        (_, 2) if top || y > 7 => [104, 63, 31],
        _ if !top && y == 7 => [64, 40, 27],
        _ if !top && y == 8 => [136, 76, 30],
        _ if !top && y == 6 => [201, 127, 45],
        _ if y == 3 || !top && y == 9 || x == 3 && top && y < 4 => [224, 157, 73],
        _ if edge == 3 && x > 7 => [158, 90, 30],
        _ => match grain(54, x / 4, y) % 10 {
            0 | 1 => [180, 107, 36],
            2..=4 => [199, 126, 49],
            _ => [193, 117, 40],
        },
    }
}

pub(super) fn strongbox(face: u32, x: u32, y: u32) -> Rgb {
    let dx = x.min(15 - x);
    if face == 0 {
        match (dx, y) {
            // A steel shackle and a broad brass lock with a dark keyhole.
            (6 | 7, 3) | (5, 4 | 5) => return [204, 209, 186],
            (4 | 5, 7 | 10) => return [245, 212, 148],
            (6, 7..=8) | (7, 7..=9) => return [55, 35, 29],
            (5..=7, 6) => return [255, 232, 149],
            (5..=7, 7..=10) => return [231, 154, 51],
            (4..=7, 5..=11) => return [79, 48, 30],
            _ => {}
        }
    }
    match (dx, y) {
        (2, 2 | 13) => [222, 180, 96],
        (2, _) => [129, 100, 69],
        (1 | 3, _) => [80, 55, 40],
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
    if lit
        && face == 0
        && matches!(
            (u, y),
            (3..=4, 4) | (3..=5, 5..=6) | (2, 9) | (2..=4, 10) | (4..=7, 11) | (6, 10)
        )
    {
        return if matches!(y, 6 | 11) {
            [255, 182, 48]
        } else {
            [255, 241, 152]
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
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    if face == 1 {
        // Recess the nine working pads inside a worn mitred rim.
        return match (u, v) {
            (0, 0) => [70, 40, 26],
            (0, _) | (_, 0) => [92, 48, 31],
            (1, 1) => [183, 121, 69],
            (1, _) | (_, 1) if x == 1 || y == 1 => [202, 133, 77],
            (1, _) | (_, 1) => [143, 79, 45],
            (2 | 6, _) | (_, 2 | 6) => [95, 50, 36],
            (3, _) | (_, 3) => [166, 88, 53],
            _ if x == 7 || y == 7 => [209, 128, 75],
            _ => [189, 106, 63],
        };
    }

    // A mallet and pair of nippers hang beside a long-toothed saw.
    const HAMMER: [&[u8; 12]; 11] = [
        b"..p......p..",
        b".qqqq...h.h.",
        b"shhhhe..h.h.",
        b"shhddes..d..",
        b".ddtdd..de..",
        b"..ot...ehhe.",
        b"..ot...e..e.",
        b"..ot...w..w.",
        b"..ot...w..w.",
        b"..od...d..d.",
        b"..s....s..s.",
    ];
    const SAW: [&[u8; 12]; 11] = [
        b".....p......",
        b"...dddddd...",
        b"...dw..wd...",
        b"...dwwwwd...",
        b"....hhhhds..",
        b"....ehhds...",
        b"....ehhds...",
        b"....ehds....",
        b"....ehds....",
        b"....eds.....",
        b"....ds......",
    ];
    if (2..=13).contains(&x) && (3..=13).contains(&y) {
        let tool = if face == 0 { HAMMER } else { SAW };
        match tool[y as usize - 3][x as usize - 2] {
            b'p' => return [72, 51, 36],
            b'h' => return [206, 204, 186],
            b'e' => return [139, 140, 133],
            b'd' => return [76, 62, 49],
            b's' => return [109, 70, 39],
            b'q' => return [119, 106, 86],
            b't' => return [177, 93, 43],
            b'o' => return [103, 48, 25],
            b'w' => return [120, 56, 27],
            _ => {}
        }
    }
    match (u, y) {
        (_, 0) => [81, 43, 30],
        (_, 1) => [160, 90, 54],
        (_, 2) => [108, 53, 33],
        (0, _) => [66, 42, 26],
        (1, _) if y % 5 == 1 => [132, 83, 48],
        (1, _) => [99, 60, 32],
        (_, 3 | 15) => [126, 77, 43],
        (7, _) if x == 8 => [123, 78, 44],
        _ => plank(x, (y + 2) % 16),
    }
}

pub(super) fn furnace(lit: bool, face: u32, x: u32, y: u32) -> Rgb {
    // Ashlar on the casing, smoke at the mouth, a broad shadow under
    // the lintel. The live fire grows from a broken line of coals.
    let edge = x.min(15 - x);
    if face == 0 {
        match (edge, y) {
            (3.., 2) | (2.., 3) => return [73, 71, 70],
            (3.., 3..=5) => return if y == 5 { [47, 45, 45] } else { [27, 25, 29] },
            (2.., 6) => return [159, 155, 145],
            (3.., 7) => return [78, 76, 73],
            (4.., 8) | (3.., 9) | (2.., 10..=13) => {
                if edge == 2 || y == 8 || (edge == 3 && y == 9) {
                    return if lit { [91, 50, 39] } else { [55, 52, 54] };
                }
                if lit {
                    let tip = [11, 10, 12, 10, 9, 11, 12, 10, 9, 11][x as usize - 3];
                    if y >= tip {
                        return match y - tip {
                            0 => [235, 82, 22],
                            1 => [253, 149, 29],
                            2 => [255, 212, 55],
                            _ => [255, 245, 167],
                        };
                    }
                    return [121, 43, 26];
                }
                return if y == 13 { [44, 41, 43] } else { [23, 22, 25] };
            }
            (2.., 14) => return if lit { [190, 122, 65] } else { [119, 114, 111] },
            (3, 8) | (2, 9) | (1, 10..=13) => return [152, 147, 142],
            _ => {}
        }
    }
    const STONE: [&[u8; 16]; 16] = [
        b"1112222111222211",
        b"1344443223444331",
        b"2333333244433332",
        b"2333222233322332",
        b"1222111323222221",
        b"2122334432233311",
        b"2233343322344322",
        b"2333333212322332",
        b"1323222112222231",
        b"1212122234321112",
        b"2134332433332332",
        b"2333322333233432",
        b"1223212232133322",
        b"1232112221222321",
        b"1122222122232211",
        b"0111110111211110",
    ];
    let n = STONE[y as usize][x as usize] - b'0';
    [
        [64, 63, 65],
        [85, 84, 85],
        [109, 108, 108],
        [127, 126, 123],
        [148, 147, 141],
    ][n as usize]
}
