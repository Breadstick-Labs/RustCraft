//! Devices and their assigned atlas faces. Portable and placed rails,
//! plates and switches use the companion geometry in machine_art.
use super::{building, workshop};

type Rgb = [u8; 3];
const IRON: Rgb = [181, 190, 191];
const BRASS: Rgb = [226, 165, 54];
const DARK: Rgb = [75, 73, 73];
const RED: Rgb = [149, 42, 32];
const POWER: Rgb = [249, 69, 43];

pub(super) fn rail(id: u32, x: u32, y: u32) -> Option<Rgb> {
    let edge = x.min(15 - x);
    let tie = matches!(y, 2 | 7 | 12);
    Some(match (x, y) {
        (2 | 12, _) => {
            if id == 27 {
                BRASS
            } else {
                IRON
            }
        }
        (3 | 13, _) => {
            if id == 27 {
                [160, 108, 36]
            } else {
                [104, 120, 129]
            }
        }
        (5..=10, 7 | 8) if id == 27 => BRASS,
        (5..=10, 5..=10) if id == 28 => match (edge, y) {
            (5, _) | (_, 5) => IRON,
            (_, 10) => DARK,
            (6, 6) => POWER,
            _ => RED,
        },
        (_, 1..=14) if (id == 27 && edge == 5) || (id == 28 && edge == 7) => RED,
        _ if edge == 1 && tie => DARK,
        _ if tie => [169, 111, 56],
        (_, 3 | 8 | 13) => [112, 72, 41],
        _ => return None,
    })
}

pub(super) fn wire(x: u32, y: u32) -> Option<Rgb> {
    crate::machine_art::dust::pixel(x, y)
}

pub(super) fn face(id: u32, face: u32, x: u32, y: u32) -> Rgb {
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    let rim = u.min(v);
    match id {
        34 | 36 => match (u, v) {
            (1, 1) => BRASS,
            (0, _) | (_, 0) => DARK,
            (1, _) => IRON,
            _ => workshop::plank(x, y),
        },
        63 | 68 => match (u, y) {
            (1, 7..=8) => DARK,
            (_, 0 | 7 | 15) => [126, 76, 43],
            (_, 1 | 8) => [221, 166, 97],
            _ => [184, 128, 73],
        },
        70 | 77 => {
            // Both controls are cut out of the local stone, with their own
            // terrain slots so a pack can paint the contact independently.
            let [r, g, b, _] = super::geology::pixel(1, face, x, y);
            [r, g, b]
        }
        69 | 72 => match (x, y) {
            (0, _) | (_, 0) => {
                if id == 72 {
                    [214, 159, 89]
                } else {
                    IRON
                }
            }
            (15, _) | (_, 15) => {
                if id == 72 {
                    [92, 55, 37]
                } else {
                    DARK
                }
            }
            _ if id == 72 => workshop::plank(x, y),
            _ if id == 69 && rim >= 5 => [105, 75, 52],
            _ => building::slab(face, x, y),
        },
        75 | 76 => {
            let lit = id == 76;
            match (face, y) {
                (2, _) => [103, 58, 42],
                (0, 6) => DARK,
                (0, 7..=15) if x % 4 == 1 => [175, 111, 59],
                (0, 7..=15) => [139, 80, 42],
                (_, 0..=2) if lit && u >= 6 => [255, 197, 90],
                _ if lit => POWER,
                _ => [115, 34, 28],
            }
        }
        93 | 94 => match (u, v) {
            _ if face == 2 => [114, 119, 121],
            (6 | 7, 3..=5) if id == 94 => [255, 170, 62],
            (6 | 7, 3..=5) => [106, 44, 41],
            (7, _) if id == 94 => POWER,
            (7, _) => RED,
            _ if rim == 0 => IRON,
            _ => [204, 200, 183],
        },
        _ => unreachable!(),
    }
}
