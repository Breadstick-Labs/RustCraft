//! One row per workshop. The portable stack shows the unlit front.
//! The cooler shell, cap and sole stay fixed as the front changes.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 2857;
pub(crate) const TOP: u32 = 2560;
pub(crate) const HEIGHT: u32 = 32;
const FIRE: u32 = 4;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&i| i < HEIGHT)
}

pub(crate) fn selector(block: Block, face: u32) -> u32 {
    let offset = if face == 0 && block.is_lit_furnace() {
        FIRE
    } else {
        face
    };
    FIRST + 16 * u32::from(block.launch_id() == 4295) + offset
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    if id == 4294 {
        [99, 102, 109]
    } else {
        [116, 89, 66]
    }
}

fn parent(slot: u32) -> u32 {
    match slot {
        0..=2 => 61 * 3 + slot,
        3 => 61 * 3 + 2,
        _ => 62 * 3,
    }
}

pub(crate) fn source(block: Block, face: u32) -> u32 {
    parent((selector(block, face) - FIRST) % 16)
}

// Iron, oak and coals. The inner arch and frame are symmetric about
// the door, but the fires advance at different phases across the grate.
const STEEL: [u32; 16] = [
    0x18171b, 0x27262a, 0x3b3a3f, 0x4a494e, 0x5e5e62, 0x737377, 0x89898b, 0xa4a3a0, 0x49331e,
    0x5c4328, 0x70512e, 0x866543, 0xac301d, 0xe75b22, 0xff9e32, 0xffe993,
];

type Panel = [&'static [u8; 8]; 16];
const BLAST: Panel = [
    b"56555444",
    b"67533333",
    b"56532223",
    b"44333443",
    b"33232333",
    b"33344444",
    b"44356666",
    b"65460707",
    b"5456*6*6",
    b"5456*6*6",
    b"5456*6*6",
    b"4456*6*6",
    b"44451515",
    b"44345555",
    b"33444454",
    b"33333333",
];
const JACKET: Panel = [
    b"56555444",
    b"67533333",
    b"56532223",
    b"44323443",
    b"33233333",
    b"33443333",
    b"44332322",
    b"65445444",
    b"55566555",
    b"55555555",
    b"55544444",
    b"45445555",
    b"44444555",
    b"44445554",
    b"34344444",
    b"33333333",
];
const HEARTH: Panel = [
    b"9ab55555",
    b"a9843344",
    b"a9866777",
    b"9a860000",
    b"9a860000",
    b"99860000",
    b"9a855666",
    b"8a823333",
    b"ba889899",
    b"a9842222",
    b"9a83**4*",
    b"9a83**4*",
    b"9983**4*",
    b"9a83**4*",
    b"9a822222",
    b"89899999",
];
const STAVES: Panel = [
    b"9ab55555",
    b"a9844433",
    b"a9855555",
    b"9a854455",
    b"9a844444",
    b"99844555",
    b"9a833443",
    b"8a823333",
    b"ba889899",
    b"a98a99a9",
    b"9a8998a8",
    b"9a888888",
    b"99844555",
    b"9a844444",
    b"9a834443",
    b"89823333",
];

fn fire(x: u32, y: u32, smoker: bool, slot: u32) -> usize {
    if slot == 0 {
        return usize::from(smoker && y == 13);
    }
    let height = if smoker { 13 - y } else { 11 - y };
    let phase = (slot - FIRE + x / 2 * 5) % 12;
    let crest = [2, 3, 4, 3, 2, 1, 2, 3, 3, 2, 1, 1][phase as usize];
    (12 + (crest + x % 2).saturating_sub(height).min(3)) as usize
}

fn paint(smoker: bool, slot: u32, x: u32, y: u32) -> usize {
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    if slot == 1 || slot == 3 {
        // Flue with a chamfered collar, or the heavy cast plate of the
        // blast furnace. Four square end grains anchor the wooden legs.
        if smoker && u.max(v) < 3 {
            return if u == 1 && v == 1 { 11 } else { 9 };
        }
        let rim = u.min(v);
        return match (smoker, slot, rim) {
            (true, 1, 0..=1) => 2,
            (true, 1, 2) => 4,
            (true, 1, 3) => 6,
            (true, 1, 4) => 3,
            (true, 1, _) => 0,
            (_, 3, 0..=2) => 2,
            (_, 3, _) => {
                if u == 3 || v == 3 {
                    1
                } else {
                    3
                }
            }
            _ if u == 1 && v == 1 => 6,
            _ if rim == 0 => 5,
            _ if rim == 1 => 4,
            _ => match super::grain(4294, x / 3, y / 2) % 6 {
                0 => 2,
                1..=3 => 3,
                _ => 4,
            },
        };
    }
    let panel = match (smoker, slot) {
        (false, 2) => &JACKET,
        (false, _) => &BLAST,
        (true, 2) => &STAVES,
        (true, _) => &HEARTH,
    };
    match panel[y as usize][u as usize] {
        b'*' => fire(x, y, smoker, slot),
        b'0' if smoker && slot >= FIRE => {
            if y == 5 {
                12
            } else {
                5
            }
        }

        b'a' => 10,
        b'b' => 11,

        mark => usize::from(mark - b'0'),
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for slot in 0..16 {
        let tile = parent(slot);
        let look = is_original_face(pack, tile / 3, tile % 3);

        let inks = STEEL;
        for y in 0..16 {
            for x in 0..16 {
                for row in 0..2 {
                    let [_, r, g, b] = inks[paint(row == 1, slot, x, y)].to_be_bytes();
                    let mut pixel = [r, g, b, 255];
                    if !look {
                        let base = super::pixel(tile / 3, tile % 3, x, y);
                        let wash = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                        for c in 0..3 {
                            let delta = i32::from(wash[c]) - i32::from(base[c]);
                            pixel[c] = (i32::from(pixel[c])
                                + delta * i32::from(wash[3]) / (4 * 255))
                                .clamp(0, 255) as u8;
                        }
                    }
                    sheet[(slot * 16 + x, row * 16 + y)] = Rgba(pixel);
                }
            }
        }
    }
    sheet
}

#[test]
fn kilns_animate_only_the_fire() {
    let mut seen = Vec::new();
    for look in Look::ALL {
        let sheet = sheet(&look.terrain());
        assert!(sheet.pixels().all(|p| p[3] == 255));
        for row in 0..2 {
            let face = |slot: u32| {
                image::imageops::crop_imm(&sheet, 16 * slot, 16 * row, 16, 16).to_image()
            };
            for slot in 0..=FIRE {
                let pixels = face(slot);
                assert!(!seen.contains(&pixels), "{look:?} {row} {slot}");
                seen.push(pixels);
            }
            for frame in FIRE..16 {
                let next = if frame == 15 { FIRE } else { frame + 1 };
                let (current, next) = (face(frame), face(next));
                assert_ne!(current, next, "{look:?} {row} {frame}");
                let panel = if row == 0 { BLAST } else { HEARTH };
                for (x, y, pixel) in current.enumerate_pixels() {
                    if panel[y as usize][x.min(15 - x) as usize] != b'*' {
                        assert_eq!(*pixel, next[(x, y)]);
                    }
                }
            }
        }
    }
    assert_eq!(index(FIRST - 1), None);
    assert_eq!(index(FIRST + HEIGHT), None);
}
