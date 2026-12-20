//! Saplings use a single alpha mask. Leaves retain three independent
//! faces so a pack may paint a different crown and underside.
use super::{Look, Rgba, RgbaImage, Tile, grain, storybook, variants};
use rustcraft_voxel::Block;

const FIRST: u32 = 624;
const LEAVES: u32 = FIRST + 16;
pub(crate) const HEIGHT: u32 = 96;
pub(crate) fn selector(block: Block, face: u32) -> Option<u32> {
    let species = u32::from(block.variant());
    match (block.launch_id(), species) {
        (6, 6) if block.hanging_propagule().is_some() => {
            Some(FIRST + 7 + u32::from(block.hanging_propagule()?))
        }
        (6, 3..=9) => Some(FIRST + species - 3),
        (154, _) => Some(ROOT + face),
        (155, _) => Some(
            ROOT + match (block.root_axis()?, face) {
                (_, 3) => 3,
                (0 | 2, 0) => 9,
                _ => 3 + face,
            },
        ),
        (156, _) => Some(ROOT + 6 + face),
        (157 | 158, _) => Some(super::nether::selector(block, face)),
        (18, 3..=11) => Some(LEAVES + (species - 3) * 3 + face),
        _ => None,
    }
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..FIRST + HEIGHT)
        .contains(&tile)
        .then(|| tile - FIRST)
}

// Greenery, bloom colors and the three autumn shades. Custom masks use
// the same ramp as oak leaves in the terrain shader.
const COLORS: [[u8; 3]; 9] = [
    [74, 121, 38],
    [99, 131, 53],
    [56, 99, 42],
    [55, 96, 49],
    [244, 161, 196],
    [145, 147, 139],
    [250, 177, 29],
    [222, 89, 13],
    [173, 39, 26],
];

pub(crate) fn pigment(block: Block) -> [f32; 3] {
    let id = usize::from(block.variant());
    let shade = if block == Block::PoplarSapling {
        10
    } else {
        id
    };
    COLORS[shade - 3].map(|c| f32::from(c) / 255.)
}

fn leaf(species: u32, face: u32, x: u32, y: u32) -> [u8; 4] {
    // Leave a few broad gaps between clusters. The diagonal strands of
    // hanging mangrove leaves extend vertically on the sides.
    let (u, v) = ((x + face * 3) % 16, (y + face * 7) % 16);
    let n = grain(species + 41, u, v);
    let (a, b) = if species == 6 && face == 0 {
        (u, v / 4)
    } else {
        ((u + v / 3) % 16 / 2, v / 2)
    };
    let group = grain(if species >= 9 { 9 } else { species }, a, b);
    let gap = if species >= 9 {
        5
    } else if matches!(species, 4 | 6 | 8) {
        7
    } else {
        11
    };
    if group.is_multiple_of(gap) || n.is_multiple_of(9) && !group.is_multiple_of(3) {
        return [0; 4];
    }
    let rgb = match (species, group % 23) {
        (7, 2 | 13) => [101, 132, 42],
        (7, 4 | 15) => [255, 214, 226],
        (8, 6 | 7) => [83, 80, 76],
        (3, 7 | 8) => [128, 153, 43],
        (9, 2 | 6 | 9 | 12 | 17) => [217, 107, 22],
        (10, 4 | 11 | 14 | 18) => [243, 134, 32],
        (11, 5 | 7 | 15 | 19) => [203, 67, 32],
        _ => COLORS[species as usize - 3],
    };
    let light = match group % 7 {
        0 => -45,
        1 | 2 => -25,
        3 => 23,
        _ => 0,
    } + (n % 43) as i32
        - 21;
    let [r, g, b] = rgb.map(|c| (i32::from(c) + light).clamp(0, 255) as u8);
    [r, g, b, 255]
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut row = RgbaImage::new(256, HEIGHT);
    let sprites = [
        &JUNGLE, &ACACIA, &DARK_OAK, &PROPAGULE, &CHERRY, &PALE_OAK, &POPLAR,
    ];
    for id in [6, 18] {
        for face in 0..if id == 6 { 1 } else { 3 } {
            let source = id * 3 + face;
            let built = super::builtin(pack, id, face);
            for m in 3..if id == 6 { 10 } else { 12 } {
                let block = Block::from_item(id as u16, m.into()).unwrap();
                let slot = selector(block, face).unwrap() - FIRST;
                for y in 0..16 {
                    for x in 0..16 {
                        let pixel = if let Some(look) = built {
                            let raw = if id == 6 {
                                let Some([r, g, b]) = sprites[m as usize - 3].sample(x, y) else {
                                    continue;
                                };
                                [r, g, b, 255]
                            } else {
                                leaf(m, face, x, y)
                            };
                            Rgba(match look {
                                Look::Classic => raw,
                                Look::Storybook => storybook::pixel(id, face, x, y, raw),
                            })
                        } else {
                            let raw = pack[(source % 16 * 16 + x, source / 16 * 16 + y)];
                            if id == 6 && raw[0] > raw[1] {
                                raw
                            } else {
                                variants::tint(raw, block)
                            }
                        };
                        row[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = pixel;
                    }
                }
            }
        }
    }
    hanging(pack, &mut row);
    roots(pack, &mut row);
    super::nether::draw(pack, &mut row);
    row
}

// The segmented outline grows down from the attachment. Never stretch
// a one-pixel stem in the youngest state.
fn hanging(pack: &RgbaImage, row: &mut RgbaImage) {
    let built = super::builtin(pack, 6, 0);
    for age in 0..=4 {
        let tip = 3 + age * 3;
        for y in 0..=tip {
            for x in 0_u32..16 {
                let width = if y < 2 || (age >= 3 && (tip - 3..tip).contains(&y)) {
                    2
                } else {
                    1
                };
                if x < 8 - width || x > 7 + width {
                    continue;
                }
                let paint = match (x, y) {
                    (_, 0) => [60, 97, 34],
                    (_, y) if age == 4 && y == tip => [110, 86, 34],
                    (7, y) if age >= 3 && y + 2 >= tip => [227, 200, 88],
                    (_, y) if age >= 3 && y + 2 >= tip => [163, 130, 50],
                    (6 | 9, _) => [80, 140, 57],
                    (7, 1..=2) => [161, 226, 102],
                    (7, _) => [137, 209, 78],
                    _ => [66, 150, 54],
                };
                let mut raw = [paint[0], paint[1], paint[2], 255];
                match built {
                    Some(Look::Storybook) => raw = storybook::pixel(6, 0, x, y, raw),
                    None => {
                        let source = pack[(2 * 16 + x, 16 + y)];
                        let tint = variants::tint(source, Block::MangrovePropagule);
                        if source[3] > 0 {
                            raw = tint.0;
                        }
                    }
                    _ => {}
                }
                row[((7 + age) * 16 + x, y)] = Rgba(raw);
            }
        }
    }
}

const ROOT: u32 = 672;

// Select one pack source per procedural face. The extra muddy tile runs
// the binding roots across the face for horizontal placements.
pub(crate) fn ground_source(tile: u32) -> u32 {
    if tile >= super::nether::FIRST {
        return super::nether::source(tile);
    }
    let offset = tile - ROOT;
    let face = if offset == 9 { 0 } else { offset % 3 };
    if offset < 3 {
        17 * 3 + face
    } else {
        3 * 3 + face
    }
}

fn roots(pack: &RgbaImage, row: &mut RgbaImage) {
    for slot in 0..10 {
        let material = match slot {
            0..=2 => 154,
            3..=5 | 9 => 155,
            _ => 156,
        };
        let tile = ground_source(ROOT + slot);
        let face = tile % 3;
        let built = super::builtin(pack, tile / 3, face);
        for y in 0_u32..16 {
            for x in 0_u32..16 {
                let (u, v) = if slot == 9 { (y, x) } else { (x, y) };
                let n = grain(420 + face, u, v);
                // Roots wind through one another and meet the finer tips
                // at the bottom of the next block.
                let axis = if face == 0 { u } else { (u + v / 3) % 16 };
                let fiber = (axis + (v % 8).abs_diff(4) / 2) % 5;
                let vein = if face == 0 {
                    fiber <= 1 || fiber == 2 && v % 8 < 4 || (u / 3 + v) % 11 < 2
                } else {
                    fiber <= 2 || (v + (u % 6).abs_diff(3)) % 5 <= 1
                };
                let raw = pack[(tile % 16 * 16 + u, tile / 16 * 16 + v)];
                let dither = (n % 21) as i32 - 10;
                let mut rgb = match material {
                    154 if !vein => continue,
                    154 if fiber == 0 => [62, 47, 29],
                    154 => [92, 71, 41],
                    155 if vein => [70, 54, 38],
                    155 => [55, 48, 43],
                    _ => [63, 58, 60],
                };
                if material == 156 || !vein {
                    let d = match grain(801 + face, u / 3, v / 2) % 7 {
                        0 => -14,
                        1 => 10,
                        _ => 0,
                    };
                    rgb = rgb.map(|c| c + d);
                }
                let [r, g, b] = rgb.map(|c| (c + dither).clamp(0, 255) as u8);
                let shade = [r, g, b, 255];
                row[(slot * 16 + x, 48 + y)] = match built {
                    Some(Look::Classic) => Rgba(shade),
                    Some(Look::Storybook) => Rgba(storybook::pixel(tile / 3, face, u, v, shade)),
                    None => {
                        let mut mixed = raw;
                        for i in 0..3 {
                            mixed[i] = ((u16::from(raw[i]) * 2 + u16::from(shade[i])) / 3) as u8;
                        }
                        mixed
                    }
                };
            }
        }
    }
}

const JUNGLE: Tile = Tile {
    colors: &[
        0x3c2816, 0x674824, 0x86582b, 0x144020, 0x1c5625, 0x397326, 0x589436, 0x81b940,
    ],
    rows: &[
        b".........7......",
        b".......765.6....",
        b"......665455....",
        b"....75.4435.7...",
        b"....566503.66...",
        b"..7..4500154....",
        b"..56.341057.....",
        b"..453.6106.765..",
        b"....3422156334..",
        b".....6011375....",
        b".....34104......",
        b"....45.21..65...",
        b"...53..10344....",
        b".......113......",
        b".......02.......",
        b".......00.......",
    ],
};

const ACACIA: Tile = Tile {
    colors: &[
        0x4d3521, 0x884920, 0xba6525, 0x585920, 0x767c1a, 0x989a20, 0xb2b836, 0xd4cc50,
    ],
    rows: &[
        b"................",
        b".........7.67...",
        b"......76.756576.",
        b"...765675564545.",
        b"..5654645413344.",
        b"....3453311...3.",
        b".......112......",
        b".....6512..7....",
        b"...756521.66576.",
        b"..6554241565645.",
        b"..344301134433..",
        b"....3..12.......",
        b".......21.......",
        b".......01.......",
        b".......01.......",
        b"......001.......",
    ],
};

const DARK_OAK: Tile = Tile {
    colors: &[
        0x251816, 0x4c2f1b, 0x68432b, 0x0c3313, 0x144915, 0x225d19, 0x3a812b, 0x73a336,
    ],
    rows: &[
        b"..........76....",
        b".......765664...",
        b".....76565643...",
        b"....6564554336..",
        b"...65454535134..",
        b"....43534102.3..",
        b".....3.101......",
        b"....76..112..7..",
        b"...5657601165656",
        b"..65456513453543",
        b"..435441105343..",
        b"....3.0112.3....",
        b".......102......",
        b".......011......",
        b".......001......",
        b"......01000.....",
    ],
};

const PROPAGULE: Tile = Tile {
    colors: &[
        0x3c4623, 0x665627, 0xb7b14c, 0x276035, 0x45954d, 0x64c45d, 0x86df74, 0xb5ee8d,
    ],
    rows: &[
        b"...........7....",
        b".....76...76....",
        b".....665.65.....",
        b"......6546.67...",
        b"........5465....",
        b"......54543.....",
        b"........53......",
        b"........64......",
        b"........65......",
        b"........65......",
        b"........75......",
        b"........64......",
        b"........54......",
        b"........22......",
        b"........21......",
        b"........10......",
    ],
};

const CHERRY: Tile = Tile {
    colors: &[
        0x1e1222, 0x412234, 0x58324a, 0xa63f69, 0xcf7290, 0xf494b7, 0xffbdd2, 0xffe2eb,
    ],
    rows: &[
        b"............7...",
        b"....7...76765...",
        b"....665767643...",
        b"....476456514...",
        b".....3453432..7.",
        b"...7..40212.765.",
        b"..6667..1103656.",
        b"...64565020443..",
        b"....4432112..3..",
        b"......4010......",
        b".......120.765..",
        b"........22656...",
        b"........10345...",
        b"........01......",
        b"........02......",
        b".......001......",
    ],
};

const PALE_OAK: Tile = Tile {
    colors: &[
        0x392d33, 0x65504e, 0x927b6c, 0x4d4e4d, 0x6b716c, 0x898e84, 0xb0aba1, 0xd4d1ba,
    ],
    rows: &[
        b"........6.......",
        b".....6..75..7...",
        b".....76.55465...",
        b"....7646505446..",
        b"....6553513445..",
        b"....53.3012..4..",
        b"....4..101.65...",
        b"......60116676..",
        b".....655015345..",
        b"....6543124..3..",
        b"....54.021......",
        b"....3..20..6....",
        b".......10354....",
        b".......124.3....",
        b".......01.......",
        b"......001.......",
    ],
};

const POPLAR: Tile = Tile {
    colors: &[
        0x321f17, 0x65412c, 0x815737, 0x943001, 0xc74604, 0xe5650a, 0xff971c, 0xffcc47,
    ],
    rows: &[
        b"........7.......",
        b"......7665......",
        b"....7.6545......",
        b"....666543.7....",
        b"....54350566....",
        b".....3311554....",
        b".....76.103.....",
        b"....565512.65...",
        b"....455020564...",
        b"....33.11443....",
        b".......02.......",
        b"...65..11..66...",
        b"....43502154....",
        b"......3100......",
        b".......11.......",
        b".......01.......",
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_species_has_a_distinct_crown_and_honors_custom_alpha() {
        for look in Look::ALL {
            let mut pack = look.terrain();
            let built = sheet(&pack);
            let mut silhouettes = std::collections::HashSet::new();
            let mut colors = std::collections::HashSet::new();
            for (id, max) in [(6, 9), (18, 11)] {
                for m in 3..=max {
                    let block = Block::from_item(id, m).unwrap();
                    let tile = crate::terrain::tile_index(crate::terrain::face_tile(block, 0));
                    let i = index(tile).unwrap();
                    assert_eq!(Some(tile), selector(block.placed(), 0));
                    let art: Vec<_> = (0..256)
                        .map(|p| built[(i % 16 * 16 + p % 16, i / 16 * 16 + p / 16)])
                        .collect();
                    let mask: Vec<_> = art.iter().map(|c| c[3] != 0).collect();
                    assert!(mask.contains(&false) && mask.contains(&true));
                    if id == 6 {
                        assert!(silhouettes.insert(mask));
                    }
                    assert!(colors.insert(art));
                }
            }
            for (id, face) in [(6u32, 0), (18, 1)] {
                let source = id * 3 + face;
                let sample = Rgba([36, 133, 98, 87]);
                pack[(source % 16 * 16, source / 16 * 16)] = sample;
                let changed = sheet(&pack);
                for m in 3..=if id == 6 { 9 } else { 11 } {
                    let block = Block::from_item(id as u16, m).unwrap();
                    let i = selector(block, face).unwrap() - FIRST;
                    assert_eq!(
                        changed[(i % 16 * 16, i / 16 * 16)],
                        variants::tint(sample, block)
                    );
                }
            }
        }
    }
}
