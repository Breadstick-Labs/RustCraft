//! Kiln-fired clay and the small cutouts growing from its four-texel well.
use super::{Look, Rgba, RgbaImage, builtin, canopy, variants};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 1794;
pub(crate) const TOP: u32 = super::earth::TOP + super::earth::HEIGHT;
pub(crate) const HEIGHT: u32 = 32;
pub(crate) const INSIDE: u32 = FIRST + 3;

// Cacti, bamboo and azaleas use their solid plant materials directly.
const CUTOUTS: [Block; 19] = {
    use Block::*;
    [
        Flower,
        Sapling,
        SpruceSapling,
        BirchSapling,
        JungleSapling,
        AcaciaSapling,
        DarkOakSapling,
        MangrovePropagule,
        CherrySapling,
        PaleOakSapling,
        PoplarSapling,
        DeadBush,
        Fern,
        BrownMushroom,
        RedMushroom,
        CrimsonFungus,
        WarpedFungus,
        CrimsonRoots,
        WarpedRoots,
    ]
};

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..=INSIDE + CUTOUTS.len() as u32)
        .contains(&tile)
        .then(|| tile - FIRST)
}

pub(crate) fn selector(face: u32) -> u32 {
    FIRST + face.min(2)
}

pub(crate) fn source(face: u32) -> u32 {
    45 * 3 + face.min(2)
}

pub(crate) fn pigment() -> [u8; 3] {
    [169, 84, 58]
}

pub(crate) fn plant_tile(plant: Block) -> u32 {
    if plant == Block::Torchflower {
        return super::ancient::POTTED;
    }
    if plant.is_eyeblossom() {
        return super::pale::FIRST + 2 + u32::from(plant == Block::OpenEyeblossom);
    }
    if plant.launch_id() == 250 {
        return super::flora::selector(plant.variant(), true);
    }
    INSIDE + 1 + CUTOUTS.iter().position(|&p| p == plant).unwrap() as u32
}

// A rolled lip, a shadow under the lip, thumb marks in the slip and
// a darker foot. Horizontal surfaces share the same six-by-six grid.
const SIDE: [&[u8; 6]; 6] = [
    b"677665", b"222312", b"455443", b"445334", b"343344", b"122211",
];
const RIM: [&[u8; 6]; 6] = [
    b"566776", b"68a985", b"699a86", b"789986", b"689aa5", b"556665",
];
const FOOT: [&[u8; 6]; 6] = [
    b"222222", b"233342", b"234332", b"233332", b"243332", b"222222",
];
const WELL: [&[u8; 6]; 6] = [
    b"111111", b"000000", b"000000", b"111111", b"122211", b"223322",
];
const CLAY: [u32; 11] = [
    0x502828, 0x743731, 0x874032, 0x9b4c36, 0xb05a3e, 0xbd6849, 0xd47e55, 0xe99b6b, 0x422822,
    0x593728, 0x79503b,
];
const SLIP: [u32; 11] = [
    0x422436, 0x683042, 0x873b44, 0xa24a46, 0xb8554b, 0xc9674e, 0xe08a56, 0xffbb76, 0x382237,
    0x563342, 0x764939,
];

fn clay(pack: &RgbaImage, sheet: &mut RgbaImage) {
    for (i, design) in [SIDE, RIM, FOOT, WELL].into_iter().enumerate() {
        let face = if i == 3 { 0 } else { i as u32 };
        let slot = source(face);
        let look = builtin(pack, slot / 3, slot % 3);
        let palette = if look == Some(Look::Storybook) {
            SLIP
        } else {
            CLAY
        };
        let start = if face == 0 { 10 } else { 5 };
        for y in 0..16 {
            for x in 0..16 {
                let mark = design[(y.clamp(start, start + 5) - start) as usize]
                    [(x.clamp(5, 10) - 5) as usize];
                let [_, r, g, b] =
                    palette[(mark as char).to_digit(16).unwrap() as usize].to_be_bytes();
                let mut pixel = [r, g, b, 255];
                if look.is_none() {
                    let tint = pack[(slot % 16 * 16 + x, slot / 16 * 16 + y)];
                    for c in 0..3 {
                        let shift = i32::from(tint[c]) - i32::from(pixel[c]);
                        pixel[c] =
                            (i32::from(pixel[c]) + shift * i32::from(tint[3]) / (5 * 255)) as u8;
                    }
                }
                sheet[(i as u32 * 16 + x, y)] = Rgba(pixel);
            }
        }
    }
}

#[cfg(test)]
pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    sheet_with_plants(pack, &variants::row(pack), &canopy::sheet(pack))
}

// A single source pixel can be the only connection between a leaf and
// its stem. Prefer the nearest texel, falling back to another opaque
// texel in the same footprint when that pixel would disappear.
fn fitted(src: &RgbaImage, slot: u32, [width, height]: [u32; 2], x: u32, y: u32) -> Rgba<u8> {
    let sample = |u, v| src[(slot % 16 * 16 + u, slot / 16 * 16 + v)];
    let nearest = sample((x * 16 + 8) / width, (y * 16 + 8) / height);
    if nearest[3] >= 128 {
        return nearest;
    }
    let edge = |n: u32, size: u32| (n * 16 + size / 2) / size;
    for v in edge(y, height)..edge(y + 1, height) {
        for u in edge(x, width)..edge(x + 1, width) {
            let pixel = sample(u, v);
            if pixel[3] >= 128 {
                return pixel;
            }
        }
    }
    nearest
}

pub(crate) fn sheet_with_plants(
    pack: &RgbaImage,
    variants: &RgbaImage,
    canopy: &RgbaImage,
) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    clay(pack, &mut sheet);
    for (n, plant) in CUTOUTS.into_iter().enumerate() {
        let (src, slot) = if let Some(slot) = variants::index(plant, 0) {
            (variants, slot)
        } else if let Some(tile) = canopy::selector(plant, 0) {
            (canopy, canopy::index(tile).unwrap())
        } else {
            (pack, u32::from(plant.launch_id()) * 3)
        };
        let dest = INSIDE + 1 - FIRST + n as u32;
        // World-space UVs end at the soil (y=5). Small blooms and caps
        // sit closer to the lip than the crowns of the saplings.
        let size = match plant {
            Block::Flower => [6, 6],
            Block::BrownMushroom | Block::RedMushroom => [6, 8],
            Block::CrimsonFungus | Block::WarpedFungus => [8, 10],
            _ => [10, 10],
        };
        let [width, height] = size;
        for y in 0..height {
            for x in 0..width {
                let u = x + (16 - width) / 2;
                let v = y + 11 - height;
                if v == 10 && !(6..10).contains(&u) {
                    continue;
                }
                sheet[(dest % 16 * 16 + u, dest / 16 * 16 + v)] = fitted(src, slot, size, x, y);
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clay_and_soil_keep_distinct_values_and_follow_the_edited_brick_face() {
        let mut pack = Look::Classic.terrain();
        let classic = sheet(&pack);
        let story = sheet(&Look::Storybook.terrain());
        for art in [&classic, &story] {
            let value = |x, y| art[(x, y)][0];
            assert!(value(7, 10) > value(7, 13));
            assert!(value(7, 13) > value(7, 15));
            assert!(value(21, 8) > value(22, 8));
            assert!(value(21, 8) > value(54, 10));
        }
        assert_ne!(classic[(7, 10)], story[(7, 10)]);
        let tile = source(1);
        pack[(tile % 16 * 16 + 5, tile / 16 * 16 + 8)] = Rgba([0, 255, 0, 255]);
        let changed = sheet(&pack);
        assert_ne!(changed[(21, 8)], classic[(21, 8)]);
        assert_eq!(changed[(7, 10)], classic[(7, 10)]);
    }

    #[test]
    fn each_potted_cutout_is_distinct_rooted_and_clear_of_the_lip_in_both_looks() {
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(INSIDE + 1 + CUTOUTS.len() as u32), None);
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            let mut seen = std::collections::HashSet::new();
            for plant in CUTOUTS {
                let slot = index(plant_tile(plant)).unwrap();
                let face = image::imageops::crop_imm(&art, slot % 16 * 16, slot / 16 * 16, 16, 16)
                    .to_image();
                assert!((6..10).any(|x| face[(x, 10)][3] >= 128), "{plant:?}");
                assert!((0..16).all(|x| (6..10).contains(&x) || face[(x, 10)][3] == 0));
                assert!(seen.insert(face.into_raw()), "{plant:?}");
            }
        }
    }
}
