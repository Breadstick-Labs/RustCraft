//! Finishes for short blocks. Their sides start part of the way
//! down a 16-pixel face, including when carried.
use super::{grain, grove::soil};
type Rgb = [u8; 3];

pub(super) fn farmland(face: u32, x: u32, y: u32) -> Rgb {
    let ground = soil(x, y);
    let cut = [3, 4, 3, 3, 4, 2, 3, 4, 4, 3, 3, 2, 3, 3, 4, 2][x as usize];
    if face == 2 || face == 0 && y > cut {
        return ground;
    }
    if face == 0 {
        return if y == cut {
            ground.map(|v| v - v / 5)
        } else {
            ground.map(|v| v - v / 8)
        };
    }
    // Each furrow loosens into the neighbouring clods. A lifted
    // shoulder catches light across the top but stops at the edge.
    let drift = grain(64, x / 4, y / 3) % 9;
    let channel = (x + u32::from(drift == 0)) % 4;
    match (channel, drift) {
        (0, 0..=6) => ground.map(|v| v - v / 3),
        (1, 2..=4) => [86, 53, 35],
        (2, 0..=4) => ground.map(|v| v + v / 7),
        _ => ground,
    }
}

pub(super) fn mycelium(face: u32, x: u32, y: u32) -> Rgb {
    let lip = [4, 5, 3, 4, 7, 5, 3, 3, 4, 4, 6, 5, 3, 4, 5, 4][x as usize];
    if face == 2 || face == 0 && y > lip {
        return soil(x, y);
    }
    if face == 0 && y == lip {
        return [76, 54, 46];
    }
    let strand = if face == 0 {
        matches!(
            (x, y),
            (3, 2..=3) | (4, 3..=5) | (9, 2..=3) | (10, 4) | (13, 2) | (14, 3)
        )
    } else {
        matches!(
            (x, y),
            (2..=4, 4)
                | (4, 5)
                | (5, 6)
                | (3, 3)
                | (6, 7..=9)
                | (5, 10)
                | (7..=8, 7)
                | (12, 1..=2)
                | (11, 3)
                | (10, 4)
                | (13, 3)
                | (14, 4)
                | (11, 12)
                | (12, 13..=14)
                | (13, 12)
                | (10, 11)
                | (9, 11)
                | (0..=1, 12)
                | (2, 13)
        )
    };
    let cluster = grain(110, x / 2, y / 2) % 9;
    if strand && cluster != 0 {
        return [164, 134, 122];
    }
    match (cluster, grain(111, x, y) % 7) {
        (_, 0) => [105, 83, 75],
        (0..=2, 1..=3) => [122, 102, 101],
        (3..=5, 2..=4) => [96, 85, 93],
        _ => [115, 96, 100],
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
    let crystal = |u, v| match (u, v) {
        (0, 0) | (1, 1) => [215, 255, 241],
        (0, _) | (_, 0) => [138, 235, 220],
        (3, _) => [32, 138, 137],
        _ => JADE,
    };
    let rock = match grain(116, x / 2, y / 2) % 8 {
        0 => [56, 42, 78],
        1 | 2 => [37, 28, 55],
        3 => [21, 16, 32],
        _ => [28, 22, 41],
    };
    if face == 1 {
        if a < 4 && b < 4 && a + b <= 5 {
            return crystal(a, b);
        }
        let shadow = (7 - a).pow(2) + 2 * (7 - b).pow(2);
        return match (a.min(b), shadow) {
            (0, _) => [104, 12, 35],
            (1, _) => [180, 36, 55],
            (_, 0..=9) => [93, 13, 37],
            (_, 10..=17) => [132, 19, 44],
            _ if grain(6, x / 3, y / 2).is_multiple_of(4) => [163, 26, 49],
            _ => [176, 24, 45],
        };
    }
    if face == 2 {
        return rock;
    }
    match (a, y) {
        (0..=3, 4..=7) => crystal(a, y - 4),
        (0..=2, 8) => [20, 92, 98],
        (_, 4) => [201, 39, 59],
        (_, 5) => [154, 22, 47],
        (5..=7, 6) | (6..=7, 7) => [104, 17, 40],
        (3, 8) | (4, 7) => INK,
        _ => rock,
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
    if face == 1 {
        return match rim {
            0 if x == 0 || y == 0 => [120, 118, 122],
            0 => [94, 93, 99],
            1 => [69, 68, 73],
            2 => [28, 27, 32],
            _ => [43, 42, 48],
        };
    }
    if face == 2 {
        return match (edge, y) {
            (7, 2 | 5 | 8) => [120, 119, 124],
            (7, 3 | 6 | 9) => [39, 39, 44],
            (_, 0) => [87, 86, 90],
            (_, 1) => [60, 58, 64],
            _ if rim < 4 => [44, 43, 49],
            _ => [52, 51, 56],
        };
    }
    // Keep the three fill marks just inside the mouth. Sparse pitting
    // interrupts the broad sides, strongest beneath the rolled lip.
    match (edge, y) {
        (_, 0) => [98, 98, 105],
        (_, 1) => [76, 75, 81],
        (_, 2) => [44, 43, 49],
        (_, 12) => [51, 50, 55],
        (_, 13) => [33, 33, 38],
        (_, 14..=15) => [51, 50, 55],
        (0, _) => [53, 52, 57],
        _ => match grain(118, x / 2, y / 2) % 10 {
            0 => [52, 51, 57],
            1 | 2 => [61, 60, 65],
            3 => [79, 77, 82],
            _ => [69, 68, 74],
        },
    }
}

pub(super) fn stand(face: u32, x: u32, y: u32) -> Rgb {
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    if face == 2 {
        return match y {
            5 => [115, 58, 42],
            6 => [92, 71, 67],
            _ => [65, 60, 62],
        };
    }
    if face == 1 {
        return match (a, b) {
            (7, 7) => [255, 228, 105],
            (5..=6, 7) | (7, 5..=6) => [63, 61, 63],
            _ => match grain(117, x / 2, y / 2) % 5 {
                0 => [94, 90, 87],
                1 | 2 => [120, 116, 112],
                _ => [142, 137, 128],
            },
        };
    }
    match y {
        15 => [59, 54, 55],
        14 => [103, 97, 95],
        1 | 2 if a == 7 => [255, 220, 83],
        3..=5 if a == 7 => [62, 55, 52],
        3..=6 if a < 7 => [55, 52, 53],
        7..=11 if x == 7 => [251, 180, 43],
        7..=11 => [209, 121, 32],
        12 | 13 => [161, 76, 28],
        _ => [234, 170, 51],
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
            assert!(cauldron(2, 7, row)[1] > cauldron(2, 6, row)[1] + 40);
            assert!(cauldron(2, 7, row)[1] > cauldron(2, 7, row + 1)[1] + 60);
            assert!(cauldron(0, 7, row)[1] < 90);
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
