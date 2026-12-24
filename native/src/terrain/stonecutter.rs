//! The saw is decorative. Only the base belongs in the collision and
//! picking shape. World, hand, dropped and slot models share these strips.
use image::{Rgba, RgbaImage};
use rustcraft_voxel::{Block, shape::Bounds};

const fn saw(turn: bool) -> [Bounds; 5] {
    let mut pieces = [Bounds {
        min: [0; 3],
        max: [16, 9, 16],
    }; 5];
    let strips = [(1, 9, 11), (2, 11, 13), (3, 13, 15), (5, 15, 16)];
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
    const BLADES: [[Bounds; 5]; 2] = [saw(false), saw(true)];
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
        (0..=16, _) => [64, 78, 92],
        (17..=29, _) => [230, 191, 110],
        (165.., 0) => [62, 77, 92],
        (165.., 1) => [251, 251, 241],
        (165.., _) => [171, 193, 207],
        (125.., _) => [101, 123, 140],
        (_, 0) => [162, 184, 198],
        _ if (-3..=1).contains(&(x + up / 2)) => [242, 247, 242],
        _ => [203, 218, 222],
    }
}

fn side(pack: &RgbaImage, x: u32, y: u32, frame: u32) -> Color {
    if y < 7 {
        return sample(pack, 42, x, y, steel(x, y, frame));
    }
    let edge = x.min(15 - x);
    let stain = match (edge, y) {
        (1, 8) => return [249, 196, 94],
        (0..=2, 7 | 10 | 15) => [72, 43, 35],
        (1, _) => [179, 103, 54],
        (0 | 2, _) => [121, 68, 43],
        (_, 7) => return sample(pack, 1, x, y, [195, 197, 188]),
        (_, 8 | 10 | 15) => [61, 43, 37],
        (_, 9) => [154, 87, 47],
        (3 | 4, 11..=14) => return sample(pack, 1, x, y, [78, 83, 91]),
        _ => return sample(pack, 1, x, y, [121, 128, 135]),
    };
    sample(pack, 5, x, y, stain)
}

fn deck(pack: &RgbaImage, x: u32, z: u32) -> Color {
    let end = x.min(15 - x);
    let edge = z.min(15 - z);
    match (end, edge) {
        (1, 1) => [251, 197, 98],
        (0..=2, 0..=2) => sample(pack, 5, x, z, [99, 58, 36]),
        (1.., 7) => [186, 201, 205],
        (1.., 6) | (1, 5) => [41, 48, 60],
        (_, 0) | (0, _) => sample(pack, 1, x, z, [185, 187, 179]),
        _ if z == 3 && x % 3 == 1 => [79, 86, 93],
        _ if z == 12 && (5..=10).contains(&x) => [226, 157, 64],
        _ => sample(pack, 1, x, z, [143, 149, 151]),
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
