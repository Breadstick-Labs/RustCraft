//! One face per shelf occupancy mask keeps the world cube mergeable.
//! The four pot panels carry independent sherd marks, never stored contents.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 3257;
pub(crate) const TOP: u32 = 2960;
pub(crate) const HEIGHT: u32 = 80;
const CAP: u32 = 64;
const PANEL: u32 = 65;
const SOLE: u32 = 66;
const CLAY: u32 = 67;
const LIP: u32 = 68;
const FOOT: u32 = 69;
const COLLAR: u32 = 70;
const CRACK: u32 = 71;
pub(crate) const SHERDS: [u16; 23] = [
    680, 681, 693, 694, 695, 696, 697, 698, 699, 730, 731, 732, 733, 734, 735, 736, 737, 738, 739,
    740, 741, 742, 743,
];
// Keep the original eight spaces before sculk, then continue in the
// extra row after the test blocks. Both ranges discard clear texels in voxel.wgsl.
const MARK: u32 = FIRST + CRACK + 1;
const INLINE: u32 = FIRST + HEIGHT - MARK;
pub(super) const EXTRA: u32 = 4073;
pub(super) const EXTRA_TOP: u32 = 3776;
pub(super) const EXTRA_HEIGHT: u32 = 16;
const _: () = assert!(SHERDS.len() as u32 <= INLINE + EXTRA_HEIGHT);

pub(crate) fn mark_tile(index: u32) -> u32 {
    if index < INLINE {
        MARK + index
    } else {
        EXTRA + index - INLINE
    }
}

pub(crate) fn mark(item: u16) -> Option<u32> {
    SHERDS
        .iter()
        .position(|&id| id == item)
        .map(|i| mark_tile(i as u32))
}

pub(crate) fn mark_index(tile: u32) -> Option<usize> {
    if (MARK..MARK + INLINE).contains(&tile) {
        Some((tile - MARK) as usize)
    } else {
        extra_index(tile).map(|slot| (slot + INLINE) as usize)
    }
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < HEIGHT)
}

pub(super) fn extra_index(tile: u32) -> Option<u32> {
    tile.checked_sub(EXTRA)
        .filter(|&slot| slot + INLINE < SHERDS.len() as u32)
}

pub(crate) fn selector(b: Block, face: u32) -> u32 {
    FIRST
        + if let Some(mask) = b.shelf_mask() {
            match face {
                0 => u32::from(mask),
                1 => CAP,
                2 => PANEL,
                _ => SOLE,
            }
        } else if face == 2 {
            COLLAR
        } else if face == 3 {
            FOOT
        } else if face == 0 && b.pot_cracked() {
            CRACK
        } else {
            CLAY + face.min(2)
        }
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    let parent = if id == 4327 { 47 } else { 45 };
    parent * 3 + face.min(2)
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    if id == 4327 {
        [183, 131, 72]
    } else {
        [174, 83, 53]
    }
}

// Carved stile, recessed back, end grain, rails and a brass stud.
// Slot edges are exactly 5/16 and 11/16, as on the picking plane.
fn oak(slot: u32, x: u32, y: u32) -> u32 {
    let ink = [
        0x281b17, 0x40291e, 0x573724, 0x70462b, 0x8e5b33, 0xac743f, 0xc99154, 0xe1ad6a, 0xf3d58d,
    ];
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let edge = u.min(v);
    let stripe = (x + y * 3) % 11;
    if slot >= CAP {
        let tone = match slot {
            CAP => match edge {
                0 => 4,
                1 if u == v => 8,
                1 => 7,
                2 => 4,
                _ if u + v == 11 || u == 7 && v == 7 => 7,
                _ if u + v == 10 || u + v == 12 => 4,
                _ if stripe < 4 => 5,
                _ => 6,
            },
            PANEL => match (u, v) {
                (_, 0) => 4,
                (1, 1) => 8,
                (0, _) | (_, 1) => 6,
                (2, _) | (_, 2) => 3,
                (1, _) | (3, _) if (y + x * 3) % 9 < 5 => 7,
                (4.., 7) => 4,
                (4.., 6) => 7,
                _ if (y + (x / 3) * 6) % 13 < 5 => 5,
                _ => 6,
            },
            _ if edge < 2 => 3,
            _ if y.is_multiple_of(4) => 2,
            _ if stripe < 5 => 4,
            _ => 5,
        };
        return ink[tone];
    }
    let row = y / 8;
    let line = y % 8;
    let (column, left) = match x {
        0..=4 => (0, 1),
        5..=10 => (1, 6),
        _ => (2, 11),
    };
    let book = row * 3 + column;
    if slot & (1 << book) != 0 && (left..left + 4).contains(&x) && (1..7).contains(&line) {
        let leather = [0xc83d32, 0x2b9f99, 0xd98024, 0x496ac9, 0xab4979, 0x729c41][book as usize];
        let fold = x - left;
        let tag = [2, 4, 3, 4, 2, 3][book as usize];
        return match (fold, line) {
            (3, _) => ink[1],
            (0..=2, 1) if book % 2 == 1 => ink[1],
            (1..=2, l) if l == tag => ink[8],
            (0 | 1, 6) => ink[7],
            (0, _) => (leather & 0xfefefe) / 2,
            (1, _) => (leather & 0xfefefe) / 2 + 0x7f674d,
            _ => leather,
        };
    }
    ink[match (u, line) {
        (0, 0 | 7) => 4,
        (0, 1 | 6) => 7,
        (0, _) => 6,
        (_, 0) if stripe < 5 => 6,
        (_, 0) => 7,
        (_, 7) => 4,
        (5, _) => 4,
        (_, 1) | (1, _) => 0,
        (_, 6) => 2,
        _ => 1,
    }]
}

// Separate the fired marks from the chipped edges of the fragments.
// The same 10×9 field fits between a pot's shoulder and foot. Dots leave
// the clay exposed, 0/1 are dark slip, 5/6 are burnished highlights.
pub(crate) fn sherd_motif(item: u16) -> [&'static [u8; 10]; 9] {
    match item {
        680 => [
            b"..1..001..",
            b"..0..001.0",
            b"..01.....0",
            b"...000000.",
            b".....00...",
            b".....00...",
            b"....0000..",
            b"....0..0..",
            b"...0...0..",
        ],
        681 => [
            b"....0000..",
            b"....0..0..",
            b"....0..0..",
            b"...0....0.",
            b"..0.55...0",
            b"..01111110",
            b"..01001110",
            b"...000000.",
            b"..........",
        ],
        // Angler. A line dips toward the nose of a fork-tailed fish.
        693 => [
            b".......0..",
            b".....0.0..",
            b"....1.0...",
            b"0..00000..",
            b"00.055060.",
            b".000000000",
            b"0..10001..",
            b"....01....",
            b"..........",
        ],
        // Shelter. A wide crown shelters two curling roots.
        694 => [
            b"....00....",
            b"..000500..",
            b".00500000.",
            b"..000060..",
            b"0000000000",
            b"...1001...",
            b"....00....",
            b"...0000...",
            b"..01..10..",
        ],
        // Snort. A moss-backed sniffer, its long muzzle down in the dirt.
        695 => [
            b"..........",
            b"..00.0....",
            b".000000...",
            b"00551000..",
            b"100000060.",
            b".000010000",
            b".0.0.0.650",
            b".0.0.0.100",
            b"..........",
        ],
        // Blade. The bright cutting edge runs down to a swept guard.
        696 => [
            b".......00.",
            b"......060.",
            b".....050..",
            b"..0.050...",
            b"..0050....",
            b"...0000...",
            b"..01..1...",
            b".060......",
            b".00.......",
        ],
        // Explorer. A winding route meets a cross on a folded chart.
        697 => [
            b"...00.....",
            b".00..0000.",
            b"00...1..00",
            b"0.5..0.0.0",
            b"0..5..6..0",
            b"0.5..0.0.0",
            b"0..00...10",
            b"000..0000.",
            b"..........",
        ],
        // Mourner. Curled feelers frame a hollow face and glowing ribs.
        698 => [
            b"0........0",
            b"050.00.050",
            b".00000000.",
            b"..00..00..",
            b"..0....0..",
            b"...0000...",
            b".00155100.",
            b"00.0660.00",
            b"1..0..0..1",
        ],
        // Plenty. An arched lid above a heap of coins and a square clasp.
        699 => [
            b"..000000..",
            b".01....10.",
            b".0..65..0.",
            b".05605650.",
            b"0000000000",
            b"01..66..10",
            b"01..00..10",
            b"01......10",
            b".00000000.",
        ],
        // Archer
        730 => [
            b"....00....",
            b"..01.00...",
            b"...0..01..",
            b"10.0...0.1",
            b"0555555500",
            b"10.0...0.1",
            b"...0..01..",
            b"..01.00...",
            b"....00....",
        ],
        // Burn
        731 => [
            b".....1....",
            b"...0.00...",
            b"...0000.1.",
            b".0.0600.0.",
            b".00050000.",
            b".00656010.",
            b"..005600..",
            b"...0000...",
            b".111..111.",
        ],
        // Danger
        732 => [
            b"....00....",
            b"...0..0...",
            b"...0550...",
            b"..0.66.0..",
            b"..0.55.0..",
            b".0......0.",
            b".0..00..0.",
            b"0000000000",
            b"..........",
        ],
        // Flow
        733 => [
            b"....000...",
            b"..00...00.",
            b".00.555..0",
            b".0.50..5.0",
            b".0.50.05.0",
            b".0.5.00.00",
            b"..0.555.0.",
            b"0..00000..",
            b".000......",
        ],
        // Friend
        734 => [
            b"..0....0..",
            b"..00..00..",
            b"..000000..",
            b"..060060..",
            b"0.000000..",
            b"0..1001...",
            b".00555500.",
            b".01000010.",
            b"..0....0..",
        ],
        // Guster
        735 => [
            b".....000..",
            b"....0...0.",
            b"000000000.",
            b".........0",
            b".0555555.0",
            b"..0....00.",
            b"0..0000...",
            b".00....0..",
            b"....000...",
        ],
        // Heart
        736 => [
            b"..........",
            b".000..000.",
            b"0560000000",
            b"0500000000",
            b"0000000000",
            b".00000000.",
            b"..000000..",
            b"...0000...",
            b"....00....",
        ],
        // Heartbreak
        737 => [
            b"..........",
            b".000..000.",
            b"05600.0000",
            b"0500.00000",
            b"000..00000",
            b".0000..00.",
            b"..00..00..",
            b"...0.00...",
            b"....0.....",
        ],
        // Howl
        738 => [
            b"00.....00.",
            b".00...0...",
            b".0000..00.",
            b".00500....",
            b"..0000..01",
            b"..0100000.",
            b"..00.00...",
            b".00000....",
            b"00.000....",
        ],
        // Miner
        739 => [
            b"...000....",
            b".....000..",
            b".....0050.",
            b"....060.00",
            b"...060...0",
            b"..060....1",
            b".060......",
            b"050.......",
            b"00........",
        ],
        // Prize
        740 => [
            b"....00....",
            b"..005500..",
            b".05655650.",
            b"0000000000",
            b".01066010.",
            b"..010010..",
            b"...0110...",
            b"....00....",
            b"..........",
        ],
        // Scrape
        741 => [
            b".....0000.",
            b"....05650.",
            b"...00550..",
            b"..0.000...",
            b".055.0.00.",
            b".0600.05.0",
            b"00..000.00",
            b"..00...00.",
            b".0.0000...",
        ],
        // Sheaf
        742 => [
            b"....00....",
            b".00.55.00.",
            b"..006600..",
            b"00..00..00",
            b".00000000.",
            b"....00....",
            b"..055550..",
            b"...0000...",
            b"..01..10..",
        ],
        // Skull
        743 => [
            b"..000000..",
            b".05500000.",
            b"0000000000",
            b"00..00..00",
            b"00..00..00",
            b".000..000.",
            b"...0000...",
            b"..0.00.0..",
            b"..000000..",
        ],
        _ => unreachable!(),
    }
}

// Slip bands follow the shoulder and rolled square lip. Both are
// cropped in block space so their corners meet the vertical glaze.
fn clay(slot: u32, x: u32, y: u32) -> u32 {
    let ink = [
        0x341a17, 0x54251c, 0x702f21, 0x8a3924, 0xa64a2c, 0xbf5b37, 0xd87a4d, 0xf4ad70, 0x572c22,
        0x8c4626, 0xe9a54e,
    ];
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let edge = u.min(v);
    let tone = match slot {
        LIP => match edge {
            0 | 1 => 6,
            2 => 5,
            3 => 3,
            4 => 10,
            5 => 9,
            _ => 0,
        },
        COLLAR => match y {
            13 => 10,
            14 => 8,
            _ => 2,
        },
        FOOT => match edge {
            0 | 1 => 2,
            2 => 4,
            3 | 6 => 2,
            _ => 3,
        },
        CRACK
            if matches!(
                (x, y),
                (9, 3..=5)
                    | (8, 5..=6)
                    | (7, 7..=9)
                    | (6, 10..=11)
                    | (7, 12..=13)
                    | (8, 9)
                    | (9, 10)
                    | (10..=11, 11)
            ) =>
        {
            0
        }
        _ => match (u, y) {
            (1, 0 | 14) => 4,
            (_, 0) => 6,
            (_, 1 | 13) => 8,
            (2 | 5 | 6, 2) | (3 | 4 | 7, 12) => 10,
            (_, 2 | 12) => 9,
            (0 | 1, 3..=11) => 3,
            (2, 3..=11) => 6,
            (_, 3) | (_, 11) => 4,
            (3..=5, 4) | (6..=7, 10) => 6,
            (_, 4..=10) => 5,
            (6..=7, 14) => 1,
            (_, 14) => 5,
            _ => 2,
        },
    };
    ink[tone]
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut image = RgbaImage::new(256, HEIGHT);
    for slot in 0..=CRACK {
        let face = match slot {
            CAP | LIP => 1,
            PANEL | SOLE | FOOT | COLLAR => 2,
            _ => 0,
        };
        let id = if slot < CLAY { 4327 } else { 4328 };
        let tile = source(id, face);
        let look = is_original_face(pack, tile / 3, face);
        let paint = if slot < CLAY { oak } else { clay };
        for y in 0..16 {
            for x in 0..16 {
                let [_, r, g, b] = paint(slot, x, y).to_be_bytes();
                let mut rgb = [r, g, b, 255];
                if !look {
                    let custom = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                    let base = super::pixel(tile / 3, face, x, y);
                    for c in 0..3 {
                        let shift = (i32::from(custom[c]) - i32::from(base[c]))
                            * i32::from(custom[3])
                            / (4 * 255);
                        rgb[c] = (i32::from(rgb[c]) + shift).clamp(0, 255) as u8;
                    }
                }
                image[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba(rgb);
            }
        }
    }
    paint_marks(&mut image, MARK - FIRST, &SHERDS[..INLINE as usize]);
    image
}

pub(super) fn extra_sheet(_: &RgbaImage) -> RgbaImage {
    let mut image = RgbaImage::new(256, EXTRA_HEIGHT);
    paint_marks(&mut image, 0, &SHERDS[INLINE as usize..]);
    image
}

fn paint_marks(image: &mut RgbaImage, start: u32, items: &[u16]) {
    // Keep the clay, custom pack tint and fractures visible between strokes.
    let ink = [0x341a17u32, 0x54251c, 0xf4ad70, 0xffd393];
    for (i, &item) in items.iter().enumerate() {
        let slot = start + i as u32;
        for (y, row) in sherd_motif(item).into_iter().enumerate() {
            for (x, pixel) in row.iter().enumerate() {
                let color = match pixel {
                    b'0' => ink[0],
                    b'1' => ink[1],
                    b'5' => ink[2],
                    b'6' => ink[3],
                    _ => continue,
                };
                let [_, r, g, b] = color.to_be_bytes();
                image[(slot % 16 * 16 + x as u32 + 3, slot / 16 * 16 + y as u32 + 3)] =
                    Rgba([r, g, b, 255]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{face_index, face_tile, tile_index};

    #[test]
    fn sherd_selectors_skip_sculk_and_leave_unused_cutouts_clear() {
        let shader = include_str!("../voxel.wgsl");
        for (first, end) in [(MARK, MARK + INLINE), (EXTRA, EXTRA + EXTRA_HEIGHT)] {
            assert!(shader.contains(&format!("tile >= {first}u && tile < {end}u")));
        }
        for tile in 0..4095 {
            let expected = (3329..=3336).chain(4073..=4087).position(|t| t == tile);
            assert_eq!(mark_index(tile), expected);
            if let Some(i) = expected {
                assert_eq!(mark(SHERDS[i]), Some(tile));
            }
        }
        assert_eq!(mark(336), None);
        for look in Look::ALL {
            let tail = extra_sheet(&look.terrain());
            for slot in SHERDS.len() as u32 - INLINE..EXTRA_HEIGHT {
                assert_eq!(crate::textures::finishes::index(EXTRA + slot), None);
                assert!((0..16).all(|y| (0..16).all(|x| tail[(slot * 16 + x, y)][3] == 0)));
            }
        }
    }

    #[test]
    fn each_earthen_book_changes_only_its_own_hit_region() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            let pixel = |slot: u32, x, y| art[(slot % 16 * 16 + x, slot / 16 * 16 + y)];
            for mask in 0..64 {
                for book in 0..6 {
                    let mut changed = 0;
                    for y in 0..16 {
                        for x in 0..16 {
                            let before = pixel(mask, x, y);
                            assert_eq!(before[3], 255);
                            if before != pixel(mask ^ (1 << book), x, y) {
                                let col = if x < 5 {
                                    0
                                } else if x < 11 {
                                    1
                                } else {
                                    2
                                };
                                assert_eq!(book, 3 * (y / 8) + col);
                                changed += 1;
                            }
                        }
                    }
                    assert!(changed >= 12);
                }
            }
            assert_ne!(pixel(CLAY, 7, 8), pixel(CRACK, 7, 8));
            assert_ne!(pixel(LIP, 4, 4), pixel(LIP, 7, 7));
        }
    }

    #[test]
    fn earthen_custom_tint_stays_on_its_parent_material_and_face() {
        let mut pack = Look::Classic.terrain();
        let original = sheet(&pack);
        for tile in [source(4327, 0), source(4328, 1)] {
            for y in 0..16 {
                for x in 0..16 {
                    pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)] = Rgba([0, 240, 240, 255]);
                }
            }
        }
        let tinted = sheet(&pack);
        for slot in 0..=CRACK {
            let patch = |pixels: &RgbaImage| {
                image::imageops::crop_imm(pixels, slot % 16 * 16, slot / 16 * 16, 16, 16).to_image()
            };
            assert_eq!(
                patch(&original) != patch(&tinted),
                slot < CAP || slot == LIP
            );
            assert!(patch(&tinted).pixels().all(|p| p[3] == 255));
        }
        assert_eq!(sheet(&Look::Classic.terrain()), original);
    }

    #[test]
    fn earthen_shelf_masks_follow_one_front_and_leave_the_wood_unchanged() {
        let sides = [(2, false), (0, true), (2, true), (0, false)];
        for turn in 0..4 {
            for mask in 0..64 {
                let block = Block::chiseled_bookshelf(turn, mask);
                let tile = |axis, pos| tile_index(face_tile(block, face_index(block, axis, pos)));
                for (i, (axis, pos)) in sides.into_iter().enumerate() {
                    let expected = if i == usize::from(turn) {
                        u32::from(mask)
                    } else {
                        PANEL
                    };
                    assert_eq!(tile(axis, pos), FIRST + expected);
                }
                assert_eq!(tile(1, true), FIRST + CAP);
                assert_eq!(tile(1, false), FIRST + SOLE);
            }
        }
    }
}
