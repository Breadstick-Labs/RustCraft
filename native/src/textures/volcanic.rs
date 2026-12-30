//! The slab, stair and wall are cut from the same dressed stone. Keep
//! their grain at block scale and their bed joints on the launch grid.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};

pub(crate) const FIRST: u32 = 1961;
pub(crate) const TOP: u32 = 1664;
pub(crate) const HEIGHT: u32 = 32;

// Rough, polished, brick and relief in each family, with one editable
// terrain parent per finish. Each group has a side, a top and an underside.
const PARENTS: [u32; 8] = [87, 1, 45, 112, 12, 24, 98, 89];
const COUNT: u32 = PARENTS.len() as u32 * 3;

fn finish(id: u16) -> Option<usize> {
    let offset = match id {
        4122..=4147 => usize::from(id - 4122),
        _ => return None,
    };
    let form = offset % 13;
    let cut = if form < 4 { form } else { (form - 4) % 3 };
    Some(4 * (offset / 13) + cut)
}

pub(crate) fn selector(id: u16, face: u32) -> Option<u32> {
    finish(id).map(|i| FIRST + 3 * i as u32 + face.min(2))
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < COUNT)
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    PARENTS[finish(id).unwrap()] * 3 + face.min(2)
}

// Mean side color from each Classic finish.
pub(crate) fn pigment(id: u16) -> [u8; 3] {
    [
        [139, 66, 65],
        [143, 69, 67],
        [138, 66, 65],
        [141, 69, 66],
        [183, 161, 82],
        [187, 165, 85],
        [183, 160, 82],
        [188, 166, 86],
    ][finish(id).unwrap()]
}

fn ramp(sulfur: bool) -> [u32; 10] {
    match sulfur {
        false => [
            0x472024, 0x5d2527, 0x6b2d32, 0x773839, 0x84403f, 0x974747, 0xa7554f, 0xb66056,
            0xc86b5f, 0xbd7971,
        ],

        true => [
            0x81602e, 0x907339, 0x9e8544, 0xa9924a, 0xb59f51, 0xc2ac57, 0xd1bd62, 0xe0cd6e,
            0xf3df83, 0xfaef9e,
        ],
    }
}

type Grain = [&'static [u8; 16]; 16];

// Red mineral seams folded through one another, breaking into short
// shelves. The lighter lips carry on across both edges of the tile.
const FOLDS: Grain = [
    b"4446254554344566",
    b"6543644444413566",
    b"5234666543422666",
    b"2115663623435545",
    b"1444556215416665",
    b"5434543416555565",
    b"2437751252146565",
    b"4652564453325573",
    b"5433155641444551",
    b"4213545656234444",
    b"3324445666553323",
    b"5547446456656713",
    b"5666754546754452",
    b"6562242545553234",
    b"4655154533564455",
    b"4456544415555453",
];

// Sulfur breaks into larger angular lenses with chalky tips.
const LENSES: Grain = [
    b"3324555336533343",
    b"4444645444322334",
    b"4457665562233343",
    b"3365476553434442",
    b"3343445411546554",
    b"3454333555445433",
    b"4454444553663354",
    b"6775447554666667",
    b"4545543215566556",
    b"5321445566654434",
    b"5425225454445356",
    b"5422244554333165",
    b"4434455265344335",
    b"5543554255644334",
    b"3233321146654333",
    b"1453346543764334",
];

// Use a different cross-section on each face. Polish leaves only the
// deepest seams and a few glints beneath the surface.
fn grain(sulfur: bool, face: u32, x: u32, y: u32) -> u8 {
    let (u, v) = match face {
        1 => (y + 5, x + 9),
        2 => (x + 11, y + 6),
        _ => (x, y),
    };
    let field = if sulfur { &LENSES } else { &FOLDS };
    field[(v % 16) as usize][(u % 16) as usize] - b'0'
}

fn polished(x: u32, y: u32, g: u8) -> u8 {
    match (x, y) {
        (15, _) | (_, 15) => 1 + u8::from(g > 5),
        (0, _) | (_, 0) => 7 + u8::from(g > 6),
        _ => g.clamp(4, 6),
    }
}

fn brick(x: u32, y: u32, g: u8) -> u8 {
    let u = (x + (y / 8) * 8) % 16;
    match (u, y % 8) {
        (0, _) | (_, 0) => 1 + u8::from(g >= 5),
        (1, _) | (_, 1) => 6 + u8::from(g >= 5),
        (15, _) | (_, 7) => 3 + u8::from(g > 5),
        _ => g.clamp(4, 6),
    }
}

// Continuous cuts around a sunken diamond and stepped arches.
const CINNABAR: [&[u8; 6]; 12] = [
    b"......", b".#####", b".#...#", b"##.#..", b".#..##", b"..##.#", b"..##.#", b".#..##",
    b"##.#..", b".#...#", b".#####", b"......",
];
const SULFUR: [&[u8; 6]; 12] = [
    b"......", b".##...", b".#.###", b".#.#..", b".###.#", b"....##", b"....##", b".###.#",
    b".#.#..", b".#.###", b".##...", b"......",
];

fn relief(x: u32, y: u32, g: u8, sulfur: bool) -> u8 {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    if u.min(v) == 0 {
        return polished(x, y, g);
    }
    if u.min(v) == 1 {
        return if x == 1 || y == 1 { 2 } else { 7 };
    }
    let carving = if sulfur { &SULFUR } else { &CINNABAR };
    let mark = |a: u32, b: u32| {
        if (2..14).contains(&a) && (2..14).contains(&b) {
            carving[(b - 2) as usize][(a.min(15 - a) - 2) as usize]
        } else {
            b'.'
        }
    };
    match mark(x, y) {
        b'#' if mark(x, y - 1) == b'.' => 2,
        b'#' => 3,
        _ if mark(x, y - 1) == b'#' => 7,
        _ if mark(x - 1, y) == b'#' => 6,
        _ => g.clamp(4, 6),
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for slot in 0..COUNT {
        let face = slot % 3;
        let material = slot / 3;
        let sulfur = material >= 4;
        let id = PARENTS[material as usize];
        let parent = id * 3 + face;
        let look = is_original_face(pack, id, face);

        let palette = ramp(sulfur);
        for y in 0..16 {
            for x in 0..16 {
                let g = grain(sulfur, face, x, y);
                let shade = match material % 4 {
                    0 => g,
                    1 => polished(x, y, g),
                    2 => brick(x, y, g),
                    _ => relief(x, y, g, sulfur),
                };
                let [_, r, g, b] = palette[shade as usize].to_be_bytes();
                let mut pixel = Rgba([r, g, b, 255]);
                if !look {
                    // Scale the parent's edit by its coverage. Leave
                    // transparent legacy packs with opaque Classic art.
                    let chip = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    let base = super::pixel(id, face, x, y);
                    for c in 0..3 {
                        let delta = (i32::from(chip[c]) - i32::from(base[c])) * i32::from(chip[3])
                            / (4 * 255);
                        pixel[c] = (i32::from(pixel[c]) + delta).clamp(0, 255) as u8;
                    }
                }
                sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = pixel;
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn profiles_share_their_finish_without_borrowing_the_next_family() {
        assert_eq!(selector(4121, 0), None);
        assert_eq!(selector(4148, 0), None);
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 24), None);
        for (start, offset, parents) in [(4122, 0, [87, 1, 45, 112]), (4135, 12, [12, 24, 98, 89])]
        {
            for (form, cut) in [0, 1, 2, 3, 0, 1, 2, 0, 1, 2, 0, 1, 2]
                .into_iter()
                .enumerate()
            {
                let id = start + form as u16;
                assert_eq!(pigment(id), pigment(start + cut as u16));
                for face in 0..3 {
                    assert_eq!(
                        selector(id, face).and_then(index),
                        Some(offset + cut * 3 + face)
                    );
                    assert_eq!(source(id, face), parents[cut as usize] * 3 + face);
                }
            }
        }
    }

    fn at(slot: u32, x: u32, y: u32) -> (u32, u32) {
        (slot % 16 * 16 + x, slot / 16 * 16 + y)
    }

    #[test]
    fn opaque_faces_keep_distinct_grain_and_aligned_joints() {
        let mut seen = HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, 32));
            for slot in 0..32 {
                let mut tile = Vec::new();
                let mut light = 0;
                for y in 0..16 {
                    for x in 0..16 {
                        let pixel = art[at(slot, x, y)];
                        if slot >= 24 {
                            assert_eq!(pixel.0, [0; 4]);
                            continue;
                        }
                        let [r, g, b, a] = pixel.0;
                        assert_eq!(a, 255);
                        light += 3 * u32::from(r) + 6 * u32::from(g) + u32::from(b);
                        // A half slab exposes one complete course of the 16 × 8 bond.
                        if slot / 3 % 4 == 2
                            && (y.is_multiple_of(8) || (x + y / 8 * 8).is_multiple_of(16))
                        {
                            let shoulder = art[at(slot, (1 + y / 8 * 8) % 16, y / 8 * 8 + 1)];
                            assert!(g < shoulder[1]);
                        }
                        tile.push(pixel);
                    }
                }
                if slot < 24 {
                    let mean = light / 2560;
                    assert!(
                        if slot < 12 { mean < 135 } else { mean > 150 },
                        "{look:?} slot {slot}, luma {mean}"
                    );
                    assert!(seen.insert(tile), "{look:?} duplicate slot {slot}");
                }
            }
        }
    }

    #[test]
    fn parent_edits_are_local_and_transparency_preserves_the_stone() {
        let mut pack = Look::Classic.terrain();
        let mut expected = sheet(&pack);
        let blank = RgbaImage::from_pixel(256, 384, Rgba([0, 255, 0, 0]));
        assert_eq!(sheet(&blank), expected);
        for slot in 0u32..24 {
            let id = 4122 + (slot / 12 * 13 + slot / 3 % 4) as u16;
            let parent = source(id, slot % 3);
            let (x, y) = (slot % 16, slot / 16);
            let texel = &mut pack[at(parent, x, y)];
            let alpha = if slot.is_multiple_of(2) { 255 } else { 128 };
            let delta = i32::from(texel[1]) * alpha / (4 * 255);
            *texel = Rgba([texel[0], 0, texel[2], alpha as u8]);
            let pixel = &mut expected[at(slot, x, y)];
            pixel[1] = pixel[1].saturating_sub(delta as u8);
        }
        assert_eq!(sheet(&pack), expected);
    }
}
