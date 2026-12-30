//! Bark, growth rings and peeled faces travel together through the world,
//! held models and the icon baker. The editable PNG stays 256 × 384.
use super::{Rgba, RgbaImage, variants};
use rustcraft_voxel::{Block, wood};

const FIRST: u32 = 528;
pub(crate) const HEIGHT: u32 = 96;

// Eight tiles per species. Two sets of side / top / bottom plus the
// transposed side of each for beams. A Z beam's top already runs along
// the grain in XZ world coordinates, so it uses the upright side.
pub(crate) fn selector(block: Block, face: u32) -> Option<u32> {
    if block.launch_id() == 204 {
        return None;
    }
    let axis = block.timber_axis()?;
    let id = block.launch_id();
    let species = u32::from(block.variant());
    if id == 17 && species < 3 && axis == 1 {
        return None; // preserve the pack and the original variant row
    }
    let peeled = u32::from(matches!(id, 151 | 153));
    let offset = match face {
        0 if axis != 1 => 6 + peeled,
        1 | 2 if matches!(id, 17 | 151) => peeled * 3 + face,
        _ => peeled * 3,
    };
    Some(FIRST + species * 8 + offset)
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..FIRST + HEIGHT)
        .contains(&tile)
        .then(|| tile - FIRST)
}

pub(crate) fn source(tile: u32) -> u32 {
    let slot = (tile - FIRST) % 8;
    17 * 3 + if slot < 6 { slot % 3 } else { 0 }
}

type Rgb = [u8; 3];

// Bark, heartwood and boards. The outer sapwood catches more light
// than the end grain. Keep chroma in the shadows on the two dark oaks.
pub(super) const WOOD: [[Rgb; 3]; 12] = [
    [[108, 84, 49], [185, 152, 91], [164, 131, 79]],
    [[57, 37, 18], [123, 95, 53], [120, 87, 50]],
    [[218, 216, 207], [201, 182, 123], [193, 175, 122]],
    [[83, 66, 24], [178, 132, 87], [175, 123, 85]],
    [[102, 95, 87], [181, 94, 57], [171, 91, 49]],
    [[56, 42, 24], [75, 55, 32], [74, 47, 22]],
    [[86, 69, 42], [122, 54, 48], [121, 54, 49]],
    [[48, 29, 39], [202, 140, 143], [231, 183, 178]],
    [[83, 72, 70], [241, 237, 235], [240, 231, 229]],
    [[74, 56, 38], [160, 147, 135], [160, 148, 137]],
    [[72, 25, 41], [136, 56, 89], [107, 52, 76]],
    [[65, 37, 75], [55, 148, 144], [46, 111, 105]],
];

pub(crate) fn boards(species: usize) -> [u8; 3] {
    WOOD[species][2]
}

pub(crate) fn pigment(block: Block) -> [f32; 3] {
    let part = match block.launch_id() {
        5 => 2,
        151 | 153 => 1,
        _ => 0,
    };
    WOOD[usize::from(block.variant())][part].map(|c| f32::from(c) / 255.)
}

// One column per entry in wood::ALL. Rows are bark, end, peeled
// surface, peeled end, and sawn timber. Bamboo follows the same order.
fn grain(species: u32, row: u32, x: u32, y: u32) -> Rgb {
    const COLUMNS: u32 = wood::ALL.len() as u32;
    static ART: super::Sheet = super::Sheet::new(
        include_bytes!("../../assets/classic/timber.png"),
        COLUMNS,
        5,
    );
    ART.opaque(species + row * COLUMNS, x, y)
}

pub(super) fn plank(species: u32, x: u32, y: u32) -> Rgb {
    grain(species, 4, x, y)
}

pub(super) fn log(species: u32, slot: u32, x: u32, y: u32) -> Rgb {
    debug_assert!(slot < 6);
    let row = 2 * (slot / 3) + u32::from(!slot.is_multiple_of(3));
    grain(species, row, x, y)
}

// Use the free selector range between copper and the apiary. Append the
// physical tiles to the second atlas bank without shifting any legacy UVs.
// Oak keeps its three pack slots and bamboo is cut in joinery. The
// weathered slab and sign faces follow the eleven derived plank sets.
const BOARDS: u32 = 1576;
const PETRIFIED: u32 = 33;
pub(super) const BOARD_TOP: u32 = super::finishes::END;
const SIGNS: u32 = PETRIFIED + 3;
const COUNT: u32 = SIGNS + wood::ALL.len() as u32;
pub(super) const END: u32 = BOARD_TOP + COUNT.div_ceil(16) * 16;

pub(crate) fn writing_tile(species: u8) -> u32 {
    crate::terrain::pack_tile(BOARDS + SIGNS + u32::from(species))
}

// Two courses per board. A light wash keeps black lettering legible on
// dark grain. Reserve the sharper contrast for the unlettered rim.
pub(crate) fn sanded(species: u32, x: u32, y: u32) -> Rgb {
    let base = plank(species, x, y);
    let core = log(species, 3, x, y);
    let edge = match (x, y % 8) {
        (0 | 15, _) => -10,
        (_, 0) => 11,
        (_, 7) => -8,
        _ => 0,
    };
    std::array::from_fn(|i| {
        let stock = (3 * i32::from(base[i]) + i32::from(core[i])) / 4;
        let wash = match species {
            2 | 7 | 8 | 12 => 30,
            1 | 5 | 6 | 10 => 95,
            _ => 68,
        };
        ((stock * (255 - wash) + 255 * wash) / 255 + edge).clamp(0, 255) as u8
    })
}

pub(crate) fn board_index(tile: u32) -> Option<u32> {
    tile.checked_sub(BOARDS).filter(|&i| i < COUNT)
}

pub(crate) fn board_selector(block: Block, face: u32) -> Option<u32> {
    let start = match block.launch_id() {
        4153 => PETRIFIED,
        5 if matches!(block.variant(), 1..=11) => 3 * (u32::from(block.variant()) - 1),
        _ => return None,
    };
    Some(BOARDS + start + face.min(2))
}

fn fossil(x: u32, y: u32) -> Rgb {
    let [r, g, b] = plank(0, x, y);
    let grey = (u16::from(r) + 2 * u16::from(g) + u16::from(b)) / 4;
    let seam = match (x, y) {
        (2..=6, 2) | (5..=9, 9) | (12..=14, 13) => 14,
        (0..=2, 5) | (8..=11, 13) | (4..=7, 10) => -21,
        _ => 0,
    };
    [r, g, b].map(|v| ((2 * i32::from(v) + i32::from(grey)) / 3 + seam - 5).clamp(0, 255) as u8)
}

pub(crate) fn board_sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(super::WIDTH, END - BOARD_TOP);
    for face in 0..3 {
        let classic = super::is_original_face(pack, 5, face);
        let tile = 15 + face;
        for i in 0..=11 {
            let slot = 3 * i + face;
            let species = if slot >= PETRIFIED { 0 } else { i + 1 };
            let tint = variants::tint_for(wood::ALL[species as usize].planks);
            for y in 0..16 {
                for x in 0..16 {
                    let color = if classic {
                        let [r, g, b] = if species == 0 {
                            fossil(x, y)
                        } else {
                            plank(species, x, y)
                        };
                        Rgba([r, g, b, 255])
                    } else {
                        let raw = pack[(16 * (tile % 16) + x, 16 * (tile / 16) + y)];
                        if species == 0 { raw } else { tint(raw) }
                    };
                    sheet[(16 * (slot % 16) + x, 16 * (slot / 16) + y)] = color;
                }
            }
        }
    }
    for species in 0..wood::ALL.len() as u32 {
        let slot = SIGNS + species;
        for y in 0..16 {
            for x in 0..16 {
                let [r, g, b] = sanded(species, x, y);
                sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba([r, g, b, 255]);
            }
        }
    }
    sheet
}

pub(crate) fn sheet(pack: &RgbaImage, variants: &RgbaImage) -> RgbaImage {
    let looks = [0, 1, 2].map(|face| super::is_original_face(pack, 17, face));
    let mut sheet = RgbaImage::new(super::WIDTH, HEIGHT);
    for (u, v, out) in sheet.enumerate_pixels_mut() {
        let index = u / 16 + v / 16 * 16;
        let species = index / 8;
        let (slot, x, y) = match index % 8 {
            6 => (0, v % 16, u % 16),
            7 => (3, v % 16, u % 16),
            slot => (slot, u % 16, v % 16),
        };
        let face = slot % 3;
        let tile = source(FIRST + index);
        let raw = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
        *out = if slot < 3 && species < 3 {
            if species == 0 {
                raw
            } else {
                variants[((4 + (species - 1) * 3 + face) * 16 + x, y)]
            }
        } else {
            let [r, g, b] = log(species, slot, x, y);
            let base = [r, g, b, 255];
            Rgba(match looks[face as usize] {
                true => base,
                false => {
                    // A custom face supplies its own grain, color and mask.
                    let mix = |a: u8, b: u8| ((u16::from(a) + 2 * u16::from(b)) / 3) as u8;
                    [mix(r, raw[0]), mix(g, raw[1]), mix(b, raw[2]), raw[3]]
                }
            })
        };
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{terrain, textures};
    use std::collections::BTreeSet;

    #[test]
    fn sawn_faces_use_distinct_grain_and_the_gpu_bank_matches_the_baker() {
        let shader = include_str!("../voxel.wgsl");
        // The texture classifier groups boards with the six adjacent iron
        // chain projections. Atlas lookup must still split the two banks.
        let end = BOARDS + COUNT;
        let chain_end = end + 6;
        assert!((end..chain_end).all(|tile| textures::chain::index(tile).is_some()));
        assert!(shader.contains(&format!("in_range(tile, {BOARDS}u, {chain_end}u)")));
        assert!(shader.contains(&format!("tile >= {BOARDS}u && tile < {end}u")));
        assert!(shader.contains(&format!("tile >= {end}u && tile < {chain_end}u")));
        assert!(shader.contains(&format!(
            "{} + i32(slot % 16u) * 16, {} + i32(slot / 16u) * 16",
            super::super::WIDTH,
            BOARD_TOP % super::super::BANK_HEIGHT
        )));
        let pack = textures::original();
        let sheet = board_sheet(&pack);
        let mut faces = BTreeSet::new();
        for (i, species) in wood::ALL.iter().enumerate() {
            let mut cut = Vec::new();
            for x in 0..16 {
                for y in 0..16 {
                    let color = plank(i as u32, x, y);
                    cut.push(color);
                    if (1..=11).contains(&i) {
                        for face in 0..3 {
                            let tile =
                                terrain::tile_index(terrain::face_tile(species.planks, face));
                            let slot = board_index(tile).unwrap();
                            assert_eq!(slot, 3 * (i as u32 - 1) + face);
                            assert_eq!(
                                terrain::tile_index(terrain::source_tile(species.planks, face)),
                                15 + face
                            );
                            let [r, g, b] = color;
                            assert_eq!(
                                sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)],
                                Rgba([r, g, b, 255])
                            );
                        }
                    }
                }
            }
            assert!(faces.insert(cut), "species {i}");
        }
        assert_eq!(board_index(BOARDS - 1), None);
        assert_eq!(board_index(BOARDS + COUNT), None);
    }

    #[test]
    fn packs_override_each_board_face_independently_including_alpha() {
        let mut pack = textures::original();
        let classic = board_sheet(&pack);
        let color = Rgba([15, 180, 97, 128]);
        for face in 0..3 {
            let tile = 15 + face;
            pack[(tile % 16 * 16 + 9, tile / 16 * 16 + 7)] = color;
            let painted = board_sheet(&pack);
            for slot in 0..PETRIFIED + 3 {
                let pos = (slot % 16 * 16 + 9, slot / 16 * 16 + 7);
                let expected = if slot % 3 > face {
                    classic[pos]
                } else if slot >= PETRIFIED {
                    color
                } else {
                    variants::tint_for(wood::ALL[(1 + slot / 3) as usize].planks)(color)
                };
                assert_eq!(painted[pos], expected, "face {face}, slot {slot}");
            }
        }
    }
}
