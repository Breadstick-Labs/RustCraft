//! Pale garden. The two portraits show a longer stem than the short
//! crossed flowers. A planted pot gets its own stump at the soil line.
use super::{Look, Rgba, RgbaImage, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 3017;
pub(crate) const TOP: u32 = 2720;
pub(crate) const HEIGHT: u32 = 64;
pub(crate) const RESIN: u32 = FIRST + 4;
const HEART: u32 = FIRST + 5;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&i| i < 16)
}

pub(crate) fn selector(block: Block, face: u32) -> Option<u32> {
    Some(match block.launch_id() {
        4305 => FIRST,
        4306 => FIRST + 1,
        4307 => HEART + 3 * u32::from(block.heart()?.1) + face.min(2),
        4308 => RESIN,
        _ => return None,
    })
}

pub(crate) fn icon(id: u16) -> Option<u32> {
    (4305..=4306)
        .contains(&id)
        .then(|| FIRST + 14 + u32::from(id - 4305))
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    match id {
        4305 | 4306 => 38 * 3,
        4307 => 17 * 3 + u32::from(face == 1),
        4308 => 89 * 3,
        _ => unreachable!(),
    }
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4305 => [136, 133, 140],
        4306 => [207, 196, 189],
        4307 => [90, 67, 59],
        4308 => [223, 110, 27],
        _ => unreachable!(),
    }
}

type Tile = [&'static [u8; 16]; 16];

// A split seed pod opens into two swept wings around an amber pupil.
// In the garden the top of the bloom sits at ten sixteenths.
const BUD: Tile = [
    b"................",
    b".......56.......",
    b"......7655......",
    b".....674553.....",
    b".....563443.....",
    b".....454332.....",
    b"......3232......",
    b".......11.......",
    b".......21..32...",
    b"...43..21.431...",
    b"...233.21221....",
    b"....122211......",
    b"......121.......",
    b".......21.......",
    b".......10.......",
    b"................",
];
const EYE: Tile = [
    b"................",
    b"................",
    b".......ab.......",
    b"..88..9bc9..88..",
    b"..78869aa96887..",
    b"...8762112678...",
    b"...7654334567...",
    b"....54.21.45....",
    b".......21..32...",
    b"...43..21.431...",
    b"...233.21221....",
    b"....122211......",
    b"......121.......",
    b".......21.......",
    b".......10.......",
    b"................",
];

const SAP: Tile = [
    b"................",
    b"....32..........",
    b"...5731.........",
    b"...341....462...",
    b"....1....57631..",
    b".........45321..",
    b"..........311...",
    b"................",
    b".....562........",
    b"....57641.......",
    b"...464321..42...",
    b"...33211...31...",
    b"....11..........",
    b".........53.....",
    b".........21.....",
    b"................",
];

// Plates of ash peel back around a continuous seam. The narrower fork
// repeats at the two edges so adjacent faces meet at a closed knot.
const BARK: Tile = [
    b"3244354234324543",
    b"3244254234323543",
    b"3242245233423543",
    b"2240234222423442",
    b"1230124011422341",
    b"0126012066131230",
    b"6067610677600126",
    b"7678866788876067",
    b"8779787789987778",
    b"6678789678878776",
    b"0266677016766600",
    b"1340160130610211",
    b"2342021230121342",
    b"3244124332123543",
    b"3244324234323543",
    b"3244354234324543",
];
const RINGS: Tile = [
    b"3244356676324543",
    b"2342067887602342",
    b"3420676666760243",
    b"4206760000676024",
    b"3067606776067603",
    b"5067067887606705",
    b"6760679669760676",
    b"7800786886870087",
    b"7800786886870087",
    b"6760679669760676",
    b"5067067887606705",
    b"3067606776067603",
    b"4206760000676024",
    b"3420676666760243",
    b"2342067887602342",
    b"3244356676324543",
];

fn flower(slot: u32, x: usize, y: usize) -> u8 {
    let open = slot % 2 == 1;
    let petals = if open { &EYE } else { &BUD };
    if slot >= 14 {
        return petals[y][x];
    }
    let y = if slot < 2 { y as i32 - 6 } else { y as i32 - 1 };
    if !(0..10).contains(&y) {
        return b'.';
    }
    let row = [1, 2, 4, 5, 6, 8, 9, 10, 12, 14][y as usize];
    // Shorten the broad wings by one pixel at either end.
    if !(3..13).contains(&x) {
        return b'.';
    }
    petals[row][x]
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for slot in 0..16u32 {
        let face = slot.saturating_sub(5) % 3;
        let parent = source(
            match slot {
                0..=3 | 14.. => 4305,
                4 => 4308,
                _ => 4307,
            },
            face,
        );
        let look = builtin(pack, parent / 3, parent % 3);
        let story = look == Some(Look::Storybook);
        let flowers = if story {
            [
                0x292237, 0x403650, 0x5f5971, 0x867d90, 0xaea3b1, 0xcbb6c1, 0xe8ced4, 0xffe8dc,
                0xfff6e6, 0xc44a1d, 0xf87820, 0xffb333, 0xffdf86,
            ]
        } else {
            [
                0x29282d, 0x39383e, 0x535154, 0x716e74, 0x928e93, 0xaba5aa, 0xc8c4c1, 0xe6e1dc,
                0xfffdfa, 0xbe4611, 0xf87713, 0xffab26, 0xffdf76,
            ]
        };
        let sap = if story {
            [
                0x672537, 0x812938, 0xa93c26, 0xd15218, 0xf47320, 0xff9836, 0xffbf55, 0xffe6ae,
            ]
        } else {
            [
                0x522012, 0x792812, 0x9e3710, 0xc34c10, 0xe86512, 0xf78b17, 0xffad35, 0xffdd83,
            ]
        };
        let bark = if story {
            [0x302031, 0x453143, 0x5b4854, 0x76636e, 0x907c82, 0xae9b9a]
        } else {
            [0x2f2526, 0x413637, 0x504748, 0x6c605d, 0x817774, 0x9f9591]
        };
        let core = match (slot, story) {
            (5..=7, false) => [0x251a18, 0x38271e, 0x50372a, 0x654939],
            (5..=7, true) => [0x261626, 0x412433, 0x54333a, 0x775046],
            (8..=10, false) => [0x54291b, 0x75371c, 0x99501e, 0xc57a37],
            (8..=10, true) => [0x5c2530, 0x873b26, 0xb26027, 0xda8948],
            (_, false) => [0x9e3912, 0xdc5613, 0xff9224, 0xffce55],
            (_, true) => [0xa63324, 0xe45720, 0xff9529, 0xffda75],
        };
        for y in 0..16usize {
            for x in 0..16usize {
                let mark = match slot {
                    0..=3 | 14.. => flower(slot, x, y),
                    4 => SAP[y][x],
                    _ if face == 1 => RINGS[y][x],
                    _ if face == 2 => BARK[x][y],
                    _ => BARK[y][x],
                };
                if mark == b'.' {
                    continue;
                }
                let i = (mark as char).to_digit(16).unwrap() as usize;
                let rgb: u32 = match slot {
                    0..=3 | 14.. => flowers[i],
                    4 => sap[i],
                    _ if i < 6 => bark[i],
                    _ => core[i - 6],
                };
                let [_, r, g, b] = rgb.to_be_bytes();
                let mut pixel = [r, g, b, 255];
                let (x, y) = (x as u32, y as u32);
                if look.is_none() {
                    let (u, v) = if (5..14).contains(&slot) && face == 2 {
                        (y, x)
                    } else {
                        (x, y)
                    };
                    let tint = pack[(parent % 16 * 16 + u, parent / 16 * 16 + v)];
                    for c in 0..3 {
                        let diff = i32::from(tint[c]) - i32::from(pixel[c]);
                        pixel[c] =
                            (i32::from(pixel[c]) + diff * i32::from(tint[3]) / (5 * 255)) as u8;
                    }
                }
                art[(slot * 16 + x, y)] = Rgba(pixel);
            }
        }
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{face_index, face_tile, tile_index};

    #[test]
    fn pale_hearts_keep_cross_sections_on_their_axis_and_phase_on_all_sides() {
        for axis in 0..3 {
            for phase in 0..3 {
                for natural in [false, true] {
                    let block = Block::creaking_heart(axis, phase, natural);
                    for normal in 0..3 {
                        for positive in [false, true] {
                            let face = face_index(block, normal, positive);
                            let want = [[1, 2, 2], [0, 1, 0], [2, 0, 1]][axis][normal];
                            assert_eq!(face, want);
                            assert_eq!(
                                tile_index(face_tile(block, face)),
                                HEART + 3 * u32::from(phase) + want
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn pale_designs_keep_silhouettes_iris_and_cut_ends_in_both_looks() {
        let [a, b] = Look::ALL.map(|look| sheet(&look.terrain()));
        for slot in 0..16 {
            let mut count = 0;
            let mut changed = false;
            for y in 0..16 {
                for x in 0..16 {
                    let at = (16 * slot + x, y);
                    assert_eq!(a[at][3], b[at][3]);
                    count += usize::from(a[at][3] > 0);
                    changed |= a[at] != b[at];
                    for art in [&a, &b] {
                        if slot < 4 {
                            let p = art[at];
                            if p[3] > 0 {
                                assert!(if slot < 2 {
                                    y >= 6
                                } else {
                                    (1..=10).contains(&y)
                                });
                            }
                            if p[0].saturating_sub(p[2]) > 80 {
                                assert!(slot % 2 == 1);
                            }
                        }
                        if matches!(slot, 7 | 10 | 13) {
                            assert_eq!(art[at], art[(16 * (slot - 2) + y, x)]);
                        }
                    }
                }
            }
            assert!(changed, "slot {slot}");
            assert!(if (5..=13).contains(&slot) {
                count == 256
            } else {
                (20..100).contains(&count)
            });
        }
        for art in [&a, &b] {
            for slot in [1, 3] {
                let p = art[(16 * slot + 7, if slot == 1 { 7 } else { 2 })];
                assert!(p[0] > 235 && p[2] < 100);
            }
            for i in [5, 6, 7] {
                let [dark, sleep, awake] = [i, i + 3, i + 6].map(|s| art[(s * 16 + 7, 7)][0]);
                assert!(dark < sleep && sleep < awake);
            }
        }
    }
}
