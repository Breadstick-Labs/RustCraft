//! Quarry finishes use the current pack's stone, sand and Nether grain.
//! The generated faces are runtime attachments to the original terrain PNG.
use super::{Rgba, RgbaImage, Tile, grain};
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
    for (i, &(rock, parent, pigment)) in ROCKS.iter().enumerate() {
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
                    let color = finish(rock, pigment, face, fx as i32, fy as i32);
                    // Carry color shifts from a custom pack without coloring a
                    // whole seam with discarded RGB from a transparent texel.
                    let [r, g, b]: [u8; 3] = std::array::from_fn(|c| {
                        let shift =
                            (i32::from(chip[c]) - i32::from(default[c])) * i32::from(chip[3]) / 255;
                        (color[c] + shift / 4).clamp(0, 255) as u8
                    });
                    sheet[(tile % 16 * 16 + x, tile / 16 * 16 + y)] = Rgba([r, g, b, 255]);
                }
            }
        }
    }
    sheet
}

fn bevel(x: i32, y: i32, n: i32) -> i32 {
    if x == 0 || y == 0 {
        19
    } else if x == n - 1 || y == n - 1 {
        -33
    } else if x == 1 || y == 1 {
        6
    } else {
        0
    }
}

fn courses(x: i32, y: i32, h: i32) -> i32 {
    let x = (x + y / h * 4) % 8;
    let y = y % h;
    if y == h - 1 || x == 7 {
        -34
    } else if x == 0 || y == 0 {
        14
    } else if x == 6 || y == h - 2 {
        -8
    } else {
        0
    }
}

// Oxide veins and small pockets of gold are painted over the same
// rock used for the unbroken face. Keep the ends of seams inside a tile.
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

fn finish(rock: Block, pigment: [u8; 3], face: u32, x: i32, y: i32) -> [i32; 3] {
    // Keep the original quarry grain even when another family is registered
    // ahead of the quarry palette.
    let seed = 1635 + (rock as u32 - Granite as u32);
    let noise = |a: i32, b: i32| (grain(seed, a as u32, b as u32) % 31) as i32 - 15;
    let fine = noise(x, y);
    let coarse = noise(x / 2, y / 2);
    let layer = noise(x / 4, y / 2);
    let mut base = pigment.map(i32::from);
    let depth = x.min(y).min(15 - x).min(15 - y);
    let ring = |n: i32| {
        if depth == n {
            -29
        } else if depth == n + 1 {
            18
        } else {
            0
        }
    };
    let crack = matches!(
        rock,
        CrackedDeepslateBricks | CrackedDeepslateTiles | CrackedPolishedBlackstoneBricks
    ) && ((x - (3 + (y + 2) / 3 + y % 2)).abs() < 1
        || (x > 6 && x < 13 && y == 11 - x / 3));
    let shade = match rock {
        Granite | Diorite | Andesite => {
            let quartz = fine >= 12 || (fine > 5 && coarse > 10);
            let dark = fine < -10;
            let inclusion = if quartz {
                42
            } else if dark {
                -47
            } else {
                0
            };
            let vein = if rock == Andesite {
                layer + fine / 2 + inclusion / 3
            } else {
                coarse + fine + inclusion
            };
            if rock == Granite && quartz {
                base[1] += 18;
                base[2] += 28;
            }
            vein
        }
        PolishedGranite | PolishedDiorite | PolishedAndesite => {
            bevel(x, y, 16) + fine / 2 + coarse / 2 + if fine == 14 { 24 } else { 0 }
        }
        QuartzBlock => layer / 4 + fine / 5 + if depth == 0 { -9 } else { 0 },
        SmoothQuartz => layer / 7 + fine / 8,
        CalcitePillar if face == 1 => ring(2) + coarse / 2 + if depth == 0 { 12 } else { 0 },
        QuartzPillar | PolishedBasalt if face == 1 => ring(1) + ring(4) + fine / 3,
        QuartzPillar | CalcitePillar => {
            let flute = [-23, 6, 13, -5][x as usize % 4];
            fine / 3
                + if rock == CalcitePillar {
                    2 * flute
                } else {
                    flute
                }
        }
        ChiseledQuartzBlock => {
            let (u, v) = (x % 8, y % 8);
            let key = matches!(
                (u, v),
                (1, 1..=6) | (2..=6, 6) | (6, 2..=5) | (3..=5, 2) | (3, 3..=4) | (4, 4)
            );
            fine / 4
                + if key {
                    -20
                } else if u == 0 || v == 7 {
                    11
                } else {
                    0
                }
        }
        NetherQuartzOre | GildedBlackstone => {
            let (u, v) = match face {
                1 => (15 - y, x),
                2 => (15 - x, 15 - y),
                _ => (x, y),
            };
            let inlay = if rock == GildedBlackstone {
                &GILDING
            } else {
                &QUARTZ
            };
            if let Some(color) = inlay.sample(u as u32, v as u32) {
                return color.map(i32::from);
            }
            if rock == GildedBlackstone {
                return finish(Blackstone, self::pigment(Blackstone), face, x, y);
            }
            let [r, g, b, _] = super::geology::pixel(87, face, x as u32, y as u32);
            return [r, g, b].map(i32::from);
        }

        RedSand => fine / 2 + coarse / 2 + layer / 3,
        SmoothRedSandstone => coarse / 2 + fine / 2,
        RedSandstone | ChiseledRedSandstone | CutRedSandstone if face == 1 => fine / 2 + coarse / 3,
        RedSandstone => {
            let bed = if y < 3 {
                bevel(x, y, 16)
            } else {
                courses(x, (y + 1) % 16, 4) / 2
            };
            fine / 2 + layer + bed
        }
        CutRedSandstone => bevel(x, y, 16) + fine / 2,
        ChiseledRedSandstone => {
            let sun = (2 * x - 15).abs() + (2 * y - 15).abs();
            fine / 2
                + bevel(x, y, 16)
                + if matches!(sun, 4 | 12) {
                    -28
                } else if sun == 10 {
                    15
                } else {
                    0
                }
        }
        Deepslate => return slate(face, x as u32, y as u32).map(i32::from),

        CobbledDeepslate => {
            coarse
                + fine
                + if noise((x + y / 2) / 3, y / 3) < -7 {
                    -15
                } else {
                    6
                }
        }
        Blackstone => coarse + fine / 2 + if layer < -8 { -13 } else { 6 },
        PolishedDeepslate => {
            let band = [-14, 13, 3, -5][y as usize % 4];
            bevel(x, y, 16) + fine / 2 + if depth == 0 { 0 } else { band + layer / 2 }
        }
        PolishedBlackstone => fine / 2 + coarse / 2 + layer / 3 + bevel(x, y, 16) / 2,
        QuartzBricks
        | DeepslateBricks
        | CrackedDeepslateBricks
        | TuffBricks
        | PolishedCalciteBricks
        | PolishedBlackstoneBricks
        | CrackedPolishedBlackstoneBricks => {
            let bond = courses(x, y, 8);
            if rock == QuartzBricks {
                fine / 5 + bond / 2
            } else {
                fine / 2 + coarse / 2 + bond
            }
        }
        DeepslateTiles | CrackedDeepslateTiles => courses(x, y, 4) + layer / 2 + fine / 3,
        ChiseledDeepslate | ChiseledPolishedBlackstone => {
            let slit = if rock == ChiseledDeepslate {
                y == 7 && (4..=11).contains(&x)
            } else {
                (6..=9).contains(&y) && matches!(x, 5 | 10)
            };
            bevel(x, y, 16) + ring(2) + fine / 3 + if slit { -38 } else { 0 }
        }
        Tuff => fine + coarse + layer,
        PolishedTuff => fine / 3 + layer / 2 + bevel(x, y, 16) / 3,
        ChiseledTuff | ChiseledTuffBricks if face != 0 => {
            let diamond = (2 * x - 15).abs() + (2 * y - 15).abs();
            ring(1)
                + if rock == ChiseledTuff && diamond % 8 == 2 {
                    -23
                } else {
                    coarse / 2
                }
        }
        ChiseledTuff | ChiseledTuffBricks => {
            let cut = if !(3..=12).contains(&y) {
                if x % 3 == 1 { -22 } else { 13 }
            } else if rock == ChiseledTuff {
                ring(4) + ring(6)
            } else {
                courses(x, y, 8)
            };
            cut + fine / 2
        }
        Calcite => coarse / 2 + noise((x + y) / 4, y / 3) + fine / 2,
        PolishedCalcite => ring(1) + coarse / 3 + fine / 3,
        Basalt if face == 1 => coarse + fine + if depth == 1 { -13 } else { 0 },
        Basalt | PolishedBasalt => {
            let stria = noise(x / 2, 1) + noise(x, y / 5);
            if rock == Basalt {
                stria + fine
            } else {
                stria / 2 + fine / 3 + if x % 4 == 0 { -15 } else { 0 }
            }
        }
        SmoothBasalt => noise((2 * x + y) / 4, y / 4) + coarse / 2 + fine / 3,
        _ => unreachable!(),
    };
    base.map(|v| v + shade - if crack { 26 } else { 0 })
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
