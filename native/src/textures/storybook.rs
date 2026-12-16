//! Storybook's warmer high notes, plum shadows and cooler leaves. Work
//! only on built-in pixels. Keep cutouts and the terrain PNG format intact.
use super::RgbaImage;

pub(super) fn paint(sheet: &mut RgbaImage) {
    for (x, y, pixel) in sheet.enumerate_pixels_mut() {
        let tile = x / 16 + (y / 16) * 16;
        pixel.0 = self::pixel(tile / 3, tile % 3, x % 16, y % 16, pixel.0);
    }
}

pub(super) fn pixel(block: u32, _face: u32, _x: u32, _y: u32, [r, g, b, a]: [u8; 4]) -> [u8; 4] {
    if a == 0 {
        return [0; 4];
    }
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
    let [r, g, b] = color.map(|v| v.clamp(0, 255) as u8);
    [r, g, b, a]
}
