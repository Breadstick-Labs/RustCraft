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
        [146, 78, 64]
    }
}

// Slotted rails, recessed backs and pale end grain.
// Slot edges are exactly 5/16 and 11/16, as on the picking plane.
fn oak(slot: u32, x: u32, y: u32) -> u32 {
    let ink = [
        0x23160e, 0x311f10, 0x482e1c, 0x704c30, 0x896238, 0xa47847, 0xb88f56, 0xd0a568, 0xf0cb81,
    ];
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let edge = u.min(v);
    let stripe = (x + y * 3) % 11;
    if slot >= CAP {
        let tone = match slot {
            // Mortises repeat the spacing of the three openings.
            CAP => match (u, v) {
                (0, _) | (_, 0) => 4,
                (1..=2, 1..=2) | (5, _) | (_, 3 | 7) => 5,
                (3..=4, 1 | 5) | (7, 1 | 5) => 7,
                _ => 6,
            },
            PANEL => match (u, v) {
                (0, _) | (_, 0) => 4,
                (_, 7) => 5,
                (1, _) | (_, 1) => 6,
                (2, _) | (_, 2) => 5,
                _ if (y + x / 3 * 5) % 11 < 4 => 5,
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
        (0, 1 | 6) => 6,
        (0, _) => 5,
        (_, 0) if stripe < 5 => 6,
        (_, 0) => 7,
        (_, 7) => 4,
        (5, _) => 3,
        (_, 1 | 2) | (1, _) => 0,
        (_, 6) => 2,
        _ => 1,
    }]
}

// Separate the fired marks from the chipped edges of the fragments.
// The same 10×9 field fits between a pot's shoulder and foot. Dots leave
// the clay exposed, 0/1 are dark slip, 5/6 are burnished highlights.
pub(crate) fn sherd_motif(item: u16) -> [&'static [u8; 10]; 9] {
    match item {
        // Arms up
        680 => [
            b".1..00..1.",
            b".0..00..0.",
            b".01....10.",
            b"..000000..",
            b"....00....",
            b"....00....",
            b"...0000...",
            b"..01..10..",
            b"..0....0..",
        ],
        // Brewer
        681 => [
            b"...0000...",
            b"...1..1...",
            b"...0..0...",
            b"..0....0..",
            b".05.....0.",
            b".05511110.",
            b".01000000.",
            b".10000001.",
            b"..100001..",
        ],
        // Angler
        693 => [
            b".....1..0.",
            b"......00..",
            b"....11....",
            b".0.00000..",
            b".00005560.",
            b".000000001",
            b".0.10001..",
            b"....01....",
            b"..........",
        ],
        // Shelter
        694 => [
            b"....00....",
            b"..005000..",
            b".00500000.",
            b".00000600.",
            b"0000000000",
            b"...1001...",
            b"....00....",
            b"...0000...",
            b".001..100.",
        ],
        // Snort
        695 => [
            b"..........",
            b"..00.0....",
            b".000000...",
            b"00551000..",
            b"100000060.",
            b".000010000",
            b".0..0.05..",
            b".0..0.1...",
            b"..........",
        ],
        // Blade
        696 => [
            b"........0.",
            b"......100.",
            b".....1500.",
            b"..0.1500..",
            b"...0501...",
            b"....00....",
            b"...0..0...",
            b".10.......",
            b".0........",
        ],
        // Explorer
        697 => [
            b"01......10",
            b"00.1..1.00",
            b".00000000.",
            b".0.0550.0.",
            b".0..50..0.",
            b".0.0..0.0.",
            b".10000001.",
            b".00....00.",
            b"01......10",
        ],
        // Mourner
        698 => [
            b".1..00..1.",
            b".00000000.",
            b"..000000..",
            b".00.00.00.",
            b".00000000.",
            b"..106601..",
            b"....00....",
            b"..010010..",
            b".0..00..0.",
        ],
        // Plenty
        699 => [
            b"....00....",
            b".00000000.",
            b".0.0660.0.",
            b"0000000000",
            b"010.00.010",
            b"0110660110",
            b"010.00.010",
            b"0000000000",
            b"..........",
        ],
        // Archer
        730 => [
            b"..01......",
            b"...00.....",
            b"....00..0.",
            b"1.0..0..00",
            b".000000000",
            b"1.0..0..00",
            b"....00..0.",
            b"...00.....",
            b"..01......",
        ],
        // Burn
        731 => [
            b".....1....",
            b"....00....",
            b".0..00..1.",
            b".00.001.0.",
            b".00055000.",
            b".10565001.",
            b"..000000..",
            b"...1001...",
            b"....00....",
        ],
        // Danger
        732 => [
            b"...0..0...",
            b".0.1001.0.",
            b".01000010.",
            b"..00..00..",
            b"000.66.000",
            b"..00..00..",
            b".01000010.",
            b".0.1001.0.",
            b"...0..0...",
        ],
        // Flow
        733 => [
            b"...1000...",
            b"..00..00..",
            b".00....00.",
            b".0..00..0.",
            b".0.0560.0.",
            b".0..00..0.",
            b".00....00.",
            b"..001.001.",
            b"...0001...",
        ],
        // Friend
        734 => [
            b".00....00.",
            b".00000000.",
            b".00000000.",
            b".00600600.",
            b"..000000..",
            b"...1001...",
            b".00000000.",
            b".01.00.10.",
            b"....00....",
        ],
        // Guster
        735 => [
            b".....100..",
            b"....0..00.",
            b"....1.100.",
            b".0000000..",
            b"..........",
            b"0000000000",
            b".....0....",
            b"..10001...",
            b".10.......",
        ],
        // Heart
        736 => [
            b".100..001.",
            b"1000000001",
            b"0050000000",
            b"0500000000",
            b".00000000.",
            b"..000000..",
            b"...0000...",
            b"....00....",
            b"..........",
        ],
        // Heartbreak
        737 => [
            b".100..001.",
            b"1000.00001",
            b"0050.00000",
            b"050.000000",
            b".000.0000.",
            b"..000.00..",
            b"...0.00...",
            b"....0.....",
            b"..........",
        ],
        // Howl
        738 => [
            b"...0...00.",
            b"..00..0...",
            b"..010.0...",
            b"..0000.00.",
            b".0000000..",
            b".000060...",
            b"000000....",
            b"00..00....",
            b".0..0.....",
        ],
        // Miner
        739 => [
            b"...1100...",
            b".....000..",
            b"......060.",
            b".....0100.",
            b"....0..00.",
            b"...0....0.",
            b"..0.....1.",
            b".0........",
            b"0.........",
        ],
        // Prize
        740 => [
            b"..000000..",
            b"0005555000",
            b"0.005000.0",
            b"1000000001",
            b"..100001..",
            b"....00....",
            b"....00....",
            b"...1001...",
            b"..000000..",
        ],
        // Scrape
        741 => [
            b".......10.",
            b"......010.",
            b".....0160.",
            b"....0100..",
            b"...0001...",
            b"..1001....",
            b"..10.10...",
            b".01...100.",
            b"01..1...00",
        ],
        // Sheaf
        742 => [
            b".0..00..0.",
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
            b"..00..00..",
        ],
        _ => unreachable!(),
    }
}

// Slip bands follow the shoulder and rolled square lip. Both are
// cropped in block space so their corners meet the vertical glaze.
fn clay(slot: u32, x: u32, y: u32) -> u32 {
    static TILES: super::Sheet =
        super::Sheet::new(include_bytes!("../../assets/classic/pottery.png"), 5, 1);
    let [r, g, b] = TILES.opaque(slot - CLAY, x, y);
    u32::from_be_bytes([0, r, g, b])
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
    let ink = [0x361517u32, 0x5d2b22, 0xd68b5b, 0xf0b273];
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
