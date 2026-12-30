//! The saw is decorative. Only the base belongs in the collision and
//! picking shape. World, hand, dropped and slot models share these strips.
use image::{Rgba, RgbaImage};
use rustcraft_voxel::{Block, shape::Bounds};

const fn saw(turn: bool) -> [Bounds; 6] {
    let mut pieces = [Bounds {
        min: [0; 3],
        max: [16, 9, 16],
    }; 6];
    let strips = [
        (1, 9, 11),
        (2, 11, 13),
        (3, 13, 14),
        (4, 14, 15),
        (6, 15, 16),
    ];
    let mut i = 0;
    while i < strips.len() {
        let (inset, low, high) = strips[i];
        let (x, z) = if turn { (7, inset) } else { (inset, 7) };
        pieces[i + 1] = Bounds {
            min: [x, low, z],
            max: [16 - x, high, 16 - z],
        };
        i += 1;
    }
    pieces
}

pub(super) fn parts(block: Block) -> &'static [Bounds] {
    const BLADES: [[Bounds; 6]; 2] = [saw(false), saw(true)];
    &BLADES[block.stonecutter_turn() % 2]
}

// Sides have seven texels of moving steel above nine of fixed masonry.
// Projection uses the same increasing X or Z on front and back. Turning
// the cutter through 180 degrees reverses both the feed and the saw.
pub(super) fn selector(block: Block, face: u32) -> u32 {
    let turn = block.stonecutter_turn() as u32;
    match face {
        0 => 517 + turn / 2,
        1 => 519 + turn,
        _ => 523,
    }
}

/// First animation frame used by the slot atlas and wardrobe. The world
/// shader advances each four-frame blade independently of the deck tiles.
pub(crate) fn index(tile: u32) -> Option<u32> {
    match tile {
        517..=518 => Some((tile - 517) * 4),
        519..=523 => Some(tile - 511),
        _ => None,
    }
}

type Color = [u8; 3];

fn sample(pack: &RgbaImage, id: u32, x: u32, y: u32, base: Color) -> Color {
    // Use the installed grain without erasing legibility in monochrome
    // packs. An absent parent tile leaves the original paint intact.
    let tile = 3 * id;
    let texel = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
    if texel[3] == 0 {
        return base;
    }
    std::array::from_fn(|i| ((u16::from(base[i]) * 3 + u16::from(texel[i])) / 4) as u8)
}

fn steel(x: u32, y: u32, frame: u32) -> Color {
    // Measure along a faceted half-circle with the spindle sunk beneath
    // the deck. Move the notches by one step per frame around that rim.
    let x = x as i32 * 2 - 15;
    let up = 15 - y as i32 * 2;
    let radius = x * x + up * up;
    let extent = up + x.abs();
    let arc = 16 + 16 * x / extent;
    let tooth = (arc - frame as i32).rem_euclid(4);
    match (radius, tooth) {
        (0..=30, _) => [92, 90, 94],
        (31..=58, _) => [132, 132, 137],
        (154.., 0) => [84, 86, 92],
        (154.., 1) => [245, 245, 238],
        (154.., _) => [165, 168, 171],
        (120.., _) => [136, 139, 142],
        (_, 0) => [180, 180, 180],
        _ if (-2..=2).contains(&(x + up)) => [233, 232, 226],
        _ => [202, 202, 198],
    }
}

fn side(pack: &RgbaImage, x: u32, y: u32, frame: u32) -> Color {
    if y < 7 {
        return sample(pack, 42, x, y, steel(x, y, frame));
    }
    let edge = x.min(15 - x);
    let stain = match (edge, y) {
        (0..=2, 7 | 8) => [106, 74, 45],
        (1, _) => [120, 81, 44],
        (0 | 2, _) => [84, 58, 36],
        (_, 7) => return sample(pack, 1, x, y, [164, 163, 158]),
        (_, 8) => [68, 49, 36],
        (_, 9) => [102, 67, 39],
        (_, 10) => [61, 46, 36],
        (_, 15) => [76, 53, 37],
        _ => {
            let value = match crate::textures::grain(149, x / 3, y / 2) % 5 {
                0 => 89,
                1 | 2 => 108,
                _ => 120,
            };
            return sample(pack, 1, x, y, [value, value, value + 2]);
        }
    };
    sample(pack, 5, x, y, stain)
}

fn deck(pack: &RgbaImage, x: u32, z: u32) -> Color {
    let end = x.min(15 - x);
    let edge = z.min(15 - z);
    match (end, edge) {
        (1, 1) => [151, 106, 59],
        (0..=2, 0..=2) => sample(pack, 5, x, z, [92, 62, 35]),
        (1.., 7) => [172, 173, 178],
        (1.., 6) | (1, 5) => [47, 45, 48],
        (_, 0) | (0, _) => sample(pack, 1, x, z, [123, 120, 119]),
        _ if z == 3 && x % 3 == 1 => [111, 108, 107],
        _ if z == 12 && (5..=10).contains(&x) => [164, 153, 136],
        _ => sample(pack, 1, x, z, [150, 147, 142]),
    }
}

/// One runtime-only row. Keep the user's PNG dimensions and texels intact.
pub(crate) fn row(pack: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(256, 16, |u, y| {
        let x = u % 16;
        let [r, g, b] = match u / 16 {
            phase @ 0..=3 => side(pack, x, y, phase),
            phase @ 4..=7 => side(pack, 15 - x, y, phase - 4),
            8 => deck(pack, x, y),
            9 => deck(pack, y, 15 - x),
            10 => deck(pack, 15 - x, 15 - y),
            11 => deck(pack, 15 - y, x),
            12 => sample(
                pack,
                5,
                x,
                y,
                if x % 5 == 0 {
                    [73, 48, 40]
                } else {
                    [122, 73, 48]
                },
            ),
            _ => return Rgba([0; 4]),
        };
        Rgba([r, g, b, 255])
    })
}

#[cfg(test)]
mod tests;
