//! New poses derive their grain from a pack's existing log and plank faces.
//! The opening belongs to the outward face. Only level five shows a spill.
//! The last three cells lend the pack's glass grain to a translucent amber core.
use super::{Look, Rgba, RgbaImage, builtin, grain, storybook};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 1696;
pub(crate) const HONEY: std::ops::Range<u32> = FIRST + 8..FIRST + 11;
pub(crate) const TOP: u32 = super::HEIGHT
    + 64
    + super::timber::HEIGHT
    + super::canopy::HEIGHT
    + super::quarry::HEIGHT
    + 32
    + super::joinery::HEIGHT
    + super::lush::HEIGHT
    + 16
    + super::reef::HEIGHT
    + 32;

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..HONEY.end).contains(&tile).then(|| tile - FIRST)
}

pub(crate) fn selector(block: Block, face: u32) -> u32 {
    if block == Block::HoneyBlock {
        return HONEY.start + face.min(2);
    }
    let base = if block.launch_id() == 236 { 0 } else { 4 };
    let side = if face == 0 && block.honey() == Some(5) {
        3
    } else {
        face.min(2)
    };
    FIRST + base + side
}
pub(crate) fn source(block: Block, face: u32) -> u32 {
    let parent = match block {
        Block::HoneyBlock => 20,
        b if b.launch_id() == 236 => 17,
        _ => 5,
    };
    parent * 3 + face.min(2)
}

type Color = [i16; 3];

fn comb(x: u32, y: u32, top: bool) -> Color {
    if top {
        let (u, v) = ((2 * x).abs_diff(15), (2 * y).abs_diff(15));
        let ridge = u.max(v) + u.min(v) / 3;
        return match ridge {
            0..=2 => [149, 86, 40],
            3..=5 | 10..=11 => [252, 204, 92],
            6..=7 | 12..=13 => [173, 102, 39],
            14..=15 => [242, 181, 71],
            16.. => [165, 99, 42],
            _ => [253, 222, 134],
        };
    }
    let offset = match x {
        0..=2 | 13.. => 1,
        6..=9 => 4,
        _ => 0,
    };
    match (y + offset) % 5 {
        0 => [141, 78, 37],
        1 => [252, 194, 73],
        2 if (x + 2 * y) % 7 < 3 => [255, 211, 112],
        2 | 3 => [222, 151, 53],
        _ => [182, 107, 46],
    }
}

fn hive(x: u32, y: u32, top: bool) -> Color {
    if top {
        return match x % 5 {
            0 => [116, 78, 48],
            1 => [213, 167, 109],
            _ if (y + x).is_multiple_of(13) => [147, 101, 60],
            _ => [181, 130, 79],
        };
    }
    match (x, y) {
        (_, 0) => [217, 170, 111],
        (_, 1 | 15) => [102, 65, 40],
        (1 | 14, 4 | 12) => [98, 91, 81],
        (1 | 14, 3 | 11) => [170, 163, 143],
        (0 | 15, _) => [127, 87, 58],
        (_, 6 | 10) => [132, 88, 57],
        (_, 7 | 11) => [208, 162, 102],
        (7..=11, 4) | (5..=7, 13) => [151, 103, 63],
        _ => [177, 127, 78],
    }
}

fn opening(x: u32, y: u32, natural: bool, ready: bool) -> Option<Color> {
    let (left, right, rise) = if natural { (5, 9, 6) } else { (2, 13, 4) };
    if ready {
        let dx = if natural { 0 } else { 1 };
        match (x + dx, y.checked_sub(rise)) {
            (6..=8 | 11, Some(1)) | (7, Some(2..=5)) | (10..=11, Some(2)) => {
                return Some([255, 150, 8]);
            }
            (6, Some(2..=4)) | (8, Some(2)) | (10, Some(3)) => return Some([201, 88, 14]),
            (6 | 8, Some(5)) | (11, Some(3)) => return Some([252, 188, 27]),
            (7, Some(6)) => return Some([207, 105, 6]),
            _ => {}
        }
    }
    if (left..=right).contains(&x) {
        if y + 1 == rise || y == rise {
            return Some(if ready {
                if y + 1 == rise {
                    [211, 94, 6]
                } else {
                    [255, 191, 15]
                }
            } else if y + 1 == rise {
                [62, 39, 29]
            } else {
                [87, 55, 36]
            });
        }
        if y == rise + 1 {
            return Some(if ready {
                [255, 224, 97]
            } else {
                [212, 156, 81]
            });
        }
    }
    None
}

fn honey(face: u32, x: u32, y: u32) -> [u8; 4] {
    // A clear lip surrounds the denser syrup. Pockets rise along the side,
    // with a bright meniscus above and a darker pool at the base.
    let rim = x.min(15 - x).min(y.min(15 - y));
    let mut rgba: [u8; 4] = match (face, x, y, rim) {
        (_, 2..=5, 0, _) | (_, 0, 2..=3, _) => [255, 244, 158, 220],
        (_, 15, _, _) | (_, _, 15, _) => [181, 76, 14, 191],
        (_, _, _, 0) => [252, 168, 37, 195],
        (_, _, _, 1) => [255, 201, 49, 115],
        (_, 3..=5, 2, _) | (_, 2, 3, _) => [255, 234, 123, 218],
        (1, _, _, 2) => [255, 206, 61, 211],
        (1, 9..=11, 6, _) | (1, 8, 7, _) => [255, 223, 83, 226],
        (2, _, _, 2) => [183, 82, 13, 196],
        (2, _, _, _) => [222, 115, 17, 224],
        (0, _, 2, _) | (0, 4 | 5 | 10, 3, _) => [255, 206, 64, 224],
        (0, 4 | 11, 8, _) | (0, 10, 9, _) | (0, 6, 5, _) => [255, 227, 105, 217],
        (0, _, 12.., _) | (0, 4, 9, _) | (0, 11, 10, _) => [203, 93, 14, 213],
        _ => [244, 146, 23, 203],
    };
    let shift = (grain(238 + face, x / 2, y / 2) % 21) as i16 - 10;
    for c in &mut rgba[..3] {
        *c = (i16::from(*c) + shift).clamp(0, 255) as u8;
    }
    rgba
}

pub(crate) fn row(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, 16);
    for block in [Block::BeeNest, Block::Beehive] {
        let natural = block == Block::BeeNest;
        for slot in 0..4 {
            let ready = slot == 3;
            let face = if ready { 0 } else { slot };
            let sample = source(block, face);
            let offset = if natural { 0 } else { 4 };
            for y in 0..16 {
                for x in 0..16 {
                    let pixel = pack[(sample % 16 * 16 + x, sample / 16 * 16 + y)].0;
                    let wood = if natural {
                        comb(x, y, face == 1)
                    } else {
                        hive(x, y, face == 1)
                    };
                    let front = (face == 0).then(|| opening(x, y, natural, ready)).flatten();
                    let mut rgb = [255; 4];
                    for c in 0..3 {
                        let knot = (i16::from(pixel[c]) - 128) / 6;
                        let fleck = (grain(sample, x, y) % 15) as i16 - 7;
                        rgb[c] = (front.unwrap_or(wood)[c] + knot + fleck).clamp(5, 255) as u8;
                    }
                    out.put_pixel((offset + slot) * 16 + x, y, Rgba(rgb));
                }
            }
        }
    }
    for face in 0..3 {
        let tile = source(Block::HoneyBlock, face);
        let look = builtin(pack, tile / 3, face);
        for y in 0..16 {
            for x in 0..16 {
                let mut color = honey(face, x, y);
                match look {
                    Some(Look::Classic) => {}
                    Some(Look::Storybook) => color = storybook::pixel(tile / 3, face, x, y, color),
                    None => {
                        // Respect the artist's glass highlights. Even a completely
                        // clear pack must leave the syrup visible.
                        let p = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                        let weight = u16::from(p[3]) / 2;
                        for c in 0..3 {
                            color[c] = ((u16::from(color[c]) * (255 - weight)
                                + u16::from(p[c]) * weight)
                                / 255) as u8;
                        }
                    }
                }
                out.put_pixel((8 + face) * 16 + x, y, Rgba(color));
            }
        }
    }
    out
}

#[test]
fn apiary_every_side_faces_the_opening_only_once_and_only_five_spills() {
    use crate::terrain::{face_index, face_tile, source_tile, tile_index};
    let mut seen = std::collections::BTreeSet::new();
    let mut cells = 0;
    for &b in Block::ALL {
        for axis in 0..3 {
            for positive in [false, true] {
                let face = face_index(b, axis, positive);
                let id = tile_index(face_tile(b, face));
                if let Some(normal) = b.hive_face() {
                    let front = normal[axis] == if positive { 1 } else { -1 };
                    assert_eq!(face == 0, front);
                    assert_eq!(face == 1, axis == 1 && positive);
                    let slot = if b.launch_id() == 236 { 0 } else { 4 };
                    let wet = b.honey() == Some(5) && front;
                    assert_eq!(index(id), Some(slot + if wet { 3 } else { face }));
                    assert_eq!(
                        source_tile(b, face),
                        (if b.launch_id() == 236 { 51 } else { 15 }) + face
                    );
                    seen.insert(id);
                    cells += 1;
                } else if b == Block::HoneyBlock {
                    assert_eq!(index(id), Some(8 + face));
                    assert_eq!(source_tile(b, face), 60 + face);
                } else {
                    assert!(index(id).is_none(), "{b:?}");
                }
            }
        }
    }
    assert_eq!(cells, 48 * 6);
    assert!(seen.into_iter().eq(FIRST..FIRST + 8));
    assert_eq!(TOP, 1296);
    let code = include_str!("../voxel.wgsl");
    assert!(code.contains(&format!("i32(tile - {FIRST}u) * 16, {TOP})")));
}

#[test]
fn apiary_grain_follows_the_pack_and_preserves_the_ready_signal() {
    let dark = RgbaImage::from_pixel(256, 384, Rgba([2, 5, 7, 255]));
    let light = RgbaImage::from_pixel(256, 384, Rgba([240, 232, 225, 255]));
    let packs = [
        super::Look::Classic.terrain(),
        super::Look::Storybook.terrain(),
        dark,
        light,
    ];
    let mut distinct = std::collections::BTreeSet::new();
    for art in packs {
        let sheet = row(&art);
        assert_eq!(sheet.dimensions(), (256, 16));
        for slot in 0..8 {
            let pixels = image::imageops::crop_imm(&sheet, slot * 16, 0, 16, 16).to_image();
            assert!(pixels.pixels().all(|pixel| pixel[3] == 255));
            assert!(distinct.insert(pixels.into_raw()));
        }
        for (base, lip) in [(0, 6), (4, 4)] {
            let dark = sheet[(base * 16 + 7, lip)][0];
            let sap = sheet[((base + 3) * 16 + 7, lip)][0];
            assert!(sap > dark + 95);
            assert_eq!(sheet[(base * 16 + 3, 1)], sheet[((base + 3) * 16 + 3, 1)]);
        }
    }
}

#[test]
fn honey_uses_three_glass_faces_with_a_visible_translucent_core() {
    let [classic, story] = Look::ALL.map(|look| row(&look.terrain()));
    let mut pack = RgbaImage::new(256, 384);
    let clear = row(&pack);
    let code = include_str!("../voxel.wgsl");
    assert!(code.contains(&format!(
        "tile >= {}u && tile <= {}u",
        HONEY.start,
        HONEY.end - 1
    )));
    for face in 0..3 {
        let crop = |image: &RgbaImage| {
            image::imageops::crop_imm(image, 16 * (8 + face), 0, 16, 16).to_image()
        };
        let a = crop(&classic);
        let b = crop(&story);
        assert_ne!(a, b);
        assert_eq!(a, crop(&clear));
        assert!(
            a.pixels()
                .all(|p| p[0] > p[1] && p[1] > p[2] && (1..255).contains(&p[3]))
        );
        assert!(a.pixels().zip(b.pixels()).all(|(p, q)| p[3] == q[3]));
        assert!(a[(7, 7)][3] > a[(1, 7)][3]);
        let src = 60 + face;
        pack[(src % 16 * 16 + 5, src / 16 * 16 + 4)] = Rgba([16, 24, 242, 255]);
        let painted = crop(&row(&pack));
        assert_ne!(a[(5, 4)], painted[(5, 4)]);
        assert_eq!(a[(5, 4)][3], painted[(5, 4)][3]);
        assert_eq!(a[(4, 5)], painted[(4, 5)]);
    }
}
