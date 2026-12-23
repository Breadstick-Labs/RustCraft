//! Purpur paving, fluted columns and carved soulshale.
use super::{Look, Rgba, RgbaImage, builtin};

pub(crate) const FIRST: u32 = 1993;
pub(crate) const TOP: u32 = 1696;
pub(crate) const HEIGHT: u32 = 16;

const PARENTS: [u32; 3] = [98, 1, 49];

fn finish(id: u16) -> Option<usize> {
    match id {
        4148 | 4150 | 4151 => Some(0),
        4149 => Some(1),
        4152 => Some(2),
        _ => None,
    }
}

pub(crate) fn selector(id: u16, face: u32) -> Option<u32> {
    finish(id).map(|i| FIRST + 3 * i as u32 + face.min(2))
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST)
        .filter(|&i| i < 3 * PARENTS.len() as u32)
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    PARENTS[finish(id).unwrap()] * 3 + face.min(2)
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    [[169, 117, 171], [174, 122, 176], [44, 75, 84]][finish(id).unwrap()]
}

fn ramp(shale: bool, story: bool) -> [u32; 9] {
    match (shale, story) {
        (false, false) => [
            0x734877, 0x86568b, 0x976499, 0xa26ba6, 0xab76ad, 0xb480b6, 0xbf8bbf, 0xc997ca,
            0xd8acd9,
        ],
        (false, true) => [
            0x694274, 0x81528e, 0x905e9f, 0xa16eae, 0xae7ab6, 0xbe89be, 0xcd96c5, 0xe0aacf,
            0xedbbd6,
        ],
        (true, false) => [
            0x11212e, 0x192f3c, 0x213c49, 0x294852, 0x31545c, 0x385e64, 0x436c6e, 0x528080,
            0x68908c,
        ],
        (true, true) => [
            0x101c30, 0x172c43, 0x1c4055, 0x214c5e, 0x285b68, 0x306975, 0x3d7b80, 0x56918d,
            0x76aaa1,
        ],
    }
}

// Four small dressed stones. The two cuts through the center of the tile
// fall on joints, so a stair or slab keeps the full shoulder on each course.
fn paving(x: u32, y: u32, face: u32, story: bool) -> usize {
    let stone = (x / 8 + 2 * (y / 8) + face) % 4;
    let (u, v) = (x % 8, y % 8);
    let vein = (u + v + 3 * stone) % 11;
    match (u, v) {
        (0, _) | (_, 0) => 1 + usize::from(vein < 4),
        (1, 1..=5) | (1..=6, 1) => {
            if story && vein < 3 {
                8
            } else {
                6 + usize::from(vein >= 6)
            }
        }
        (7, _) | (_, 7) => 3 + usize::from(vein < 5),
        _ => {
            let glint = if story { vein < 5 } else { vein < 3 };
            4 + usize::from(stone == 1 || stone == 2) + usize::from(glint)
        }
    }
}

// The end is a square socket with a diamond-shaped core. The side grain
// transposes for horizontal runs, following quarry::pillar_face.
fn pillar(x: u32, y: u32, cap: bool, story: bool) -> usize {
    if cap {
        let (u, v) = (x.min(15 - x), y.min(15 - y));
        return match u.min(v) {
            0 => 2,
            1 => 7,
            2 => 5,
            3 => 1,
            _ => match u + v {
                13.. => 7,
                12 => 6,
                11 => 2,
                _ => 4 + usize::from(story),
            },
        };
    }
    let high = (y + 5 * (x / 4)) % 16 < if story { 8 } else { 5 };
    [2, 6, 5, 4, 1, 6, 5, 5, 4, 4, 2, 6, 5, 4, 3, 4][x as usize]
        + usize::from(high) * (1 + usize::from(story && x % 4 == 1))
}

// One half of a singing mask. Paired arched brows flank the keystone
// above the recessed mouth. Keep its interior darker than the frame.
const MASK: [&[u8; 8]; 16] = [
    b"22222222",
    b"26777777",
    b"27112223",
    b"27145623",
    b"26156463",
    b"25110015",
    b"25126765",
    b"25153661",
    b"26145210",
    b"26145100",
    b"25134100",
    b"25134210",
    b"25123462",
    b"24111236",
    b"24333333",
    b"22222222",
];

fn relief(x: u32, y: u32, face: u32, story: bool) -> usize {
    let cut = usize::from(MASK[y as usize][x.min(15 - x) as usize] - b'0');
    let bed = (y + x / 5 + face * 3) % 8;
    cut + usize::from(cut >= 2 && (bed < 2 || (story && cut >= 6)))
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for (i, id) in PARENTS.into_iter().enumerate() {
        for face in 0..3 {
            let parent = id * 3 + face;
            let look = builtin(pack, id, face);
            let story = look == Some(Look::Storybook);
            let palette = ramp(i == 2, story);
            for y in 0..16 {
                for x in 0..16 {
                    let (u, v) = if i == 1 && face == 2 { (y, x) } else { (x, y) };
                    let shade = match i {
                        0 => paving(u, v, face, story),
                        1 => pillar(u, v, face == 1, story),
                        _ => relief(u, v, face, story),
                    };
                    let [_, r, g, b] = palette[shade].to_be_bytes();
                    let mut p = Rgba([r, g, b, 255]);
                    if look.is_none() {
                        let chip = pack[(parent % 16 * 16 + u, parent / 16 * 16 + v)];
                        let base = super::pixel(id, face, u, v);
                        for c in 0..3 {
                            let delta = (i32::from(chip[c]) - i32::from(base[c]))
                                * i32::from(chip[3])
                                / (4 * 255);
                            p[c] = (i32::from(p[c]) + delta).clamp(0, 255) as u8;
                        }
                    }
                    sheet[((i as u32 * 3 + face) * 16 + x, y)] = p;
                }
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_share_the_paving_but_keep_both_pillar_directions() {
        assert_eq!(selector(4147, 0), None);
        assert_eq!(selector(4153, 0), None);
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 9), None);
        for (id, slot, parent) in [
            (4148, 0, 98),
            (4149, 3, 1),
            (4150, 0, 98),
            (4151, 0, 98),
            (4152, 6, 49),
        ] {
            for face in 0..=3 {
                assert_eq!(selector(id, face).and_then(index), Some(slot + face.min(2)));
                assert_eq!(source(id, face), parent * 3 + face.min(2));
            }
        }
        assert_eq!(pigment(4148), pigment(4150));
        assert_eq!(pigment(4148), pigment(4151));
    }

    #[test]
    fn joint_alignment_rotation_and_mask_survive_both_looks() {
        let mut seen = std::collections::HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, 16));
            for slot in 0..16 {
                let mut tile = Vec::new();
                for y in 0..16 {
                    for x in 0..16 {
                        let pixel = art[(slot * 16 + x, y)];
                        if slot >= 9 {
                            assert_eq!(pixel.0, [0; 4]);
                            continue;
                        }
                        assert_eq!(pixel[3], 255);
                        tile.push(pixel);
                        if slot == 5 {
                            assert_eq!(pixel, art[(48 + y, x)]);
                        }
                    }
                }
                if slot < 9 {
                    assert!(seen.insert(tile), "{look:?} duplicate slot {slot}");
                }
            }
            for face in 0..3 {
                let p = |x, y| art[(16 * face + x, y)][1];
                for cut in [0, 8] {
                    for t in [3, 11] {
                        assert!(p(cut, t) < p(cut + 1, t));
                        assert!(p(t, cut) < p(t, cut + 1));
                    }
                }
                let shale = |x, y| art[(96 + 16 * face + x, y)][1];
                assert!(shale(7, 9) < shale(4, 9));
                assert!(shale(4, 5) < shale(4, 6));
            }
            assert!(art[(64 + 7, 7)][1] > art[(64 + 3, 7)][1]);
        }
    }

    #[test]
    fn edited_faces_follow_the_grain_and_ignore_hidden_rgb() {
        let mut pack = Look::Classic.terrain();
        let mut expected = sheet(&pack);
        assert_eq!(
            sheet(&RgbaImage::from_pixel(256, 384, Rgba([255, 0, 0, 0]))),
            expected
        );
        for slot in 0..9 {
            let parent = source([4148, 4149, 4152][(slot / 3) as usize], slot % 3);
            let texel = &mut pack[(parent % 16 * 16 + 2, parent / 16 * 16 + 7)];
            let alpha = if slot % 2 == 0 { 255 } else { 128 };
            let delta = (255 - i32::from(texel[1])) * alpha / (4 * 255);
            *texel = Rgba([texel[0], 255, texel[2], alpha as u8]);
            let (x, y) = if slot == 5 { (7, 2) } else { (2, 7) };
            let dst = &mut expected[(16 * slot + x, y)];
            dst[1] = dst[1].saturating_add(delta as u8);
        }
        assert_eq!(sheet(&pack), expected);
    }
}
