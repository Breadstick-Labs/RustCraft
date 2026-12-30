//! Pale garden. The two portraits show a longer stem than the short
//! crossed flowers. A planted pot gets its own stump at the soil line.
use super::{Rgba, RgbaImage, is_original_face};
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
    b"......5.7.......",
    b".....65575......",
    b".....675644.....",
    b".....566534.....",
    b"......4423......",
    b"......123.......",
    b".......10.......",
    b".......21.......",
    b"..42...21.......",
    b"..324..21.54....",
    b"..122322123.....",
    b"....222221......",
    b"......121.......",
    b".......21.......",
    b".......10.......",
];
const EYE: Tile = [
    b"................",
    b".........5......",
    b"....8..ac..8....",
    b"..887.9bc9.788..",
    b"...6786a95777...",
    b".7.764622567.7..",
    b".45.5344354357..",
    b"..2...1222......",
    b".......21.......",
    b".......21.......",
    b"....4..21.34....",
    b"...322.21332....",
    b".....22222......",
    b".......21.......",
    b".......10.......",
    b"................",
];

const SAP: Tile = [
    b"................",
    b"....4...........",
    b"..3541.....43...",
    b".47541....553...",
    b".3531.....42....",
    b"..221.....31....",
    b"...1......1.....",
    b"......43........",
    b"......654...4...",
    b"....345453.52...",
    b"....554431.1....",
    b"...354311.......",
    b"...2311....44...",
    b"....1.....353...",
    b"...........11...",
    b"................",
];

// Plates of ash peel back around a continuous seam. The narrower fork
// repeats at the two edges so adjacent faces meet at a closed knot.
const BARK: Tile = [
    b"4323354213424543",
    b"3313354243223442",
    b"3313254245223432",
    b"4322144124121232",
    b"3230122022026670",
    b"0216016716016896",
    b"6627067866067766",
    b"8767866987977667",
    b"7679878767678967",
    b"6767866767666766",
    b"0266620176002620",
    b"1341022160121301",
    b"2243034121234312",
    b"3242134332423522",
    b"3244254232323542",
    b"4323354213424543",
];
const RINGS: Tile = [
    b"4323356677424543",
    b"3321606778631442",
    b"4206777668760242",
    b"3167800067766042",
    b"2067066700676702",
    b"4067068760077801",
    b"6670677867606776",
    b"7860786969700687",
    b"8760676888700678",
    b"6760067677607766",
    b"2056607666067612",
    b"2167860066676012",
    b"3226787766760322",
    b"3240676697604522",
    b"3244166876233542",
    b"4323356677424543",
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
        let look = is_original_face(pack, parent / 3, parent % 3);

        let flowers = [
            0x29282d, 0x39383e, 0x535154, 0x716e74, 0x928e93, 0xaba5aa, 0xc8c4c1, 0xe6e1dc,
            0xfffdfa, 0xbe4611, 0xf87713, 0xffab26, 0xffdf76,
        ];
        let sap = [
            0x522012, 0x792812, 0x9e3710, 0xc34c10, 0xe86512, 0xf78b17, 0xffad35, 0xffdd83,
        ];
        let bark = [0x2f2526, 0x413637, 0x504748, 0x6c605d, 0x817774, 0x9f9591];
        let core = match slot {
            5..=7 => [0x2b1b18, 0x49281d, 0x784524, 0xac642e],

            8..=10 => [0x472116, 0x6e2d11, 0xa44a16, 0xde7e28],

            _ => [0x9e3912, 0xdc5613, 0xff9224, 0xffce55],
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
                if !look {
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
    fn pale_designs_keep_silhouettes_iris_and_cut_ends() {
        let [a, b] =
            [crate::textures::original(), crate::textures::repainted()].map(|pack| sheet(&pack));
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
                assert!(p[0] > 185 && p[0] > p[2] + 75, "iris {slot} {p:?}");
                let original = a[(16 * slot + 7, if slot == 1 { 7 } else { 2 })];
                assert!(original[0] > 235 && original[2] < 100);
            }
            for i in [5, 6, 7] {
                let [dark, sleep, awake] = [i, i + 3, i + 6].map(|s| art[(s * 16 + 7, 7)][0]);
                assert!(dark < sleep && sleep < awake);
            }
        }
    }
}
