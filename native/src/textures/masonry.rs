//! Runtime-only row, derived from the active pack's parent materials.
//! Follow glaze, then skip the three reserved selectors at the bank boundary.
//! Each chip is repeated on all sides except the two capped sandstone blocks.
use super::{Rgba, RgbaImage, Tile, grain};
use rustcraft_voxel::Block;

const FIRST: u32 = 499;
const SOURCES: [u32; 15] = [
    98 * 3,
    3,
    24 * 3,
    24 * 3,
    24 * 3,
    121 * 3,
    112 * 3,
    112 * 3,
    24 * 3 + 1,
    24 * 3 + 2,
    112 * 3,
    3,
    3,
    3,
    57 * 3,
];

pub(crate) fn selector(block: Block, face: u32) -> Option<u32> {
    if let Some(slab) = block.slab() {
        if slab.source == Block::SmoothStone && face == 0 {
            return Some(513);
        }
        return selector(slab.source, face);
    }
    match block.launch_id() {
        136 => Some(512),
        id @ 142..=144 => Some(514 + u32::from(id - 142)),
        130 | 132 if face != 0 => Some(FIRST + 7 + face),
        id @ 128..=135 => Some(FIRST + u32::from(id - 128)),
        _ => None,
    }
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    match tile {
        499..=508 => Some(tile - FIRST),
        512..=516 => Some(tile - 512 + 10),
        _ => None,
    }
}

pub(crate) fn source(tile: u32) -> u32 {
    SOURCES[index(tile).expect("masonry selector") as usize]
}

// Blend the mean stone with a trace of its grain so reused brick and
// sandstone joints don't show through the smoother faces. These are
// opaque materials, even in old packs with missing or cut-out faces.
fn chip(pack: &RgbaImage, tile: u32, x: u32, y: u32) -> [i32; 3] {
    let p = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)].0;
    let [r, g, b, _] = if p[3] == 0 {
        super::pixel(tile / 3, tile % 3, x, y)
    } else {
        p
    };
    [r, g, b].map(i32::from)
}

pub(crate) fn row(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, 16);
    for (i, tile) in SOURCES.into_iter().enumerate() {
        let mut mean = [0; 3];
        for n in 0..256 {
            let rgb = chip(pack, tile, n % 16, n / 16);
            for c in 0..3 {
                mean[c] += rgb[c];
            }
        }
        let mean = mean.map(|v| v / 256);
        for y in 0..16 {
            for x in 0..16 {
                let texel = chip(pack, tile, x, y);
                let grain = (grain(i as u32, x, y) % 9) as i32 - 4;
                if i >= 12 {
                    let [r, g, b] = emerald(i, x, y, texel);
                    out[(i as u32 * 16 + x, y)] = Rgba([r, g, b, 255]);
                    continue;
                }
                let shade = carving(i, x as i32, y as i32) + grain;
                let [r, g, b]: [u8; 3] = std::array::from_fn(|c| {
                    let value = (7 * mean[c] + texel[c]) / 8;
                    let pigment = if i == 6 { [61, -9, -15][c] } else { 0 };
                    (value + pigment + shade).clamp(0, 255) as u8
                });
                out[(i as u32 * 16 + x, y)] = Rgba([r, g, b, 255]);
            }
        }
    }
    out
}

const EMERALD: Tile = Tile {
    colors: &[
        0x14482e, 0x14632b, 0x18923d, 0x08b144, 0x23da5c, 0x55f877, 0xd5ffe6,
    ],
    rows: &[
        b"................",
        b"....6...........",
        b"...53.....63....",
        b"...21....541....",
        b".........20.....",
        b".54....2........",
        b".21...51.....4..",
        b"............531.",
        b"...........220..",
        b"......64...1....",
        b".....553........",
        b"....321......62.",
        b".52.10.....2.1..",
        b".1.......542....",
        b".........21.....",
        b"................",
    ],
};

// A stepped, polished bezel around a broad green table. Carry the
// lightness of a pack's diamond tile without copying its reflections.
fn emerald(index: usize, x: u32, y: u32, texel: [i32; 3]) -> [u8; 3] {
    if index == 14 {
        let green = [
            [2, 101, 56],
            [3, 145, 62],
            [4, 172, 77],
            [6, 193, 88],
            [21, 213, 96],
            [61, 230, 119],
            [118, 253, 158],
            [203, 255, 215],
        ];
        let rim = x.min(y).min(15 - x).min(15 - y) as usize;
        let bevel = if x + y < 15 {
            [2, 5, 4, 1, 5, 6, 4, 4]
        } else {
            [1, 3, 2, 3, 2, 3, 4, 4]
        };
        let facet = match (x, y) {
            (1, 1..=2) | (2, 1) | (5, 5) => 7,
            (1, 5) | (5, 1) | (9, 9) => 5,
            (2, 3..=5) | (3..=5, 2) | (6, 6..=8) | (7, 6) => 6,
            _ => bevel[rim],
        };
        let luma = (texel[0] + 2 * texel[1] + texel[2]) / 4;
        return green[facet].map(|v| (v + (luma - 185) / 6).clamp(0, 255) as u8);
    }
    let deep = index == 13;
    let (u, v) = if deep { (15 - y, x) } else { (x, y) };
    if let Some(gem) = EMERALD.sample(u, v) {
        return gem;
    }
    if deep {
        let host = super::quarry::slate(0, x, y);
        let reference = super::geology::pixel(1, 0, x, y);
        return std::array::from_fn(|c| {
            (i32::from(host[c]) + (texel[c] - i32::from(reference[c])) / 4).clamp(0, 255) as u8
        });
    }
    texel.map(|v| v as u8)
}

fn carving(index: usize, x: i32, y: i32) -> i32 {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let rim = u.min(v);
    let lit = x.min(y) < (15 - x).min(15 - y);
    match index {
        // A continuous square reveal surrounds a recessed panel. Light
        // the inside bevel from the opposite side of the outer rim.
        0 => match rim {
            0 => -24,
            1 if lit => 32,
            1 => -12,
            2 => 9,
            3 => -26,
            4 if lit => -14,
            4 => 26,
            5 if lit => 23,
            5 => -8,
            _ => 0,
        },
        1 => match rim {
            0 => -23,
            1 if lit => 44,
            _ => 23,
        },
        // Narrow joints and broad dressed panels, then the polished face.
        2 => match (u, v) {
            (_, 0) | (0, _) => -30,
            (_, 1) if y == 1 => 35,
            (1, _) if x == 1 => 21,
            (_, 2) => -12,
            _ => 9,
        },
        3 => 16,
        // Sun over two angular dunes carved between the lintels.
        4 => match (u, y) {
            (_, 0 | 3 | 12 | 15) => -47,
            (_, 1 | 13) => 44,
            (6..=7, 5..=6) | (5, 6) => -74,
            (2..=7, _) if y == 7 + (u - 4).abs() => -81,
            _ if (1..=6).contains(&u) && y == 8 + (u - 4).abs() => -44,
            _ => 8,
        },
        // Broken bond. End stone has broad blocks, Nether bricks narrow courses.
        5..=7 => {
            let height = if index == 5 { 8 } else { 4 };
            let row = y / height;
            let edge = (x + 4 * row) % 8;
            let cut = (grain(43, ((x + 4 * row) % 16 / 8) as u32, row as u32) % 21) as i32 - 10;
            if index == 7 {
                let fissure = [4, 5, 5, 6, 6, 7, 7, 6, 6, 7, 8, 8, 9, 9, 8, 8][y as usize];
                if x == fissure || (6..=11).contains(&x) && x + y == 14 {
                    return -42;
                }
                if x == fissure + 1 {
                    return 13;
                }
                // The dark parent needs a narrower light range than the
                // red and cream bricks or every joint reads as a crack.
                return match (edge, y % height) {
                    (0, _) | (_, 0) => -23,
                    (_, 1) | (1, _) => cut + 13,
                    _ => cut - 3,
                };
            }
            match (edge, y % height) {
                (0, _) | (_, 0) => -54,
                (_, 1) | (1, _) => cut + 29,
                (_, v) if v == height - 1 => cut - 9,
                _ => cut + 4,
            }
        }
        // Carve a horned mask into a recessed lozenge. Mirror the eyes
        // across the central ridge. Keep the jaw visible at slot size.
        10 => match (u, y) {
            (0, _) | (_, 0 | 15) => -38,
            (1, _) | (_, 1 | 14) if lit => 38,
            (1, _) | (_, 1 | 14) => -18,
            (3, 3..=5) | (4, 4..=5) | (5..=7, 4) => 31,
            (3..=6, 7..=8) | (7, 9) | (5, 11..=12) | (7, 11..=12) => -55,
            (3..=7, 6..=9) | (4..=7, 5 | 10..=12) => 19,
            (4..=7, 13) => -34,
            _ => -13,
        },
        // Each smooth stone half has a continuous bevel, including the
        // joint at y=8 when two slabs share the same cell.
        11 => match (x, y % 8) {
            (15, _) | (_, 7) => -38,
            (0, _) | (_, 0) => 29,
            (_, 6) => -12,
            _ => 5,
        },
        // Sandstone cap and underside, following the two independent pack slots.
        _ => {
            if rim == 0 {
                -13
            } else {
                9
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{terrain, textures::Look};

    fn tile_pixels(image: &RgbaImage, n: u32) -> Vec<Rgba<u8>> {
        (0..256).map(|i| image[(n * 16 + i % 16, i / 16)]).collect()
    }

    #[test]
    fn masonry_and_slab_selectors_skip_the_reserved_boundary() {
        let mut used = std::collections::BTreeSet::new();
        for &block in Block::ALL {
            for face in 0..3 {
                let tile = terrain::tile_index(terrain::face_tile(block, face));
                let source_block = block
                    .slab()
                    .map_or(terrain::masonry_surface(block), |s| s.source);
                if matches!(source_block.launch_id(), 128..=136 | 142..=144) {
                    assert!(index(tile).is_some());
                    assert_eq!(terrain::source_tile(block, face), source(tile));
                    assert!(source(tile) < 384);
                    used.insert(tile);
                } else {
                    assert_eq!(index(tile), None);
                }
            }
        }
        assert_eq!(used, (499..=508).chain(512..=516).collect());
        for reserved in [480, 498, 509, 510, 511, 517, u32::MAX] {
            assert_eq!(index(reserved), None);
        }
    }

    #[test]
    fn from_classic_and_one_slot_pack_edits() {
        for look in Look::ALL {
            let mut pack = look.terrain();
            let baseline = row(&pack);
            let mut chips = std::collections::HashSet::new();
            for n in (0..8).chain(10..15) {
                assert!(chips.insert(tile_pixels(&baseline, n)));
            }
            for tile in SOURCES {
                let old = pack.clone();
                for color in [[0, 255, 180, 255], [0, 0, 0, 0]] {
                    for i in 0..256 {
                        pack[(tile % 16 * 16 + i % 16, tile / 16 * 16 + i / 16)] = Rgba(color);
                    }
                    let output = row(&pack);
                    assert_eq!(output.dimensions(), (256, 16));
                    for n in 0..SOURCES.len() as u32 {
                        let chip = tile_pixels(&output, n);
                        assert!(chip.iter().all(|p| p[3] == 255));
                        if SOURCES[n as usize] != tile {
                            assert_eq!(chip, tile_pixels(&baseline, n));
                        } else if color[3] != 0 {
                            assert_ne!(chip, tile_pixels(&baseline, n));
                        } else {
                            assert_eq!(chip, tile_pixels(&row(&super::super::original()), n));
                        }
                    }
                }
                pack = old;
            }
        }
    }
}
