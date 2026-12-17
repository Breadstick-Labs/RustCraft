//! One generated 16×16 face per glaze. The packed material selects a
//! quarter-turn, so terrain, pickups and the wrist share the same paint.
use super::{Rgba, RgbaImage};
use rustcraft_voxel::Block;

// 400..434 are skins. Leave 480 for item sprites, 509..512 for special materials.
const FIRST: u32 = 434;
pub(crate) const CLAY: u32 = 82 * 3 + 1;

pub(crate) fn selector(block: Block, turn: u32) -> u32 {
    debug_assert!(turn < 4);
    let raw = FIRST + turn * 16 + u32::from(block.variant());
    raw + u32::from(raw >= 480)
}

pub(crate) fn decode(tile: u32) -> Option<(u8, u32)> {
    if !(FIRST..499).contains(&tile) || tile == 480 {
        return None;
    }
    let index = tile - FIRST - u32::from(tile > 480);
    Some(((index % 16) as u8, index / 16))
}

// UV increases east on horizontal and Z faces, south on X faces.
// A signpost points back at its placer from above, right on the front,
// down on the viewer's left and up on the right.
pub(crate) fn turn(facing: u8, axis: usize, positive: bool) -> u32 {
    let front = u32::from(facing);
    let side = match (axis, positive) {
        (1, true) => return front,
        (1, false) => return (front + 2) % 4,
        (2, false) => 0,
        (0, true) => 1,
        (2, true) => 2,
        _ => 3,
    };
    match (4 + side - front) % 4 {
        1 => 2,
        3 => 0,
        _ if front < 2 => 3,
        _ => 1,
    }
}

/// Inverse quarter-turns. Keep integer texel addressing in step with voxel.wgsl.
pub(crate) fn texel(color: u8, turn: u32, x: u32, y: u32) -> (u32, u32) {
    let (u, v) = match turn {
        0 => (x, y),
        1 => (y, 15 - x),
        2 => (15 - x, 15 - y),
        _ => (15 - y, x),
    };
    (u32::from(color) * 16 + u, v)
}

// Ground, shadow, inlay and highlight. Most patterns fold about the
// diagonal, allowing four rotated corners to make a larger medallion.
const INKS: [[u32; 4]; 16] = [
    [0xf9f2dc, 0x215584, 0x53b5c5, 0xffcd50],
    [0xf28c32, 0x0b7178, 0x19b5a6, 0xffdf9e],
    [0xbe43ad, 0x722071, 0xed6ed6, 0xffcfed],
    [0x48b0df, 0x1d448a, 0x2681b4, 0xddfaff],
    [0xf4bb36, 0xb46925, 0xffde57, 0xfff1b0],
    [0x8ac53f, 0x367837, 0xf5b736, 0xffed9e],
    [0xe592ac, 0xb8527a, 0xfca8bc, 0xffe0cc],
    [0x485258, 0x232c35, 0x687479, 0xbac2bd],
    [0xadafae, 0x535e68, 0x218a91, 0xf6f4eb],
    [0x168a92, 0x153e59, 0x306279, 0x80ddd7],
    [0x963fc0, 0x41155a, 0x652286, 0xcf68e3],
    [0x394eac, 0x161e55, 0x2b2e87, 0x6499ec],
    [0x845235, 0x50352d, 0x17808a, 0xdca56d],
    [0x638532, 0x30452c, 0x98bc54, 0xe0e7b3],
    [0xd2543e, 0x8e282c, 0xb33730, 0xfe9870],
    [0x26232d, 0x100f19, 0x941838, 0xe14c3a],
];

fn pattern(color: u32, x: i32, y: i32) -> usize {
    let (u, v) = (x.min(y), x.max(y));
    let d = v - u;
    let r = u * u + v * v;
    let s = x + y;
    let mid = (2 * x - 15).abs() / 2;
    let center = (x - 8).pow(2) + (y - 8).pow(2);
    match color {
        // Porcelain tiles with a gold sunburst and a nested blue arch.
        0 => match r {
            0..=3 | 68..=95 => 1,
            4..=22 | 122..=161 => 2,
            _ if s > 23 || (u < 2 && v < 8) => 3,
            _ => 0,
        },
        // A citrus slice segmented with turquoise.
        1 => match r {
            0..=13 | 146..=176 => 1,
            14..=29 | 177..=220 => 2,
            _ if u == 0 || d == 0 || (v - 2 * u).abs() <= 1 => 3,
            _ => 0,
        },
        // A directional arrow, with an enamel rim and a split tail.
        2 => match (mid, y) {
            (0..=1, 4..=13) | (0..=3, 6..=7) => 1,
            _ if (2..=8).contains(&y) && mid + 2 <= y => 1,
            _ if (1..=9).contains(&y) && mid < y || mid == 2 && (9..=14).contains(&y) => 3,
            _ if (mid + y) % 5 < 2 => 2,
            _ => 0,
        },
        // A chain of wind-blown diamonds.
        3 => match (s + d / 3) % 14 {
            0 | 1 => 3,
            2..=4 => 1,
            8..=10 if d > 2 => 2,
            _ => 0,
        },
        // Sunflower seed heads around a gilded center.
        4 => match (r, center) {
            (_, 0..=4) | (0..=8, _) => 1,
            (_, 5..=16) | (55..=72, _) => 3,
            _ if d <= 1 || u <= 1 => 2,
            _ => 0,
        },
        // Linden leaves and amber stems.
        5 => match (s, d) {
            (0..=4 | 18..=20, _) => 3,
            (_, 0..=1) => 2,
            (5..=17, 2..=6) => 1,
            (21.., _) if u < 11 => 1,
            _ => 0,
        },
        // A scalloped shell.
        6 => match r {
            0..=9 | 82..=112 | 252..=305 => 1,
            10..=21 | 113..=136 | 306..=347 => 3,
            _ if d % 5 < 2 => 2,
            _ => 0,
        },
        // An iron rosette.
        7 => match (s, d) {
            (0..=5 | 15..=16, _) => 1,
            (6..=7, _) | (9..=12, 0..=2) | (26.., _) => 3,
            (_, 0..=1) | (_, 7..=9) => 2,
            _ => 0,
        },
        // Silver braid with turquoise knots.
        8 => match (d, s) {
            (0..=1, 0..=10 | 18..) => 3,
            (2..=3 | 10..=11, _) => 1,
            (_, 12..=17) => 2,
            _ => 0,
        },
        // A tide mask with two nacre rims and a forked chin. Folding
        // across the diagonal keeps its corners continuous on a turn.
        9 => {
            let eye = (s - 11).abs() + (d - 7).abs();
            let chin = (s - 18).abs() + d;
            match (s, d) {
                _ if eye < 4 => 1,
                (..=10, _) if eye == 4 => 3,
                _ if eye == 4 => 2,
                (18..=22, 3..=5) => 1,
                _ if chin <= 2 => 1,
                (15, ..=3) | (20, ..=2) => 3,
                _ if v <= 2 || s >= 29 || d >= 14 => 3,
                _ if s <= 5 || s >= 25 || d > 11 || chin == 4 => 2,
                _ => 0,
            }
        }
        // An amethyst guard and alternating bands on the grip.
        10 => match (mid, y) {
            (0, 1 | 3 | 5 | 7) | (2..=4, 7) | (6, 5) | (1, 13) => 3,
            (0..=1, 0..=7) | (0..=5, 8..=9) | (5..=6, 6..=7) | (6, 8) => 1,
            (0, 10..) | (2..=3, 6) | (4, 5) | (7, 5..=7) => 2,
            (1, 10..=12) | (2..=3, 0..=4) | (6..=7, 12..) => 3,
            _ if (y + mid) % 7 < 2 => 2,
            _ => 0,
        },
        // Narrow blue waves.
        11 => match (v + (u - 7).abs() / 2) % 7 {
            0 => 3,
            1..=2 => 2,
            5..=6 => 1,
            _ => 0,
        },
        // Inlaid compass points.
        12 => match (d, s) {
            (0..=1, 0..=18) | (_, 27..) => 2,
            (_, 11..=13) | (11.., _) => 1,
            _ if d < 5 || u < 2 => 3,
            _ => 0,
        },
        // Fern fronds.
        13 => match (d, (2 * v - u) % 8) {
            (0..=1, _) => 1,
            (_, 0) => 3,
            (_, 1..=3) => 2,
            _ => 0,
        },
        // Vermilion meander.
        14 => match (u, v) {
            (0..=2, 0..=10) | (3..=10, 10..=12) | (6..=8, 6..=9) => 1,
            (3, 4..=9) | (4..=5, 9) => 3,
            _ if d > 7 => 2,
            _ => 0,
        },
        // Ember tracery on charcoal.
        _ => match (d, s) {
            (0..=1, 0..=16) | (_, 20..=21) => 1,
            (3, 4..=15) | (10.., 15) => 3,
            (4..=5, _) | (_, 17..=18) => 2,
            _ => 0,
        },
    }
}

pub(crate) fn row(pack: &RgbaImage) -> RgbaImage {
    // Borrow the clay top's fine grain. A transparent spare face cannot
    // erase a motif. The source PNG remains byte-for-byte untouched.
    RgbaImage::from_fn(256, 16, |u, y| {
        let (color, x) = (u / 16, u % 16);
        let index = pattern(color, x as i32, y as i32);
        let ink = INKS[color as usize][index];
        let [r, g, b, a] = pack[(CLAY % 16 * 16 + x, CLAY / 16 * 16 + y)]
            .0
            .map(i32::from);
        let grain = ((3 * r + 6 * g + b) / 10 - 150) * a / (3 * 255);
        let channel = |value: u32| ((value & 255) as i32 + grain).clamp(0, 255) as u8;
        Rgba([channel(ink >> 16), channel(ink >> 8), channel(ink), 255])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magenta_points_at_the_placer_on_top_and_to_the_right_on_the_front() {
        let sides = [(2, false), (0, true), (2, true), (0, false)];
        for (i, &(axis, positive)) in sides.iter().enumerate() {
            let facing = i as u8;
            let (left, left_sign) = sides[(i + 1) % 4];
            let (right, right_sign) = sides[(i + 3) % 4];
            assert_eq!(turn(facing, 1, true), i as u32);
            assert_eq!(turn(facing, axis, positive), if i < 2 { 3 } else { 1 });
            assert_eq!(turn(facing, left, left_sign), 2);
            assert_eq!(turn(facing, right, right_sign), 0);
        }
    }

    #[test]
    fn custom_clay_modulates_but_cannot_erase_the_glaze_or_rewrite_a_pack() {
        let mut pack = super::super::original();
        let mut last = None;
        for ink in [[0, 0, 0, 255], [157, 21, 202, 0], [255, 255, 255, 255]] {
            let pos = (CLAY % 16 * 16, CLAY / 16 * 16);
            pack[pos] = Rgba(ink);
            let before = pack.clone();
            let motifs = row(&pack);
            assert_eq!(pack, before);
            assert_eq!(motifs.dimensions(), (256, 16));
            assert!(motifs.pixels().all(|p| p[3] == 255));
            if let Some(previous) = last {
                assert!(previous < motifs[(0, 0)][0]);
            }
            last = Some(motifs[(0, 0)][0]);
        }
    }
}
