//! One row per workshop. The portable stack shows the unlit front.
//! The cooler shell, cap and sole stay fixed as the front changes.
use super::{Look, Rgba, RgbaImage, builtin};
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
    0x19191e, 0x272932, 0x393b43, 0x484c55, 0x5e6369, 0x7c8082, 0x9c9e99, 0xc4c5b9, 0x40291f,
    0x63422c, 0x825937, 0xab7b47, 0x9c331d, 0xe75b22, 0xff9e32, 0xffe993,
];
const ENAMEL: [u32; 16] = [
    0x201c2c, 0x29263c, 0x38374a, 0x4b4d65, 0x636881, 0x838d9e, 0xa9b9c2, 0xe1e5db, 0x492635,
    0x743b2a, 0xa9592b, 0xd98b42, 0xb4322f, 0xff6425, 0xffb142, 0xfff0ac,
];

type Panel = [&'static [u8; 8]; 16];
const BLAST: Panel = [
    b"56666555",
    b"65222222",
    b"61722233",
    b"54133333",
    b"32132222",
    b"32124566",
    b"32156111",
    b"44261000",
    b"66251**3",
    b"55251**4",
    b"44251**4",
    b"44251**4",
    b"44241000",
    b"44235555",
    b"33111111",
    b"22222222",
];
const JACKET: Panel = [
    b"56666555",
    b"65222222",
    b"61722233",
    b"54133333",
    b"32132222",
    b"32122222",
    b"32111111",
    b"44222222",
    b"66666666",
    b"55555555",
    b"44445555",
    b"44444444",
    b"44444444",
    b"44444444",
    b"33333333",
    b"22222222",
];
const HEARTH: Panel = [
    b"9ab44444",
    b"a9882222",
    b"a9856777",
    b"9a850000",
    b"9a850000",
    b"9a850000",
    b"99854555",
    b"8a812222",
    b"ba888888",
    b"a9861111",
    b"9a85****",
    b"9a84****",
    b"9a84****",
    b"9983****",
    b"9a822222",
    b"89811111",
];
const STAVES: Panel = [
    b"9ab44444",
    b"a9882222",
    b"a9855666",
    b"9a854455",
    b"9a844444",
    b"9a844445",
    b"99833344",
    b"8a812222",
    b"ba888888",
    b"a98ba98a",
    b"9a8a998a",
    b"9a888888",
    b"9a844555",
    b"99844444",
    b"9a833333",
    b"89822222",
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

fn paint(smoker: bool, slot: u32, x: u32, y: u32, story: bool) -> usize {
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
            (true, 1, 3) => {
                if story {
                    7
                } else {
                    6
                }
            }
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
            _ if u == 1 && v == 1 => 7,
            _ if rim == 0 => 5,
            _ if rim == 2 => 1,
            _ if (x + y / 3) % 5 < 2 => 4,
            _ => 3,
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
        b'0' if story && smoker && (u, y) == (4, 3) => 4,
        b'a' => 10,
        b'b' => 11,
        b'7' if story && !smoker => 11,
        mark => usize::from(mark - b'0'),
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for slot in 0..16 {
        let tile = parent(slot);
        let look = builtin(pack, tile / 3, tile % 3);
        let story = look == Some(Look::Storybook);
        let inks = if story { ENAMEL } else { STEEL };
        for y in 0..16 {
            for x in 0..16 {
                for row in 0..2 {
                    let [_, r, g, b] = inks[paint(row == 1, slot, x, y, story)].to_be_bytes();
                    let mut pixel = [r, g, b, 255];
                    if look.is_none() {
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
fn kilns_animate_only_the_fire_in_each_look() {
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
