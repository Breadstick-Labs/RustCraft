//! Marine masonry. Each shape, including its cut faces, keeps the same
//! material and phase so a stair can meet a wall without a change of color.
use super::{Look, Rgba, RgbaImage, builtin};

pub(crate) const FIRST: u32 = 1929;
pub(crate) const TOP: u32 = 1632;
pub(crate) const HEIGHT: u32 = 32;

// The renderer interpolates successive fissure colors every 15 seconds.
// The two middle slots are static. The lantern cycles at two frames/sec.
const BRICK: u32 = 22;
const DARK: u32 = 23;
const LAMP: u32 = 24;
const COUNT: u32 = 32;

// One editable launch parent per material. Using its side for every
// face keeps the wash continuous through cuts and animation frames.
const PARENTS: [u32; 4] = [4, 98, 49, 89];
const START: [u32; 4] = [0, BRICK, DARK, LAMP];

fn material(id: u16) -> Option<usize> {
    match id {
        4111 | 4115 | 4118 | 4121 => Some(0),
        4112 | 4116 | 4119 => Some(1),
        4113 | 4117 | 4120 => Some(2),
        4114 => Some(3),
        _ => None,
    }
}

pub(crate) fn selector(id: u16, _face: u32) -> Option<u32> {
    material(id).map(|i| FIRST + START[i])
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < COUNT)
}

pub(crate) fn source(id: u16, _face: u32) -> u32 {
    PARENTS[material(id).unwrap()] * 3
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    [
        [89, 155, 151],
        [104, 171, 157],
        [43, 80, 76],
        [183, 212, 203],
    ][material(id).unwrap()]
}

type Rgb = [u8; 3];

fn rgb(hex: u32) -> Rgb {
    let [_, r, g, b] = hex.to_be_bytes();
    [r, g, b]
}

// Interlocking chips with no outside border. The 0 and 1 marks are the
// deep seam and its shallow lip. The body stays still as the color turns.
const CHIPS: [&[u8; 16]; 16] = [
    b"3432155432143444",
    b"2221644320443201",
    b"1005443201332055",
    b"5541310032101534",
    b"5430065543054143",
    b"3216543442143032",
    b"0021433200432120",
    b"5403110055011105",
    b"4316540554305415",
    b"3205431433214430",
    b"0144320332054332",
    b"4300312010432110",
    b"5433105643101565",
    b"5441541554320454",
    b"4321543011021433",
    b"4322054433003320",
];
const TIDE: [u32; BRICK as usize] = [
    0x387a85, 0x4589a0, 0x3c8290, 0x357d6b, 0x478c72, 0x317c79, 0x41647f, 0x635c86, 0x414f77,
    0x316380, 0x407e90, 0x3c756c, 0x365c73, 0x545980, 0x3f6a90, 0x4b93aa, 0x38848c, 0x327363,
    0x41876f, 0x347885, 0x495a80, 0x335675,
];

fn rough(x: u32, y: u32, slot: u32, story: bool) -> Rgb {
    let key = CHIPS[y as usize][x as usize] - b'0';
    let palette = if story {
        [0x39808b, 0x4a989a, 0x5eafa6, 0x7cc4b2, 0x9edfbf]
    } else {
        [0x488b88, 0x589e95, 0x6caea2, 0x80bdab, 0x99cfb5]
    };
    if key > 1 {
        return rgb(palette[usize::from(key - 2)]);
    }
    let mut color = rgb(TIDE[slot as usize]);
    if story {
        color = [color[0] - 16, color[1] - 12, color[2] + 7];
    }
    if key == 1 {
        color = color.map(|v| v + 16);
    }
    color
}

// Offset the second course by half a stone. A shallow wave scroll is
// incised below each lip, with the return cut filled in glazed masonry.
fn brick(x: u32, y: u32, story: bool) -> Rgb {
    let u = (x + 4 * (y / 8)) % 16;
    let rows: [&[u8; 16]; 8] = [
        b"1011111011101110",
        b"5677665156667651",
        b"6433343165433331",
        b"5445542164355541",
        b"5423542154334541",
        b"5334432155433431",
        b"6544432154443321",
        b"3222221032222110",
    ];
    let mut key = rows[y as usize % 8][u as usize] - b'0';
    if story && matches!((u, y % 8), (3, 3) | (4, 3) | (11, 4) | (11, 5)) {
        key = 6;
    }
    let ramp = if story {
        [
            0x265b69, 0x407d82, 0x49908a, 0x519f99, 0x62baaa, 0x78ceaf, 0x93dfbc, 0xcbf3ca,
        ]
    } else {
        [
            0x3c7575, 0x508f8a, 0x579e94, 0x60a999, 0x71b9a4, 0x82c5b1, 0x94cfb9, 0xaadfc6,
        ]
    };
    rgb(ramp[usize::from(key)])
}

fn dark(x: u32, y: u32, story: bool) -> Rgb {
    // Small inlaid squares with varied cuts on their corners.
    let mosaic = [1, 0, 2, 1, 2, 1, 0, 0, 0, 1, 2, 1, 0, 2, 0, 1];
    let cut = mosaic[(y / 4 * 4 + x / 4) as usize];
    let key = match (x % 4, y % 4) {
        (3, 3) => 0,
        (3, _) | (_, 3) => 1,
        (0, 0) => 5 + cut,
        (0, 1) | (1, 0) => 4 + cut,
        (2, 2) => 2,
        (1, 1) => 3 + cut,
        _ => 3,
    };
    let ramp = if story {
        [
            0x142836, 0x183444, 0x1a4656, 0x22545e, 0x276162, 0x306e6b, 0x407e70, 0x58a284,
        ]
    } else {
        [
            0x183532, 0x20413f, 0x284d49, 0x305853, 0x365f58, 0x3f6c60, 0x497469, 0x588677,
        ]
    };
    rgb(ramp[key])
}

fn lantern(x: u32, y: u32, frame: u32, story: bool) -> Rgb {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let rim = if story {
        [0x226677, 0x378d8e, 0x61beb0, 0xaceaca, 0xffdb8e]
    } else {
        [0x497d7a, 0x6b9b91, 0x92bdb0, 0xadd7c5, 0xcde5cf]
    };
    let band = match (u.min(v), u.max(v)) {
        (0, 0..=1) => 0,
        (0, 2 | 5..=7) => 1,
        (0, _) => 2,
        (1, 1) => 4,
        (1, 2) => 1,
        (1, 3..=4) => 2,
        (1, _) => 3,
        (2, 2) => 2,
        (2, 3) => 3,
        _ => {
            // A wave of light travels from the pearl to the rim.
            let depth = (u.min(v) * 2 + u.max(v) - 8) / 3;
            let pulse = [12, 18, 22, 18, 10, 3, 0, 3][((frame + depth) % 8) as usize];
            let tint = if story {
                [188, 215, 203]
            } else {
                [193, 210, 202]
            };
            let glow = pulse + depth * 8 + u.min(v) * 2;
            return tint.map(|v| (v + glow).min(255) as u8);
        }
    };
    rgb(rim[band])
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for (i, id) in PARENTS.into_iter().enumerate() {
        let range = START[i]..START.get(i + 1).copied().unwrap_or(COUNT);
        let parent = id * 3;
        let look = builtin(pack, id, 0);
        let story = look == Some(Look::Storybook);
        for y in 0..16 {
            for x in 0..16 {
                let mut wash = [0; 3];
                if look.is_none() {
                    let pixel = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    let base = super::pixel(id, 0, x, y);
                    for c in 0..3 {
                        wash[c] = (i32::from(pixel[c]) - i32::from(base[c])) * i32::from(pixel[3])
                            / (4 * 255);
                    }
                }
                for slot in range.clone() {
                    let mut color = match slot {
                        BRICK => brick(x, y, story),
                        DARK => dark(x, y, story),
                        LAMP.. => lantern(x, y, slot - LAMP, story),
                        _ => rough(x, y, slot, story),
                    };
                    for c in 0..3 {
                        color[c] = (i32::from(color[c]) + wash[c]).clamp(0, 255) as u8;
                    }
                    let [r, g, b] = color;
                    sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba([r, g, b, 255]);
                }
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pixel(art: &RgbaImage, slot: u32, x: u32, y: u32) -> Rgba<u8> {
        art[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
    }

    #[test]
    fn cut_faces_follow_their_material_on_every_shape() {
        assert_eq!(selector(4110, 0), None);
        assert_eq!(selector(4122, 0), None);
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 32), None);
        for (id, slot, parent) in [
            (4111, 0, 4),
            (4112, 22, 98),
            (4113, 23, 49),
            (4114, 24, 89),
            (4115, 0, 4),
            (4116, 22, 98),
            (4117, 23, 49),
            (4118, 0, 4),
            (4119, 22, 98),
            (4120, 23, 49),
            (4121, 0, 4),
        ] {
            for face in 0..3 {
                assert_eq!(selector(id, face).and_then(index), Some(slot));
                assert_eq!(source(id, face), 3 * parent);
            }
        }
    }

    #[test]
    fn only_fissures_and_lantern_glass_animate() {
        let mut frames = std::collections::HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, 32));
            assert!(art.pixels().all(|p| p[3] == 255));
            for slot in 0..32 {
                let tile = image::imageops::crop_imm(&art, slot % 16 * 16, slot / 16 * 16, 16, 16)
                    .to_image();
                assert!(
                    frames.insert(tile.into_raw()),
                    "{look:?} frame {slot} repeated"
                );
                if slot < 22 {
                    for y in 0..16 {
                        for x in 0..16 {
                            let next = pixel(&art, (slot + 1) % 22, x, y);
                            assert_eq!(
                                pixel(&art, slot, x, y) != next,
                                CHIPS[y as usize][x as usize] <= b'1'
                            );
                        }
                    }
                } else if slot >= 24 {
                    assert_eq!(pixel(&art, slot, 1, 1), pixel(&art, 24, 1, 1));
                    assert!(pixel(&art, slot, 7, 7)[0] > 225);
                }
            }
        }
    }

    #[test]
    fn edits_reach_every_frame_of_just_one_material() {
        let mut pack = Look::Classic.terrain();
        let before = sheet(&pack);
        for (id, slots) in [
            (4111, 0..22),
            (4112, 22..23),
            (4113, 23..24),
            (4114, 24..32),
        ] {
            let tile = source(id, 0);
            let pos = (tile % 16 * 16 + 3, tile / 16 * 16 + 5);
            let old = pack[pos];
            pack[pos] = Rgba([0, 255, 255, 255]);
            let after = sheet(&pack);
            for (x, y, value) in after.enumerate_pixels() {
                let slot = x / 16 + y / 16 * 16;
                assert_eq!(
                    *value != before[(x, y)],
                    slots.contains(&slot) && x % 16 == 3 && y % 16 == 5
                );
            }
            pack[pos] = Rgba([0, 255, 255, 0]);
            assert_eq!(sheet(&pack), before);
            pack[pos] = old;
        }
    }
}
