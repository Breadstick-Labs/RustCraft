//! Finishes that must join up across a wall, a step or a half slab.
//! Keep the end of a plank and a course of mortar on the same grid on
//! all their derivative blocks.
use super::{brick_mortar, grain, workshop};

type Rgb = [u8; 3];

pub(super) fn brick(id: u32, x: u32, y: u32) -> Rgb {
    // A little variation per fired brick, then a broken highlight inside
    // its top edge. The offsets repeat exactly at the 16-pixel boundary.
    let row = y / 4;
    let u = (x + row * 4) % 16;
    let stagger = grain(45, u / 8, row);
    let (mortar, recess, clay, lit, shadow) = match id {
        45 | 108 => (
            [183, 158, 128],
            [154, 128, 106],
            [[161, 77, 51], [177, 92, 61], [151, 76, 56], [167, 87, 60]],
            [196, 111, 74],
            [138, 65, 46],
        ),
        98 | 109 => (
            [87, 90, 86],
            [74, 80, 79],
            [
                [137, 140, 133],
                [129, 135, 130],
                [143, 143, 135],
                [130, 134, 125],
            ],
            [157, 157, 144],
            [112, 117, 111],
        ),
        _ => (
            [56, 33, 45],
            [46, 28, 40],
            [[93, 52, 57], [86, 47, 57], [83, 45, 54], [100, 52, 57]],
            [119, 65, 66],
            [69, 37, 48],
        ),
    };
    if brick_mortar(x, y) {
        return if y.is_multiple_of(4) && u % 8 > 1 {
            mortar
        } else {
            recess
        };
    }
    match (u % 8, y % 4) {
        (1, 1 | 2) => lit,
        (7, 3) if stagger.is_multiple_of(3) => recess,
        (7, _) => shadow,
        (_, 1) if (u + stagger % 9) % 8 < 6 => lit,
        (_, 3) if (u + stagger % 5) % 8 < 5 => shadow,
        _ => clay[(stagger % 4) as usize],
    }
}

pub(super) fn slab(face: u32, x: u32, y: u32) -> Rgb {
    if face == 0 {
        match (x, y % 8) {
            (_, 0) => return [201, 205, 196],
            (_, 7) => return [106, 111, 113],
            (0, _) | (_, 6) => return [139, 145, 144],
            (15, _) => return [183, 186, 180],
            _ => {}
        }
    } else {
        if x == 0 || y == 0 {
            return [183, 187, 182];
        }
        if x == 15 || y == 15 {
            return [134, 140, 139];
        }
    }
    match (grain(44, x / 3, y / 2) % 9, grain(43, x, y) % 8) {
        (0, 0..=4) => [146, 152, 151],
        (1, _) | (_, 1) => [173, 177, 170],
        _ => [162, 166, 162],
    }
}

pub(super) fn glass(x: u32, y: u32) -> Option<Rgb> {
    // Short reflections leave an uninterrupted view out the middle.
    Some(match (x, y) {
        (0 | 15, 0 | 15) => [125, 180, 195],
        (0, _) | (_, 0) => [187, 227, 233],
        (15, _) | (_, 15) => [156, 201, 215],
        (2..=5, _) if x + y == 7 => [220, 248, 245],
        (3..=4, _) if x + y == 9 => [178, 216, 232],
        (10..=13, _) if x + y == 23 => [213, 244, 247],
        (11..=12, _) if x + y == 21 => [173, 214, 228],
        _ => return None,
    })
}

pub(super) fn ice(x: u32, y: u32) -> Rgb {
    // A pale, irregular fissure one layer below the polished surface.
    let bend = [1, 1, 1, 2, 2, 3, 2, 1, 1, 0, 0, 0, 0, 1, 0, 1][y as usize];
    let seam = (x + y + bend) % 16;
    match (seam, x, y) {
        (2, 3..=8, _) | (2, 10..=12, _) => [190, 226, 239],
        (3, _, _) => [123, 171, 205],
        (1, _, _) | (11, 6..=10, _) | (12, 7..=9, _) => [165, 207, 226],
        (_, 3, 4) | (_, 6, 6) | (_, 7, 5) | (_, 2, 12) | (_, 13, 10) => [213, 241, 246],
        (4..=9, _, _) => [139, 184, 210],
        _ => [148, 194, 218],
    }
}

pub(super) fn wool(x: u32, y: u32) -> Rgb {
    // Tufts share a short, shaded base. A luminance range is important
    // here as the same fleece supplies all sixteen dyed variants.
    let curl = (x + 2 * (y / 4)) % 4;
    let roll = grain(35, (x + 2 * (y / 4)) / 4, y / 4);
    match (curl, y % 4) {
        (0, 1) | (1, 0) if roll % 3 != 1 => [247, 243, 228],
        (1 | 2, 3) | (3, 2) if roll % 5 < 3 => [197, 194, 182],
        (3, _) | (_, 3) => [214, 211, 198],
        _ if roll.is_multiple_of(5) => [222, 216, 201],
        _ => [235, 231, 216],
    }
}

pub(super) fn quilt(face: u32, x: u32, y: u32) -> Rgb {
    let edge = x.min(15 - x);
    if face == 2 || (face == 0 && y >= 14) {
        return workshop::plank(x, y);
    }
    if face == 0 {
        return match (edge, y) {
            (_, 13) => [103, 40, 42],
            (_, 12) => [238, 202, 150],
            (0 | 1, _) => [135, 34, 44],
            (_, 9) => [212, 73, 61],
            _ => [175, 48, 47],
        };
    }
    // The pillow on the head half is a separate piece of wool. Let
    // the stitched diamonds run under it and across the central seam.
    let diagonal = (x + y).is_multiple_of(8) || (x + 16 - y).is_multiple_of(8);
    match (edge, y % 8) {
        (0, _) => [137, 39, 42],
        (1, _) => [214, 78, 59],
        (2, 1..=5) => [248, 206, 148],
        (4, 4) => [245, 187, 135],
        _ if diagonal => [171, 47, 44],
        _ if (x + y) % 8 == 1 => [204, 70, 57],
        _ => [192, 54, 51],
    }
}
