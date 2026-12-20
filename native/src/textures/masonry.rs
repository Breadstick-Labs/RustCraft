//! Runtime-only row, derived from the active pack's parent materials.
//! Follow glaze, then skip the three reserved selectors at the bank boundary.
//! Each chip is repeated on all sides except the two capped sandstone blocks.
use super::{Rgba, RgbaImage, grain};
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
                    let [r, g, b] = emerald(i, x as i32, y as i32, texel, grain);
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

// Use the pack's stone as the host for both grades. A dark banded
// grain separates deep deposits even in bright or near-black packs.
// The storage cube borrows only the local brightness of polished diamond.
fn emerald(index: usize, x: i32, y: i32, texel: [i32; 3], grain: i32) -> [u8; 3] {
    let green = [
        [4, 75, 40],
        [4, 124, 54],
        [8, 158, 70],
        [15, 191, 77],
        [31, 211, 94],
        [81, 237, 127],
        [154, 255, 175],
        [224, 255, 234],
    ];
    let luma = (texel[0] + 2 * texel[1] + texel[2]) / 4;
    if index == 14 {
        let rim = x.min(y).min(15 - x).min(15 - y);
        let bevel = if x + y < 15 {
            [2, 5, 4, 2, 3, 6, 4, 5]
        } else {
            [1, 2, 3, 4, 1, 2, 3, 4]
        };
        let facet = if x == y && matches!(x, 1 | 5) {
            7
        } else {
            bevel[rim as usize]
        };
        return green[facet].map(|v| (v + (luma - 160) / 6 + grain).clamp(0, 255) as u8);
    }
    let deep = index == 13;
    let (u, v) = if deep { (15 - y, x) } else { (x, y) };
    for (left, top, size) in [
        (2, 1, 2),
        (10, 2, 3),
        (6, 5, 2),
        (1, 8, 3),
        (12, 9, 2),
        (7, 11, 3),
    ] {
        let (a, b) = (u - left, v - top);
        if (0..size).contains(&a) && (0..size).contains(&b) {
            let facet = if size == 2 {
                [6, 3, 2, 0][(b * 2 + a) as usize]
            } else {
                [3, 7, 2, 5, 4, 1, 1, 2, 0][(b * 3 + a) as usize]
            };
            return green[facet].map(|v| v as u8);
        }
    }
    let shade = if deep {
        let course = (x + (y / 4) * 3) % 8;
        let edge = match (course, y % 4) {
            (0, _) | (_, 3) => -19,
            (1, _) | (_, 0) => 12,
            _ => -2,
        };
        24 + luma / 3 + edge
    } else {
        53 + 3 * luma / 5
    } + grain;
    let cast = if deep { [0, 1, 7] } else { [1, 0, -1] };
    cast.map(|c| (shade + c).clamp(0, 255) as u8)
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
    fn from_both_looks_and_one_slot_pack_edits() {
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
