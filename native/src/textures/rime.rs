//! Cracking sheets, ice flowers and frozen drips. Positions are measured
//! in sixteenths so the roots meet the support on every rotated face.
use super::{Rgba, RgbaImage, is_original_face};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 3881;
pub(crate) const TOP: u32 = 3584;
pub(crate) const HEIGHT: u32 = 64;
pub(crate) const SOURCE: u32 = 79 * 3;
pub(crate) const ICE: std::ops::Range<u32> = FIRST..FIRST + 8;

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4385 => [120, 166, 218],
        4386 => [163, 205, 232],
        4387 => [169, 233, 247],
        4388 => [127, 181, 239],
        _ => unreachable!(),
    }
}

pub(crate) fn selector(b: Block) -> u32 {
    FIRST
        + match b.launch_id() {
            4385 => u32::from(b.brittle_age().unwrap()),
            4386 => 4 + u32::from(b.frosted_age().unwrap()),
            // Five turns are UV addresses only. The shader projects the upright cutout.
            4387 => {
                8 + match b.ice_crystal_facing().unwrap() {
                    [0, 1, 0] => 0,
                    [0, -1, 0] => 1,
                    [1, 0, 0] => 2,
                    [-1, 0, 0] => 3,
                    [0, 0, 1] => 4,
                    [0, 0, -1] => 5,
                    _ => unreachable!(),
                }
            }
            4388 => {
                let (down, width) = b.icicle().unwrap();
                14 + 5 * u32::from(down) + u32::from(width)
            }
            _ => unreachable!(),
        }
}

pub(crate) fn icon(id: u16) -> Option<u32> {
    match id {
        4387 => Some(FIRST + 24),
        4388 => Some(FIRST + 25),
        _ => None,
    }
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    match tile.checked_sub(FIRST)? {
        n @ (0..=8 | 14..=35) => Some(n),
        9..=13 => Some(8),
        _ => None,
    }
}

type Ramp = [u32; 10];
// Indigo pressure plates, eddies of pale hoarfrost and blue-green needles.
const CLASSIC: [Ramp; 3] = [
    [
        0x34518a, 0x4966a3, 0x6081b9, 0x7698cd, 0x82a4d9, 0x8dafe4, 0x95b8eb, 0xa5c4f0, 0xbcd6fc,
        0xd8eaff,
    ],
    [
        0x365a91, 0x4b73a6, 0x6688bf, 0x7b9ed0, 0x8bb0e1, 0x98bdee, 0xa6cbf5, 0xb3d4f9, 0xc2dffa,
        0xdaf1ff,
    ],
    [
        0x274271, 0x3a609e, 0x567db4, 0x648ed1, 0x75a0e5, 0x8eb5f0, 0x9fccfc, 0xbde5ff, 0xdcf6ff,
        0xf4ffff,
    ],
];

// Each digit is the first age at which a fracture reaches that texel.
// Angular plates split radially. Thaw opens scalloped pools from the edge.
const FRACTURES: [[&[u8; 16]; 16]; 2] = [
    [
        b".....32......3..",
        b".....32......3..",
        b"..333.2.....3...",
        b"....3..2....3..2",
        b"...3...2...1222.",
        b"...3.3.2...1....",
        b"222..3..211.....",
        b"...21.311.3.....",
        b".....11...3.....",
        b".....331...3.333",
        b".....3.1...33..3",
        b"....3..1...3....",
        b"33333..2....3...",
        b"...3..2......3..",
        b"..3...2......3..",
        b"..3...2.......3.",
    ],
    [
        b".11......3..2...",
        b"...11.....3.2...",
        b"....31....32....",
        b"...3.1....32....",
        b"...3.2...22.....",
        b".333..222..3...3",
        b"3.3....3...3..3.",
        b"..3....3....333.",
        b"2.3...3...22..3.",
        b".23.222222.2222.",
        b"..123.3....2..2.",
        b"..1..3.3....1..2",
        b"11...3.3...3.1.2",
        b"..2.3..3..3..1..",
        b"...2....33....1.",
        b"....22..33....1.",
    ],
];

fn pane(slot: u32, x: u32, y: u32) -> (usize, u8) {
    let age = b'0' + (slot % 4) as u8;
    let frost = slot >= 4;
    let broken = |u: u32, v: u32| {
        let step = FRACTURES[usize::from(frost)][(v % 16) as usize][(u % 16) as usize];
        step != b'.' && step <= age
    };
    if broken(x, y) {
        let tip = !broken(x + 1, y) && !broken(x, y + 1);
        return (1 + usize::from(tip), 246);
    }
    if broken(x + 1, y) && !broken(x, y + 1) || broken(x, y + 1) && x.is_multiple_of(3) {
        return (8, 226);
    }
    let band = (x + 2 * y / 3) % 16;
    let cross = (17 + x - y) % 16;
    let fleck = super::grain(4385 + u32::from(frost), x, y);
    if frost {
        // Feathery patches grow into the film from scattered nucleation
        // sites. Cross the corners without framing the entire sheet.
        let branch = [(3, 1), (14, 4), (4, 11), (11, 10)];
        for (a, b) in branch {
            let dx = (x + 24 - a) % 16;
            let dy = (y + 24 - b) % 16;
            let u = dx.abs_diff(8);
            let v = dy.abs_diff(8);
            if u == v && u <= 2 || u == 0 && v <= 3 {
                return (if fleck.is_multiple_of(4) { 8 } else { 7 }, 213);
            }
            if u + v < 5 && !fleck.is_multiple_of(3) {
                return (6, 201);
            }
        }
        return match (band, cross) {
            (3..=5, _) | (_, 6..=9) => (6, 191),
            (10..=12, 10..=14) => (4, 184),
            _ => (5, 180),
        };
    }
    // Underlying pressure lines are faint. Save the dark, sharp splits
    // and their lighter opposing edges for the three actual damage steps.
    match (x, y) {
        (3, 1)
        | (4, 2)
        | (4, 3)
        | (5, 4)
        | (3, 4)
        | (2, 4)
        | (11, 13)
        | (12, 12)
        | (13, 12)
        | (13, 11)
        | (12, 11) => (3, 203),
        (5, 3) | (4, 4) | (12, 13) | (14, 11) => (7, 216),
        _ => match (band, cross) {
            (2..=5, 6..=11) | (14..=15, _) => (6, 192),
            (9..=13, 5..=12) | (_, 0..=2) => (4, 179),
            _ if fleck.is_multiple_of(29) => (6, 183),
            _ => (5, 180),
        },
    }
}

// Five staggered points grow out of one base. Only the lower half
// is available on the world model. Give the inventory its own view.
const FLOWER: [&[u8; 16]; 8] = [
    b"........9.......",
    b".......984......",
    b"....9..873..8...",
    b"....85.862.86...",
    b"...8.75752963...",
    b"...7659843753...",
    b"....638732641...",
    b".....3232211....",
];
const SPRAY: [&[u8; 16]; 14] = [
    b"........9.......",
    b"........86......",
    b".......975......",
    b"....9..864......",
    b"....86.764..8...",
    b"..8..84863.98...",
    b"..75.65852.86...",
    b"..76554742863...",
    b"...76438539742..",
    b".8653874246.87..",
    b"..8636542566.5..",
    b"...5364344532...",
    b"....32324332....",
    b"......2122......",
];

fn needle(slot: u32, x: u32, y: u32) -> Option<usize> {
    if matches!(slot, 8 | 24) {
        let row = if slot == 8 {
            FLOWER.get(y.checked_sub(8)? as usize)?
        } else {
            SPRAY.get(y.checked_sub(1)? as usize)?
        };
        let value = row[x as usize].checked_sub(b'0')?;
        return Some(usize::from(value));
    }
    // Attached tips and shafts gain a little skirt of frozen rivulets.
    // The mesher resolves attachment from the actual backing face.
    let attached = slot >= 26;
    let slot = if attached { slot - 12 } else { slot };
    let portrait = slot == 25;
    let h = if slot >= 19 { y } else { 15 - y };
    if attached && h < [0, 0, 1, 2, 1, 3, 2, 1, 2, 1, 1, 2, 1, 1, 0, 0][x as usize] {
        return Some(if h == 0 {
            5 + (x as usize / 3) % 3
        } else if x.is_multiple_of(3) {
            8
        } else {
            4
        });
    }
    let width = if portrait { 0 } else { (slot - 14) % 5 };
    let r = if portrait {
        [0, 4, 5, 4, 4, 4, 3, 3, 3, 2, 2, 2, 1, 1, 1, 0][h as usize]
    } else if width == 0 {
        [3, 3, 3, 2, 2, 2, 2, 1, 1, 1, 1, 0, 0, 0, 0, 0][h as usize]
    } else {
        width + 2 - u32::from(h >= 7)
    };
    if !(8 - r..8 + r).contains(&x) {
        return None;
    }
    if width == 0 && h >= if portrait { 13 } else { 9 } {
        return (x == 7).then_some(if h.is_multiple_of(2) { 8 } else { 6 });
    }
    let left = x + r - 8;
    let right = 7 + r - x;
    let chip = (x + 2 * h) % 17;
    Some(match (left, right) {
        (0, _) if h < 2 => 5,
        (0, _) if h == 6 || h == 7 || h > 10 => 9,
        (0, _) => 7,
        (_, 0) if h < 8 => 2,
        (_, 0) => 4,
        (1, _) if chip < 8 => 8,
        (_, _) if x == 7 => 6,
        (_, _) if x > 7 && chip < 6 => 4,
        (_, _) if x > 7 => 3,
        _ => 5,
    })
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let look = is_original_face(pack, 79, 0);

    let ramps = CLASSIC;
    let mut art = RgbaImage::new(256, HEIGHT);
    for slot in (0..=8).chain(14..=35) {
        let ramp = ramps[(slot / 4).min(2) as usize];
        for y in 0..16 {
            for x in 0..16 {
                let (shade, alpha) = if slot < 8 {
                    pane(slot, x, y)
                } else if let Some(shade) = needle(slot, x, y) {
                    (shade, 255)
                } else {
                    continue;
                };
                let [_, r, g, b] = ramp[shade].to_be_bytes();
                let mut color = [r, g, b, alpha];
                if !look {
                    let wash = pack[(SOURCE % 16 * 16 + x, SOURCE / 16 * 16 + y)];
                    let original = super::pixel(79, 0, x, y);
                    for c in 0..3 {
                        let delta = i32::from(wash[c]) - i32::from(original[c]);
                        color[c] = (i32::from(color[c]) + delta * i32::from(wash[3]) / (4 * 255))
                            .clamp(0, 255) as u8;
                    }
                }
                art[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba(color);
            }
        }
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rime_stages_extend_real_fissures_and_keep_both_cutouts_readable() {
        let [classic, repaint] =
            [crate::textures::original(), crate::textures::repainted()].map(|pack| sheet(&pack));
        for image in [&classic, &repaint] {
            let at = |tile: u32, i: u32| image[(tile % 16 * 16 + i % 16, tile / 16 * 16 + i / 16)];
            for first in [0, 4] {
                let cracks = |tile| (0..256).filter(move |&i| at(tile, i)[3] == 246);
                assert_eq!(cracks(first).count(), 0);
                for tile in first..first + 3 {
                    assert!(cracks(tile).all(|i| at(tile + 1, i)[3] == 246));
                    assert!(cracks(tile).count() < cracks(tile + 1).count());
                }
            }
            for tile in (0..=8).chain(14..=35) {
                let solid = (0..256).filter(|&i| at(tile, i)[3] != 0).count();
                if tile < 8 {
                    assert_eq!(solid, 256);
                    assert!((0..256).all(|i| at(tile, i)[3] < 255));
                } else {
                    assert!((20..256).contains(&solid), "tile {tile}");
                }
            }
        }
        for tile in (0..=8).chain(14..=35) {
            assert!(
                (0..256).any(|i| {
                    let xy = (tile % 16 * 16 + i % 16, tile / 16 * 16 + i / 16);
                    classic[xy] != repaint[xy]
                }),
                "unchanged tile {tile}"
            );
        }
        for (a, b) in classic.pixels().zip(repaint.pixels()) {
            assert_eq!(a[3] == 0, b[3] == 0);
        }
        let states: Vec<_> = Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4385..=4388))
            .map(|&b| selector(b))
            .collect();
        assert_eq!(states.len(), 40);
        assert_eq!(
            states
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>(),
            (FIRST..FIRST + 24).collect()
        );
    }
}
