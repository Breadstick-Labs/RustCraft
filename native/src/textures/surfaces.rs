//! Finishes for short blocks. Their sides start part of the way
//! down a 16-pixel face, including when carried.
use super::{grain, grove::soil};
type Rgb = [u8; 3];

pub(super) fn farmland(face: u32, x: u32, y: u32) -> Rgb {
    let n = grain(60, x, y);
    let lip = 2 + grain(60, x / 2, 0) % 2;
    if face == 2 || (face == 0 && y > lip) {
        return soil(x, y);
    }
    if face == 0 {
        return if y == lip {
            [97, 54, 40]
        } else {
            [119, 72, 48]
        };
    }
    // Dark furrows run the full length. Vary the broken clods on the ridges.
    let clod = grain(63, x / 2, y / 2) % 5;
    match (x % 4, n % 9) {
        (0, 0..=2) => [92, 53, 38],
        (0, _) | (1, 4..=6) => [68, 40, 34],
        (1, _) => [94, 54, 38],
        (_, 0) => [150, 111, 82],
        (_, 1) => [95, 57, 42],
        (2, _) if clod >= 2 => [155, 99, 60],
        _ if clod == 1 => [141, 81, 47],
        _ => [116, 69, 46],
    }
}

pub(super) fn mycelium(face: u32, x: u32, y: u32) -> Rgb {
    let n = grain(110, x, y);
    let lip = 3 + grain(90, x / 2, 0) % 3 + u32::from(x % 5 == 1);
    if face == 2 || (face == 0 && y > lip) {
        return soil(x, y);
    }
    if face == 0 && y == lip {
        return [90, 66, 78];
    }
    let vein = (x + y / 2 + grain(2, x / 4, y / 3) % 7) % 7;
    match (vein, n % 9) {
        (0, 0..=4) => [214, 188, 164],
        (0 | 1, _) => [177, 147, 157],
        (2, _) | (_, 0) => [119, 95, 125],
        _ => [148, 122, 142],
    }
}

// The cake occupies x/z 1..15 and the bottom eight side rows. Keep
// berries in from the rim so even the last serving carries a garnish.
pub(super) fn cake(face: u32, x: u32, y: u32) -> Rgb {
    let cream = [250, 235, 206];
    let crust = [138, 70, 38];
    let crumb = grain(92, x, y);
    if face == 2 {
        return if crumb % 4 == 1 { [170, 97, 52] } else { crust };
    }
    if face == 1 {
        for (cx, cy) in [(3, 4), (13, 4), (7, 8), (3, 11), (12, 11)] {
            if x == cx + 1 && y == cy - 1 {
                return [111, 149, 65];
            }
            if x.abs_diff(cx) <= 1 && (y == cy || y == cy - 1 && x <= cx || y == cy + 1 && x == cx)
            {
                return if y < cy && x < cx {
                    [252, 123, 99]
                } else if y > cy || x > cx {
                    [157, 32, 52]
                } else {
                    [211, 48, 60]
                };
            }
        }
        return if x.min(15 - x).min(y.min(15 - y)) == 1 {
            if (x + y) % 2 == 1 {
                [255, 247, 226]
            } else {
                [230, 195, 159]
            }
        } else if crumb.is_multiple_of(17) {
            [200, 143, 91]
        } else {
            cream
        };
    }
    if y <= 9 + u32::from(matches!(x, 2 | 6 | 7 | 12)) {
        return if y == 8 { [255, 248, 231] } else { cream };
    }
    match y {
        10 | 15 => crust,
        12 if crumb.is_multiple_of(3) => [213, 95, 79],
        12 => [250, 204, 143],
        _ if crumb.is_multiple_of(6) => [169, 93, 48],
        _ => [211, 137, 71],
    }
}

const INK: Rgb = [34, 27, 48];
const BRASS: Rgb = [226, 163, 65];
const JADE: Rgb = [57, 198, 180];

pub(super) fn enchanting(face: u32, x: u32, y: u32) -> Rgb {
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    let edge = a.min(b);
    if face == 1 {
        // Brass bindings, paired leaves of parchment, a ribbon at the spine.
        return match (a, y) {
            _ if edge == 0 => INK,
            (1..=2, _) if b <= 2 => JADE,
            _ if edge == 1 => BRASS,
            (7, 6..=11) => [143, 83, 47],
            (7, 12..=13) => [240, 91, 49],
            (3..=6, 5..=10) => {
                if y == 10 || a == 3 {
                    [191, 128, 69]
                } else if matches!(y, 6 | 8) && a < 6 {
                    [208, 151, 82]
                } else {
                    [255, 232, 160]
                }
            }
            (4..=5, 4) | (6, 11) => BRASS,
            _ if edge == 2 => [115, 27, 56],
            _ => [180, 46, 60],
        };
    }
    if face == 2 {
        return if edge == 1 { [79, 56, 96] } else { INK };
    }
    match (a, y) {
        (_, 4) => [164, 44, 61],
        (0, 5..=9) | (1..=3, 9) | (_, 5) => BRASS,
        (1 | 2, 6) => [164, 248, 213],
        (1..=3, 6..=8) => JADE,
        (4, 6..=9) | (0, 10..=15) | (_, 15) => INK,
        (7, 8..=10) | (6, 9) => [184, 101, 184],
        (2, 13) | (1..=3, 14) => [177, 115, 49],
        (_, 14) | (1, 10..=12) => [86, 64, 107],
        _ => [49, 38, 70],
    }
}

pub(super) fn portal_frame(face: u32, x: u32, y: u32) -> Rgb {
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    let teal = [35, 86, 75];
    let dark = [23, 52, 53];
    let stone = [205, 194, 134];
    let shadow = [142, 134, 88];
    if face == 2 {
        return if a.min(b) == 1 { teal } else { dark };
    }
    if face == 1 {
        // Keep the recessed socket centered around the four middle texels.
        return match (a.min(b), a.max(b)) {
            (0, _) | (5, _) => dark,
            (1, 1..=2) | (2, 2) => BRASS,
            (1..=2, 7) | (4, 7) => JADE,
            (1..=2, _) => stone,
            (3, _) => shadow,
            (4, _) => teal,
            (6, _) => [18, 36, 42],
            _ => [25, 66, 64],
        };
    }
    match (a, y) {
        (_, 4) | (0, _) | (_, 15) => dark,
        (6..=7, 6..=7) | (7, 8) => teal,
        (2, 6) | (7, 12) => BRASS,
        (1, 5..=9) | (_, 10) => shadow,
        (_, 5) => [231, 218, 166],
        (_, 6..=9) => stone,
        (_, 11) => [66, 125, 106],
        (1, 12..=14) => dark,
        _ => teal,
    }
}

pub(super) fn torch(face: u32, x: u32, y: u32) -> Rgb {
    let hot_x = matches!(x % 6, 1 | 2);
    let hot_y = matches!(y % 6, 1 | 2);
    match face {
        0 if y == 15 || y == 11 => [104, 57, 34],
        0 if x % 6 == 1 => [179, 109, 53],
        0 => [128, 70, 40],
        1 if hot_x && hot_y => [255, 249, 175],
        1 if hot_x || hot_y => [255, 205, 67],
        1 => [242, 121, 38],
        _ if hot_x => [165, 81, 39],
        _ => [87, 46, 38],
    }
}

// Rolled iron rim and short feet in the portable vessel's palette.
// The top also supplies the bottom of the bowl. The side wraps inside
// it, so the three marks line up with the water at 8, 11 and 14.
pub(super) fn cauldron(face: u32, x: u32, y: u32) -> Rgb {
    let edge = x.min(15 - x);
    let rim = edge.min(y.min(15 - y));
    let shadow = [31, 33, 46];
    let iron = [59, 65, 79];
    let steel = [90, 100, 110];
    let light = [132, 148, 156];
    let glint = [172, 188, 190];
    if face == 1 {
        return match rim {
            0 if (3..=7).contains(&x) || (3..=7).contains(&y) => glint,
            0 => light,
            1 => steel,
            2 => shadow,
            _ => [44, 49, 61],
        };
    }
    if face == 2 {
        return match (edge, y.min(15 - y), rim) {
            (1..=2, 1..=2, _) => steel,
            (0..=3, 0..=3, _) | (_, _, 3) => shadow,
            (_, _, 4) => iron,
            _ => [43, 47, 57],
        };
    }
    match (edge, y) {
        (3..=6, 0) => glint,
        (_, 0) => light,
        (_, 1) => steel,
        (7, 2 | 5 | 8) => light,
        (7, 3 | 6 | 9) => shadow,
        // Plain iron between rim and foot keeps the three fill marks
        // separate from the silhouette of the water surface.
        (_, 2 | 12) => shadow,
        (2, 4) => light,
        (2, 5) => shadow,
        (1..=3, 13..=14) => iron,
        (_, 13..=15) => shadow,
        (0, _) | (_, 3 | 10) => [45, 50, 63],
        (_, 11) => [77, 86, 99],
        (1, 4..=9) => steel,
        (2, 6..=9) | (3, 4..=7) => [72, 80, 92],
        _ => iron,
    }
}

pub(super) fn stand(face: u32, x: u32, y: u32) -> Rgb {
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    if face == 2 {
        return match a.min(b) {
            1 => [59, 56, 65],
            2 => [124, 116, 112],
            _ if grain(117, x / 2, y / 2).is_multiple_of(3) => [87, 80, 89],
            _ => [99, 96, 102],
        };
    }
    if face == 1 {
        // Recesses and ferrules on the arms line up with all three wells.
        return match (a, b) {
            (7, 7) => [255, 212, 87],
            (6, 6) | (1, _) | (_, 1) => [150, 68, 34],
            (2..=3, 7) | (7, 2..=3) => [76, 43, 46],
            _ => BRASS,
        };
    }
    match y {
        15 => [47, 42, 52],
        14 => [90, 88, 99],
        13 => [164, 95, 45],
        3 | 6 | 12 => [145, 54, 35],
        4 | 8 => [255, 200, 82],
        5 | 7 => [175, 98, 36],
        _ if x % 2 == 1 => [248, 177, 56],
        _ => [198, 114, 39],
    }
}

pub(super) fn dragon_egg(face: u32, x: u32, y: u32) -> Rgb {
    if face == 0 {
        match (x, y) {
            (5, 4) | (4, 5) => return [213, 165, 251],
            (5, 5) | (4, 6) | (6, 3) => return [137, 81, 182],
            _ => {}
        }
    }
    let row = y / 3;
    let offset = (x + 2 * (row % 2)) % 4;
    let sparkle = grain(122, x / 2, y / 2);
    if (x + 3 * y) % 11 == 1 && sparkle.is_multiple_of(3) {
        return if x % 3 == 1 {
            [195, 126, 239]
        } else {
            [125, 72, 185]
        };
    }
    match (face, offset, y % 3) {
        (1, 1..=2, 0) => [89, 59, 126],
        (1, _, _) => [55, 38, 87],
        (_, 1..=2, 2) | (_, 0, 1) => [28, 20, 48],
        (_, 1..=2, 0) if sparkle % 3 != 1 => [66, 42, 98],
        (2, _, _) => [34, 26, 54],
        _ => [45, 32, 72],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_water_height_reaches_a_mark_inside_the_cauldron() {
        use rustcraft_voxel::{Block, shape::cauldron_water};
        for level in 1..=3 {
            let water = cauldron_water(Block::cauldron(level)).unwrap();
            let row = 16 - u32::from(water.max[1]);
            assert!(cauldron(0, 7, row)[1] > cauldron(0, 6, row)[1] + 40);
            assert!(cauldron(0, 7, row)[1] > cauldron(0, 7, row + 1)[1] + 60);
        }
    }

    #[test]
    fn decoration_lands_on_visible_faces() {
        // The table and frame are only twelve texels tall.
        assert_eq!(enchanting(0, 2, 7), JADE);
        for x in 0..16 {
            for y in 0..16 {
                let socket = portal_frame(1, x, y);
                assert_eq!(socket, portal_frame(1, 15 - x, y));
                assert_eq!(socket, portal_frame(1, y, x));
            }
        }
        use rustcraft_voxel::{Block, shape};
        for slices in 1..=7 {
            let bounds = shape::at(Block::cake(slices), [Block::Air; 4], false).parts()[0];
            let left = u32::from(bounds.min[0]);
            assert!((left..15).any(|x| cake(1, x, 4) == [211, 48, 60]));
        }
    }
}
