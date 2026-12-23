//! Cracking sheets, ice flowers and frozen drips. Positions are measured
//! in sixteenths so the roots meet the support on every rotated face.
use super::{Look, Rgba, RgbaImage, builtin};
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
        0x213d70, 0x355a90, 0x4976ac, 0x5988c2, 0x689bd3, 0x82b1e4, 0x96c6f3, 0xb2dafe, 0xd7f3ff,
        0xf5ffff,
    ],
    [
        0x25577a, 0x397398, 0x538eb5, 0x70a6ca, 0x86badc, 0x99ceec, 0xaddeef, 0xc2e9fa, 0xe1f6ff,
        0xf8ffff,
    ],
    [
        0x254575, 0x36598f, 0x4a7ab7, 0x588dcc, 0x6daee6, 0x85c7f3, 0x9de3f8, 0xc4f5fa, 0xe1ffff,
        0xffffff,
    ],
];
const STORY: [Ramp; 3] = [
    [
        0x2b3269, 0x434c8d, 0x505fa3, 0x6475be, 0x708fd0, 0x86a9e0, 0x9dc5e8, 0xbadff5, 0xe6e9ff,
        0xfff6ed,
    ],
    [
        0x224e71, 0x336987, 0x4385aa, 0x5da5bd, 0x73bfd0, 0x8ed5dc, 0xabe3e3, 0xc2eedf, 0xe5f6e9,
        0xfffceb,
    ],
    [
        0x303067, 0x404c8e, 0x5366b3, 0x5e86d8, 0x6eb0e2, 0x7fd4e2, 0x9be9e9, 0xbaf7ef, 0xfff0ce,
        0xfffff3,
    ],
];

// Each digit is the first age at which a fracture reaches that texel.
// Angular plates split radially. Thaw opens scalloped pools from the edge.
const FRACTURES: [[&[u8; 16]; 16]; 2] = [
    [
        b"....2.........3.",
        b"....22......333.",
        b"33...2.....33...",
        b".33..2....2.....",
        b"..33322..22...33",
        b"......2..2..333.",
        b"......1111..3...",
        b"....111..1111...",
        b"22111...11..2222",
        b"..3.....1....2..",
        b".33.....11...23.",
        b".3....3331..22.3",
        b"33...33..22.2...",
        b"....33....222...",
        b"....3......23...",
        b"....3......2.33.",
    ],
    [
        b"..11......333...",
        b"...11....33.33..",
        b"....1...33...333",
        b"...11..33.....2.",
        b".111...3.....22.",
        b"11.....333..22..",
        b".33......3222...",
        b"..333....22.....",
        b"....33..22....33",
        b".....2222....33.",
        b"....22..33..33..",
        b"..222....3333...",
        b"222..33....33...",
        b"....33......11..",
        b"....3........11.",
        b"...33.........11",
    ],
];

fn pane(slot: u32, x: u32, y: u32, story: bool) -> (usize, u8) {
    let age = b'0' + (slot % 4) as u8;
    let frost = slot >= 4;
    let broken = |u: u32, v: u32| {
        let step = FRACTURES[usize::from(frost)][(v % 16) as usize][(u % 16) as usize];
        step != b'.' && step <= age
    };
    if broken(x, y) {
        return (usize::from(!broken(x + 1, y) && !broken(x, y + 1)), 246);
    }
    if broken(x + 1, y) || broken(x, y + 1) {
        return (if story { 9 } else { 8 }, 235);
    }
    let u = (x + y + if story { y / 4 } else { 0 }) % 16;
    let v = (x + 16 - y) % 16;
    if frost {
        // A cloudy film drifts inward in short, branching fans.
        let edge = x.min(15 - x).min(y.min(15 - y));
        let depth = if story {
            [3, 3, 4, 3, 2, 1, 1, 2]
        } else {
            [1, 2, 1, 4, 2, 1, 3, 2]
        };
        let fan = depth[((x + 3 * y) % 8) as usize];
        return match (edge, u, v) {
            (_, 4..=5, 4..=7 | 12..=14) => (9, 226),
            (0, _, _) if fan >= 2 => (8, 218),
            _ if edge < fan => (7, 204),
            (_, 6..=9, _) => (6, 172),
            (_, _, 8..=11) => (4, 153),
            _ => (5, 163),
        };
    }
    // Overlapping long planes with small, hard mirror flashes.
    match (u, v) {
        (2, 4..=9) | (11, 10..=15) | (6, 0..=1) => (9, 232),
        (2..=3, _) | (10..=11, 7..=15) => (7, 201),
        (0..=1, _) | (9, _) if story => (6, 185),
        (4..=7, 2..=6) | (12..=15, 8..=12) => (3, 165),
        (8..=9, _) | (_, 0..=3) => (4, 149),
        _ => (5, 166),
    }
}

// Five interlocking blades. A separate, larger drawing centers the fan
// in the slot and hand while the world flower occupies just the lower half.
const FLOWER: [&[u8; 16]; 8] = [
    b".......98.......",
    b"....9.9764.8....",
    b"...87.8733.85...",
    b"...7587623754...",
    b"...9328624759...",
    b"...8629535764...",
    b"....63473542....",
    b"....33123211....",
];
const SPRAY: [&[u8; 16]; 14] = [
    b".......9........",
    b"......988.......",
    b".....98765......",
    b"...9.87764..9...",
    b"..98776543987...",
    b".9765765337655..",
    b".8654753247543..",
    b"..6448632243988.",
    b".98429863438764.",
    b".87648753237653.",
    b"..654765323642..",
    b"...4365424342...",
    b"....23332321....",
    b"......1211......",
];

fn needle(slot: u32, x: u32, y: u32, story: bool) -> Option<usize> {
    if matches!(slot, 8 | 24) {
        let row = if slot == 8 {
            FLOWER.get(y.checked_sub(8)? as usize)?
        } else {
            SPRAY.get(y.checked_sub(1)? as usize)?
        };
        let value = row[x as usize].checked_sub(b'0')?;
        return Some(usize::from(if story && value == 5 { 6 } else { value }));
    }
    // Attached tips and shafts gain a little skirt of frozen rivulets.
    // The mesher resolves attachment from the actual backing face.
    let attached = slot >= 26;
    let slot = if attached { slot - 12 } else { slot };
    let portrait = slot == 25;
    let h = if slot >= 19 { y } else { 15 - y };
    if attached && h < [0, 1, 3, 2, 1, 4, 2, 2, 3, 2, 1, 2, 4, 3, 1, 0][x as usize] {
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
        [0, 5, 5, 5, 4, 4, 3, 3, 3, 2, 2, 2, 1, 1, 1, 0][h as usize]
    } else if width == 0 {
        [3, 3, 3, 3, 2, 2, 2, 1, 1, 1, 1, 0, 0, 0, 0, 0][h as usize]
    } else {
        width + 2 - u32::from(h >= 7)
    };
    if !(8 - r..8 + r).contains(&x) {
        return None;
    }
    let across = x + r - 8;
    let stripe = (h + x * 2 + u32::from(story)) % 11;
    let bevel = (h + x + u32::from(story) * (h / 5)) % 13;
    Some(match (across, stripe) {
        (0, 0..=4) | (1, 4..=7) | (_, 3) => 9,
        (0, _) => 7,
        (_, 2 | 4) if story => 7,
        (_, _) if x == 8 + r - 1 => 2,
        (_, _) if x == 7 => 6,
        (_, _) if x > 7 => match bevel {
            2..=3 => 6,
            4..=6 => 4,
            9..=11 if x > 8 => 2,
            _ => 3,
        },
        (_, 8..=10) => 4,
        _ => 5,
    })
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let look = builtin(pack, 79, 0);
    let story = look == Some(Look::Storybook);
    let ramps = if story { STORY } else { CLASSIC };
    let mut art = RgbaImage::new(256, HEIGHT);
    for slot in (0..=8).chain(14..=35) {
        let ramp = ramps[(slot / 4).min(2) as usize];
        for y in 0..16 {
            for x in 0..16 {
                let (shade, alpha) = if slot < 8 {
                    pane(slot, x, y, story)
                } else if let Some(shade) = needle(slot, x, y, story) {
                    (shade, 255)
                } else {
                    continue;
                };
                let [_, r, g, b] = ramp[shade].to_be_bytes();
                let mut color = [r, g, b, alpha];
                if look.is_none() {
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
        let [classic, story] = Look::ALL.map(|look| sheet(&look.terrain()));
        for image in [&classic, &story] {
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
                    classic[xy] != story[xy]
                }),
                "unchanged tile {tile}"
            );
        }
        for (a, b) in classic.pixels().zip(story.pixels()) {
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
