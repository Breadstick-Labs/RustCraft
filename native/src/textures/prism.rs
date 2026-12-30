//! Marine masonry. Each shape, including its cut faces, keeps the same
//! material and phase so a stair can meet a wall without a change of color.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};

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
    b"4441123442144453",
    b"4336534410444214",
    b"4455434245444134",
    b"4463243156444444",
    b"4320333432335633",
    b"3024563114454233",
    b"3233124444343133",
    b"2313423444410231",
    b"1365414446533334",
    b"0355243354344432",
    b"4442433462544333",
    b"4304443221445423",
    b"4434443045436233",
    b"3334352444444213",
    b"3225621444430133",
    b"3334333343654333",
];
const TIDE: [u32; BRICK as usize] = [
    0x326f69, 0x367576, 0x397987, 0x438690, 0x3a777e, 0x306568, 0x315670, 0x41587c, 0x374e65,
    0x335d64, 0x386b61, 0x407766, 0x4a8270, 0x49777c, 0x416d83, 0x518791, 0x3c7782, 0x356b80,
    0x426583, 0x40556f, 0x34556a, 0x30616c,
];

fn rough(x: u32, y: u32, slot: u32) -> Rgb {
    let key = CHIPS[y as usize][x as usize] - b'0';
    let palette = [0x437f74, 0x549587, 0x65a694, 0x7cbba7, 0x9fd2b6];
    if key > 1 {
        return rgb(palette[usize::from(key - 2)]);
    }
    let mut color = rgb(TIDE[slot as usize]);

    if key == 1 {
        color = color.map(|v| v + 16);
    }
    color
}

// Two long blocks with the joint on opposite halves of the tile.
fn brick(x: u32, y: u32) -> Rgb {
    let u = (x + 8 * (y / 8)) % 16;
    let mut key = match (u, y % 8) {
        (0, _) | (_, 0) => 0,
        (1, 1..=3) | (2..=7, 1) => 7,
        (1, _) | (_, 1) => 5,
        (15, _) | (_, 7) => 1,
        (2, _) | (_, 2) => 3,
        (14, _) | (_, 6) => 5,
        _ => 4,
    };
    let grain = CHIPS[y as usize][x as usize];
    if grain >= b'5' && key < 7 {
        key += 1;
    } else if grain < b'2' && key >= 2 {
        key -= 1;
    }
    rgb([
        0x437976, 0x4d8c83, 0x58988d, 0x61a698, 0x6bafa0, 0x79bba6, 0x91c8af, 0xa1d6bb,
    ][key])
}

fn dark(x: u32, y: u32) -> Rgb {
    let shard = CHIPS[y as usize][x as usize] - b'0';
    let key = match (x % 4, y % 4) {
        (3, _) | (_, 3) => usize::from(shard > 3),
        (0, 0) => 5 + usize::from(shard > 3),
        (0, _) | (_, 0) => 3 + usize::from(shard / 2),
        _ => 2 + usize::from(shard / 2),
    };
    rgb([
        0x192f29, 0x203932, 0x214238, 0x255041, 0x305749, 0x396555, 0x497861,
    ][key])
}

fn lantern(x: u32, y: u32, frame: u32) -> Rgb {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let d = u.min(v);
    let r = u.max(v);
    let rim = match (d, r) {
        (0, 0..=2) => 0x46746a,
        (0, _) => 0x588e81,
        (1, 1..=2) => 0x709d8d,
        (1, _) | (2, 2) => 0x86b6a4,
        (2, _) | (3, 3) => 0xb2d1be,
        _ => {
            // A broad pearl core with a slow, shallow shimmer.
            let depth = (2 * d + r - 9) / 2;
            let shimmer = [7, 11, 13, 12, 8, 3, 0, 2][((frame + depth) % 8) as usize];
            let glow = shimmer + depth * 3;
            return [215, 222, 211].map(|c| (c + glow).min(255) as u8);
        }
    };
    rgb(rim)
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for (i, id) in PARENTS.into_iter().enumerate() {
        let range = START[i]..START.get(i + 1).copied().unwrap_or(COUNT);
        let parent = id * 3;
        let look = is_original_face(pack, id, 0);

        for y in 0..16 {
            for x in 0..16 {
                let mut wash = [0; 3];
                if !look {
                    let pixel = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    let base = super::pixel(id, 0, x, y);
                    for c in 0..3 {
                        wash[c] = (i32::from(pixel[c]) - i32::from(base[c])) * i32::from(pixel[3])
                            / (4 * 255);
                    }
                }
                for slot in range.clone() {
                    let mut color = match slot {
                        BRICK => brick(x, y),
                        DARK => dark(x, y),
                        LAMP.. => lantern(x, y, slot - LAMP),
                        _ => rough(x, y, slot),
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
