//! Flow and portal tiles. The material shader scrolls in whole texels, so
//! streaks need to break up along both axes instead of forming long stripes.
use super::grain;
type Rgb = [u8; 3];

pub(super) fn water(x: u32, y: u32) -> Rgb {
    // A few broken lines on the sunward side of each ripple. The low
    // contrast underneath keeps a wide lake from looking like a grid.
    let x = (x + [0, 6, 9, 2][(y / 4) as usize]) % 16;
    match (x, y % 4) {
        (1..=2, 1) | (4..=6, 0) if y < 8 => [87, 163, 196],
        (3..=5, 1) | (7..=8, 0) => [67, 148, 187],
        (3..=6, 2) | (7, 1) | (11..=13, 3) => [42, 111, 162],
        (9..=11, 2) if y > 7 => [79, 155, 189],
        (_, 3) | (0..=2, _) => [48, 125, 174],
        _ => [54, 133, 179],
    }
}

pub(super) fn lava(x: u32, y: u32) -> Rgb {
    // Clusters of cooling crust surrounded by a bright molten rim.
    // Use toroidal distances so a pool can straddle the tile edge.
    let distance = |u: u32, v: u32| u.abs_diff(v).min(16 - u.abs_diff(v));
    let mut edge = 32;
    for (cx, cy, r) in [(1, 2, 4), (9, 5, 5), (14, 11, 4), (5, 13, 4)] {
        let dx = distance(x, cx);
        let dy = distance(y, cy);
        edge = edge.min(2 * dx.max(dy) + dx.min(dy) + 7 - r);
    }
    let fleck = grain(11, x, y);
    match edge + fleck % 2 {
        0..=4 => [173, 51, 22],
        5..=6 => [209, 61, 15],
        7..=8 => [235, 83, 18],
        9 if fleck.is_multiple_of(6) => [255, 219, 95],
        9..=10 => [252, 118, 19],
        11..=12 => [255, 155, 32],
        _ => [255, 197, 66],
    }
}

pub(super) fn portal(end: bool, x: u32, y: u32) -> Rgb {
    let grain = grain(90, x, y);
    let wave = [0, 0, 1, 1, 2, 3, 3, 2, 2, 1, 0, 0, 1, 1, 0, 0][y as usize];
    if end {
        return match (x, y) {
            (4, 6) | (13, 12) => [205, 249, 227],
            (3 | 5, 6) | (4, 5 | 7) => [49, 126, 124],
            _ if grain.is_multiple_of(37) => [116, 168, 169],
            _ if grain.is_multiple_of(19) => [57, 78, 106],
            _ if (x + wave) % 16 < 7 => [22, 24, 50],
            _ => [19, 15, 36],
        };
    }
    match ((x + wave + (x / 8) * 2) % 16, y) {
        (3, 0..=3 | 12..=15) | (10, 4..=11) => [181, 94, 220],
        (4, 2..=5 | 10..=15) | (9, 6..=12) => [152, 71, 205],
        _ if grain.is_multiple_of(39) => [212, 142, 241],
        (3..=5 | 8..=11, _) => [131, 64, 190],
        (1 | 2 | 7 | 12, _) => [103, 53, 169],
        _ => [82, 41, 146],
    }
}

pub(super) fn web(x: u32, y: u32) -> Option<Rgb> {
    // Four bowed strands run between spokes. Open corners break up the
    // outline against a dark tunnel and keep the gaps readable in hand.
    let a = x.min(15 - x);
    let b = y.min(15 - y);
    let strand = a.min(b);
    let across = a.max(b);
    Some(match (strand, across) {
        (7, 7) | (4, 4) | (1, 1) => [241, 244, 234],
        _ if x == 7 || y == 8 || x == y || x + y == 15 => [196, 206, 207],
        (2, 3..=4) | (3, 5..=6) | (2, 7) => [179, 193, 201],
        (5, 6..=7) => [217, 226, 222],
        _ => return None,
    })
}
