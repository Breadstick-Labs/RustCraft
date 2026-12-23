//! The slab, stair and wall are cut from the same dressed stone. Keep
//! their grain at block scale and their bed joints on the launch grid.
use super::{Look, Rgba, RgbaImage, brick_mortar, builtin};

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
        [190, 76, 56],
        [195, 82, 60],
        [171, 65, 50],
        [177, 80, 61],
        [225, 200, 73],
        [227, 203, 79],
        [200, 169, 57],
        [200, 175, 83],
    ][finish(id).unwrap()]
}

fn ramp(sulfur: bool, story: bool) -> [u32; 10] {
    match (sulfur, story) {
        (false, false) => [
            0x5b2228, 0x772e2b, 0x92332b, 0xa6382e, 0xb64233, 0xc14e39, 0xcc5a40, 0xde6f4d,
            0xf58c62, 0xffbb81,
        ],
        (false, true) => [
            0x522038, 0x73293e, 0x933044, 0xa93b47, 0xbb4244, 0xce5147, 0xe05f4b, 0xf17b58,
            0xffa461, 0xffda8d,
        ],
        (true, false) => [
            0x6a4c23, 0x876523, 0xaa8429, 0xc69e2c, 0xd8b937, 0xe6cf46, 0xeedc5e, 0xf6e87e,
            0xfff298, 0xffffc6,
        ],
        (true, true) => [
            0x604030, 0x85552c, 0xad7127, 0xcd962f, 0xe6ae35, 0xf2c94e, 0xffdc6d, 0xffec94,
            0xfff9bb, 0xffffec,
        ],
    }
}

type Grain = [&'static [u8; 16]; 16];

// Red mineral seams folded through one another, breaking into short
// shelves. The lighter lips carry on across both edges of the tile.
const FOLDS: Grain = [
    b"3655466445566776",
    b"5544555433446654",
    b"6666444466555546",
    b"6554433355444666",
    b"4432766544365554",
    b"3366554667766343",
    b"6635344466555436",
    b"6555555555633666",
    b"5553444443555555",
    b"4444366665544334",
    b"4333776655555554",
    b"3666655433777443",
    b"6665544435556663",
    b"5554443666445556",
    b"6633377666553436",
    b"5556666555536755",
];

// Sulfur breaks into larger angular lenses with chalky tips.
const LENSES: Grain = [
    b"5556664555643335",
    b"4556663565543334",
    b"4445555355666677",
    b"4455544335555666",
    b"5773446555444555",
    b"4666777544443555",
    b"6555666343776344",
    b"5553555577666673",
    b"6336344677355666",
    b"6666543666645556",
    b"5555553555664455",
    b"4434436645555665",
    b"6655665534436655",
    b"5555355433665555",
    b"4344345777655444",
    b"6663336666544436",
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

fn polished(x: u32, y: u32, g: u8, story: bool) -> u8 {
    let corner = x.min(15 - x) + y.min(15 - y);
    match (x, y) {
        _ if corner == 0 => 3,
        (15, _) | (_, 15) => 2 + u8::from(g >= 5),
        (0, _) | (_, 0) => 7 + u8::from(g >= 6),
        _ if story && corner == 2 => 9,
        (1, _) | (_, 1) if g > 4 => 7,
        (14, _) | (_, 14) if g < 5 => 4,
        // Two broken reflections on a satin plane.
        _ if (8..=11).contains(&(x + y)) && g >= 4 => 6 + u8::from(g >= 6),
        _ if x + y == 14 && g >= 5 => 6,
        _ if g <= 3 || (g == 4 && x + y >= 21) => 4,
        _ if g == 7 => 6,
        _ => 5,
    }
}

fn brick(x: u32, y: u32, g: u8, story: bool) -> u8 {
    let u = (x + y / 4 * 4) % 8;
    if brick_mortar(x, y) {
        return if (u == 0 || u == 7) && g <= 4 { 1 } else { 2 };
    }
    match (u, y % 4) {
        (1, 1) if story => 8,
        (7, 3) if g <= 4 => 2,
        (7, _) => 3,
        (_, 1) if g >= 4 => g.max(6),
        (1, _) if g >= 5 => 6,
        (_, 3) => 3 + u8::from(g >= 5),
        _ => g.clamp(4, 5),
    }
}

// Half patterns, mirrored at the center. The spider's four pairs of
// legs frame a faceted abdomen. The square mask has a stepped grin.
const SPIDER: [&[u8; 6]; 12] = [
    b"......", b"..#..#", b"..#.#o", b"#..###", b"##..##", b"..####", b"...###", b".##.o#",
    b"#..###", b"#.#..#", b"..#...", b"..#...",
];
const MASK: [&[u8; 6]; 12] = [
    b"...###", b".##..#", b".#....", b"#.###.", b"#.#o#.", b"..###.", b"......", b"#.#...",
    b"#..###", b".#....", b".##...", b"...###",
];

fn relief(x: u32, y: u32, g: u8, sulfur: bool, story: bool) -> u8 {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    if u.min(v) == 0 {
        return polished(x, y, g, story);
    }
    if u.min(v) == 1 {
        return if x == 1 || y == 1 { 2 } else { 7 };
    }
    let carving = if sulfur { &MASK } else { &SPIDER };
    let mark = |a: u32, b: u32| {
        if (2..14).contains(&a) && (2..14).contains(&b) {
            carving[(b - 2) as usize][(a.min(15 - a) - 2) as usize]
        } else {
            b'.'
        }
    };
    match mark(x, y) {
        b'o' => 9,
        b'#' if mark(x, y - 1) == b'.' => 0,
        b'#' => 1,
        _ if mark(x, y - 1) == b'#' => 8,
        _ if mark(x - 1, y) == b'#' => 7,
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
        let look = builtin(pack, id, face);
        let story = look == Some(Look::Storybook);
        let palette = ramp(sulfur, story);
        for y in 0..16 {
            for x in 0..16 {
                let g = grain(sulfur, face, x, y);
                let shade = match material % 4 {
                    0 if story && g == 7 && !(x + y).is_multiple_of(3) => 8,
                    0 if story && g == 2 => 3,
                    0 => g,
                    1 => polished(x, y, g, story),
                    2 => brick(x, y, g, story),
                    _ => relief(x, y, g, sulfur, story),
                };
                let [_, r, g, b] = palette[shade as usize].to_be_bytes();
                let mut pixel = Rgba([r, g, b, 255]);
                if look.is_none() {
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
    fn opaque_faces_keep_distinct_grain_and_aligned_joints_in_both_looks() {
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
                        // Each brick starts on a mortar line, with a lighter shoulder inside.
                        if slot / 3 % 4 == 2 && y.is_multiple_of(4) && (x + y).is_multiple_of(8) {
                            let shoulder = art[at(slot, x + 1, y + 1)];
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
