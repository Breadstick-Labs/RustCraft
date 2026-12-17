//! Storybook uses cooler greens, plum shadows, brass pins and glazed
//! inlays. Keep cutouts and the terrain PNG format intact.
use super::RgbaImage;
type Rgb = [u8; 3];

pub(super) fn paint(sheet: &mut RgbaImage) {
    for (x, y, pixel) in sheet.enumerate_pixels_mut() {
        let tile = x / 16 + (y / 16) * 16;
        pixel.0 = self::pixel(tile / 3, tile % 3, x % 16, y % 16, pixel.0);
    }
}

pub(super) fn pixel(block: u32, face: u32, x: u32, y: u32, [r, g, b, a]: [u8; 4]) -> [u8; 4] {
    if a == 0 {
        return [0; 4];
    }
    if block == 0 && face != 0 {
        return super::concrete::pixel(face, x, y, true);
    }
    let hue = grade(block, [r, g, b]);
    let [r, g, b] = ornament(super::material(block), face, x, y, hue);
    [r, g, b, a]
}

fn grade(block: u32, [r, g, b]: Rgb) -> Rgb {
    let [r, g, b] = [r, g, b].map(i32::from);
    let luma = (r * 3 + g * 6 + b) / 10;
    let shadow = (128 - luma).max(0);
    let lift = (luma - 108).max(0);
    let chroma = |value| value + (value - luma) / 7;
    let mut color = [
        chroma(r) + lift / 9 + shadow / 16,
        chroma(g),
        chroma(b) + shadow / 7 - lift / 12,
    ];
    if matches!(block, 2 | 6 | 18 | 31 | 59 | 81 | 83 | 103..=106 | 111) && g > r {
        color = [r - 10 + lift / 3, g + 9, b + 16];
    }
    color.map(|v| v.clamp(0, 255) as u8)
}

const BRASS: Rgb = [239, 169, 69];
const GILT: Rgb = [255, 220, 129];
const COPPER: Rgb = [154, 81, 48];
const JADE: Rgb = [46, 154, 144];
const GLAZE: Rgb = [124, 226, 194];

fn ornament(block: u32, face: u32, x: u32, y: u32, base: Rgb) -> Rgb {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let corner = (u, v);
    let light = |d| base.map(|c| c.saturating_add(d));
    let dark = |d| base.map(|c| c.saturating_sub(d));

    match block {
        // Small pairs of sunlit blades and broken glints. Stay close to
        // the base color on large surfaces that tile across a landscape.
        2 if face == 1 => match (x, y) {
            (2..=3, 6) | (4, 5) | (10, 12) | (12, 11) => light(16),
            (3..=4, 7) | (11, 13) => dark(9),
            _ => base,
        },
        18 => match ((x + 7 * face) % 16, (y + 5 * face) % 16) {
            (2..=3, 3) | (4, 2) | (9..=11, 8) | (14, 13) => light(23),
            _ => base,
        },
        8 | 9 => match (x, y) {
            (1..=2, 1) | (13, 4) | (9..=10, 8) | (6, 14) => [137, 211, 226],
            _ => [base[0], base[1].saturating_add(14), base[2]],
        },
        5 | 47 | 58 | 26 if matches!((block, face), (5, _) | (47, 1 | 2) | (26 | 58, 2)) => {
            // Match each peg to the staggered end of a board.
            match ((x + y / 4 * 8) % 16, y % 4) {
                (1, 1) => [222, 163, 82],
                (1, 2) => [135, 77, 42],
                (15, 1) => [118, 72, 47],
                _ => base,
            }
        }
        26 if face == 1 => match (u, y % 8) {
            (4, 4) => [226, 109, 71],
            (3 | 5, 4) | (4, 3 | 5) => [212, 74, 56],
            (7, 0) => [217, 88, 62],
            _ => base,
        },
        45 | 98 | 112 => match ((x + y / 4 * 4) % 8, y % 4) {
            (2..=4, 1) => light(13),
            (6..=7, 3) => dark(9),
            _ => base,
        },
        47 if face == 0 => match (x, y) {
            (3..=4 | 13..=14, 3) | (5..=6 | 9..=10, 11) => GILT,
            (7..=8, 6) | (3..=4, 14) => GLAZE,
            _ => base,
        },
        54 if face == 1 && u + v >= 11 => match u + v {
            11 => COPPER,
            12 => GILT,
            13 => JADE,
            _ => GLAZE,
        },
        54 if face == 0 && matches!((x, y), (7 | 8, 6..=7)) => JADE,
        54 | 95 | 25 | 84 | 116 | 120 => match corner {
            (1, 1) => GILT,
            (1, 2..=3) | (2..=3, 1) => BRASS,
            (2, 2) => JADE,
            _ => base,
        },
        58 if face == 1 => match (x, y) {
            (5 | 10, 5 | 10) => GILT,
            (7 | 8, 7 | 8) => JADE,
            _ => base,
        },
        58 if matches!((u, y), (1, 1 | 11) | (6..=7, 6)) => GILT,
        61 | 62 | 23 if face == 0 => match corner {
            (1, 1) => BRASS,
            (1, 2) | (2, 1) => COPPER,
            _ => base,
        },
        52 if matches!(corner, (1, 1) | (5, 5)) => GLAZE,
        64 | 71 if face != 2 && x == 2 && v == 2 => BRASS,
        64 | 71 if face == 0 && x == 11 && y == 2 => GLAZE,
        65 if face == 0 && u == 1 && y % 4 == 1 => GILT,
        96 if u == 2 && y == 1 => GILT,
        96 if u == 7 && y == 14 => JADE,
        22 | 41 | 42 | 57 => match corner {
            (2, 2) => light(37),
            (2, 3) | (3, 2) => dark(26),
            (1, 4..=6) | (4..=6, 1) => light(13),
            _ => base,
        },
        _ => base,
    }
}
