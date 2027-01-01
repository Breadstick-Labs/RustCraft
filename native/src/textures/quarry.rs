//! Quarry finishes use the current pack's stone, sand and Nether grain.
//! The generated faces are runtime attachments to the original terrain PNG.
use super::{Rgba, RgbaImage, Tile, stonework::Cut};
use rustcraft_voxel::Block::{self, *};

pub(crate) const HEIGHT: u32 = 9 * 16;
const FIRST: u32 = 720;
const ROCKS: &[(Block, u32, [u8; 3])] = &[
    (Granite, 1, [153, 106, 87]),
    (Diorite, 1, [188, 188, 186]),
    (Andesite, 1, [135, 136, 136]),
    (PolishedGranite, 1, [157, 108, 89]),
    (PolishedDiorite, 1, [201, 201, 202]),
    (PolishedAndesite, 1, [131, 135, 134]),
    (QuartzBlock, 1, [235, 229, 221]),
    (ChiseledQuartzBlock, 1, [231, 225, 217]),
    (QuartzPillar, 1, [235, 228, 222]),
    (QuartzBricks, 1, [231, 226, 218]),
    (SmoothQuartz, 1, [237, 231, 225]),
    (NetherQuartzOre, 87, [112, 43, 40]),
    (RedSand, 12, [194, 102, 35]),
    (RedSandstone, 24, [184, 96, 30]),
    (ChiseledRedSandstone, 24, [185, 97, 31]),
    (CutRedSandstone, 24, [189, 101, 34]),
    (SmoothRedSandstone, 12, [195, 108, 40]),
    (Deepslate, 1, [76, 76, 82]),
    (CobbledDeepslate, 4, [74, 74, 79]),
    (PolishedDeepslate, 1, [77, 77, 80]),
    (DeepslateBricks, 1, [72, 72, 75]),
    (DeepslateTiles, 1, [57, 57, 60]),
    (CrackedDeepslateBricks, 1, [67, 67, 72]),
    (CrackedDeepslateTiles, 1, [53, 53, 57]),
    (ChiseledDeepslate, 1, [62, 62, 67]),
    (Tuff, 1, [111, 116, 106]),
    (PolishedTuff, 1, [100, 109, 103]),
    (TuffBricks, 1, [101, 108, 100]),
    (ChiseledTuff, 1, [88, 96, 86]),
    (ChiseledTuffBricks, 1, [105, 111, 102]),
    (Calcite, 1, [218, 218, 216]),
    (CalcitePillar, 1, [224, 224, 220]),
    (PolishedCalcite, 1, [228, 228, 226]),
    (PolishedCalciteBricks, 1, [218, 219, 220]),
    (Basalt, 87, [74, 73, 80]),
    (PolishedBasalt, 87, [87, 86, 94]),
    (SmoothBasalt, 87, [82, 81, 88]),
    (Blackstone, 87, [46, 39, 49]),
    (GildedBlackstone, 87, [53, 41, 53]),
    (PolishedBlackstone, 87, [55, 49, 62]),
    (PolishedBlackstoneBricks, 87, [51, 45, 56]),
    (CrackedPolishedBlackstoneBricks, 87, [45, 39, 50]),
    (ChiseledPolishedBlackstone, 87, [57, 50, 63]),
];

// Resolve the whole block registry once, including wet forms and turns.
fn rock(block: Block) -> usize {
    static TABLE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let indices = TABLE.get_or_init(|| {
        Block::ALL
            .iter()
            .map(|b| {
                b.quarry_source().map_or(u8::MAX, |s| {
                    ROCKS.iter().position(|r| r.0 == s).expect("quarry face") as u8
                })
            })
            .collect()
    });
    usize::from(indices[block as usize])
}

pub(crate) fn pigment(block: Block) -> [u8; 3] {
    ROCKS[rock(block)].2
}

pub(crate) fn source(block: Block, face: u32) -> u32 {
    ROCKS[rock(block)].1 * 3 + face
}

pub(crate) fn selector(block: Block, face: u32) -> u32 {
    FIRST + 3 * rock(block) as u32 + face
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    let i = tile.checked_sub(FIRST)?;
    (i < ROCKS.len() as u32 * 3).then_some(i)
}

// Side grain runs lengthwise. The third tile turns the side through 90°.
// A top face projects XZ, while a vertical face projects XY or ZY.
pub(crate) fn pillar_face(len: usize, normal: usize) -> u32 {
    if normal == len {
        1
    } else if len == 1 || (len == 2 && normal == 1) {
        0
    } else {
        2
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for (i, &(rock, parent, _)) in ROCKS.iter().enumerate() {
        for face in 0..3 {
            let source = parent * 3 + face;
            let tile = 3 * i as u32 + face;
            for y in 0..16 {
                for x in 0..16 {
                    let (fx, fy) = if rock.stone_pillar().is_some() && face == 2 {
                        (y, x)
                    } else {
                        (x, y)
                    };
                    let chip = pack[(source % 16 * 16 + fx, source / 16 * 16 + fy)].0;
                    let default = super::pixel(parent, face, fx, fy);
                    let color = finish(rock, face, fx, fy);
                    // Carry color shifts from a custom pack without coloring a
                    // whole seam with discarded RGB from a transparent texel.
                    let [r, g, b]: [u8; 3] = std::array::from_fn(|c| {
                        let shift =
                            (i32::from(chip[c]) - i32::from(default[c])) * i32::from(chip[3]) / 255;
                        (i32::from(color[c]) + shift / 4).clamp(0, 255) as u8
                    });
                    sheet[(tile % 16 * 16 + x, tile / 16 * 16 + y)] = Rgba([r, g, b, 255]);
                }
            }
        }
    }
    sheet
}

// The same bedding planes continue through the deep ore deposits.

const SLATE: Tile = Tile {
    colors: &[
        0x242529, 0x303034, 0x3b3b40, 0x45454b, 0x4e4e53, 0x5a595b, 0x62615f,
    ],
    rows: &[
        b"2331104333432322",
        b"1245544322111243",
        b"5543442331103423",
        b"3223211124554332",
        b"0111144355333210",
        b"4533265432122544",
        b"2221433221012334",
        b"3411221545553212",
        b"4533121654332203",
        b"3210113322220432",
        b"0323455421113355",
        b"5444332456543332",
        b"2211120322221433",
        b"3455531211034544",
        b"5344421324443233",
        b"3211035455341223",
    ],
};

const QUARTZ: Tile = Tile {
    colors: &[0x7e4f45, 0xa36955, 0xb68b77, 0xd7b9a3, 0xe8d9c8, 0xfcf1da],
    rows: &[
        b"................",
        b".........4......",
        b"...32...53......",
        b"..54...32.......",
        b".42..........5..",
        b".1..........43..",
        b".......4...531..",
        b"......43..231...",
        b".....33...1.....",
        b"....32..........",
        b"....1...4.....4.",
        b".......53....32.",
        b".....321....53..",
        b".53..11.....2...",
        b".1..............",
        b"................",
    ],
};

const GILDING: Tile = Tile {
    colors: &[0x412733, 0x65341c, 0x995128, 0xbd7b20, 0xf5b643, 0xffe679],
    rows: &[
        b"................",
        b"......43........",
        b".....21.........",
        b"...4............",
        b"..32.......24...",
        b".21.......231...",
        b"..........2.....",
        b"........21......",
        b"........1.......",
        b"....54..........",
        b"...321.......54.",
        b"..2.........21..",
        b"..1....43..11...",
        b"......21...2....",
        b"................",
        b"................",
    ],
};

// Split bedding planes on the sides and a shifted cross section on the end.
// A horizontal pillar's turned side is transposed by sheet().
pub(super) fn slate(face: u32, x: u32, y: u32) -> [u8; 3] {
    if face == 1 {
        SLATE.solid((y + 6) % 16, (x + 3) % 16)
    } else {
        SLATE.solid(x, y)
    }
}

fn finish(rock: Block, face: u32, x: u32, y: u32) -> [u8; 3] {
    let cut = match rock {
        NetherQuartzOre | GildedBlackstone => {
            let (u, v) = match face {
                1 => (15 - y, x),
                2 => (15 - x, 15 - y),
                _ => (x, y),
            };
            let gold = rock == GildedBlackstone;
            let inlay = if gold { &GILDING } else { &QUARTZ };
            if let Some(color) = inlay.sample(u, v) {
                return color;
            }
            if gold {
                return Cut::Blackstone.pixel(x, y);
            }
            let [r, g, b, _] = super::geology::pixel(87, face, x, y);
            return [r, g, b];
        }
        Deepslate => return slate(face, x, y),
        // End grain projects along the pillar axis. Chiseled blocks
        // instead have a dedicated cap above and below the side frieze.
        QuartzPillar if face == 1 => Cut::QuartzEnd,
        CalcitePillar if face == 1 => Cut::CalciteEnd,
        Basalt if face == 1 => Cut::BasaltEnd,
        PolishedBasalt if face == 1 => Cut::PolishedBasaltEnd,
        ChiseledQuartzBlock if face != 0 => Cut::QuartzKey,
        RedSandstone | ChiseledRedSandstone | CutRedSandstone if face != 0 => Cut::RedCap,
        ChiseledTuff if face != 0 => Cut::TuffEnd,
        ChiseledTuffBricks if face != 0 => Cut::TuffBrickEnd,
        Granite => Cut::Granite,
        Diorite => Cut::Diorite,
        Andesite => Cut::Andesite,
        PolishedGranite => Cut::PolishedGranite,
        PolishedDiorite => Cut::PolishedDiorite,
        PolishedAndesite => Cut::PolishedAndesite,
        QuartzBlock => Cut::QuartzBlock,
        SmoothQuartz => Cut::SmoothQuartz,
        QuartzPillar => Cut::QuartzPillar,
        ChiseledQuartzBlock => Cut::ChiseledQuartzBlock,
        QuartzBricks => Cut::QuartzBricks,
        RedSand => Cut::RedSand,
        RedSandstone => Cut::RedSandstone,
        ChiseledRedSandstone => Cut::ChiseledRedSandstone,
        CutRedSandstone => Cut::DressedRedSandstone,
        SmoothRedSandstone => Cut::SmoothRedSandstone,
        CobbledDeepslate => Cut::CobbledDeepslate,
        PolishedDeepslate => Cut::PolishedDeepslate,
        DeepslateBricks => Cut::DeepslateBricks,
        DeepslateTiles => Cut::DeepslateTiles,
        CrackedDeepslateBricks => Cut::CrackedDeepslateBricks,
        CrackedDeepslateTiles => Cut::CrackedDeepslateTiles,
        ChiseledDeepslate => Cut::ChiseledDeepslate,
        Tuff => Cut::Tuff,
        PolishedTuff => Cut::PolishedTuff,
        TuffBricks => Cut::TuffBricks,
        ChiseledTuff => Cut::ChiseledTuff,
        ChiseledTuffBricks => Cut::ChiseledTuffBricks,
        Calcite => Cut::Calcite,
        CalcitePillar => Cut::CalcitePillar,
        PolishedCalcite => Cut::PolishedCalcite,
        PolishedCalciteBricks => Cut::PolishedCalciteBricks,
        Basalt => Cut::Basalt,
        PolishedBasalt => Cut::PolishedBasalt,
        SmoothBasalt => Cut::SmoothBasalt,
        Blackstone => Cut::Blackstone,
        PolishedBlackstone => Cut::PolishedBlackstone,
        PolishedBlackstoneBricks => Cut::PolishedBlackstoneBricks,
        CrackedPolishedBlackstoneBricks => Cut::CrackedPolishedBlackstoneBricks,
        ChiseledPolishedBlackstone => Cut::ChiseledPolishedBlackstone,
        _ => unreachable!(),
    };
    cut.pixel(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        terrain::{face_index, face_tile, tile_index},
        textures::Look,
    };
    use std::collections::HashSet;

    #[test]
    fn every_pose_keeps_its_parent_in_the_reserved_bank() {
        let mut used = HashSet::new();
        for &b in Block::ALL {
            for f in 0..3 {
                let tile = tile_index(face_tile(b, f));
                if let Some(rock) = b.infested_host().unwrap_or(b).quarry_source() {
                    assert_eq!(tile, selector(rock, f), "{b:?}");
                    assert!(index(tile).is_some());
                    used.insert(tile);
                } else {
                    assert!(index(tile).is_none(), "{b:?}");
                }
            }
            if let Some((base, len)) = b.stone_pillar() {
                for normal in 0..3 {
                    for sign in [false, true] {
                        let f = face_index(b, normal, sign);
                        let end =
                            f == 1 || (f == 2 && matches!(base.launch_id(), 4224 | 4225 | 4228));
                        assert_eq!(end, len == normal);
                        let expected = if base.is_quarry() {
                            selector(base, f)
                        } else {
                            tile_index(face_tile(base, f))
                        };
                        assert_eq!(tile_index(face_tile(b, f)), expected, "{b:?} face {f}");
                    }
                }
            }
        }
        assert_eq!(used, (720..=848).collect());
    }

    #[test]
    fn stone_faces_survive_missing_sources_and_respond_to_repairs() {
        let classic = Look::Classic.terrain();
        let original = sheet(&classic);
        let painted = sheet(&crate::textures::repainted());
        let mut blank = RgbaImage::new(256, 384);
        for p in blank.pixels_mut() {
            *p = Rgba([209, 30, 227, 0]);
        }
        assert_eq!(original, sheet(&blank));
        for pack in [&original, &painted] {
            let mut faces = HashSet::new();
            for (i, &(rock, _, _)) in ROCKS.iter().enumerate() {
                let mut changed = false;
                for face in 0..3 {
                    let t = i as u32 * 3 + face;
                    let mut pixels = Vec::new();
                    for j in 0..256 {
                        let p = (t % 16 * 16 + j % 16, t / 16 * 16 + j / 16);
                        let pixel = pack[p].0;
                        assert_eq!(pixel[3], 255);
                        pixels.push(pixel);
                        changed |= painted[p] != original[p];
                    }
                    assert!(pixels.iter().any(|q| q != &pixels[0]), "{rock:?} {face}");
                    if face == 0 {
                        assert!(faces.insert(pixels), "{rock:?}");
                    }
                }
                assert!(changed, "{rock:?}");
            }
        }
    }
}
