//! Fungal gardens occupy two rows after the mangrove tiles. A pack
//! replaces a face via its parent material, independently of other faces.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, Tile, grain};
use rustcraft_voxel::Block;

pub(super) const FIRST: u32 = 688;
pub(super) fn selector(b: Block, face: u32) -> u32 {
    let slot = if b.launch_id() == 157 {
        u32::from(b.variant()) * 3 + face
    } else if b.nether_vine() != 0 && b.vine_age().is_none() {
        if b.nether_vine() < 0 { 23 } else { 24 }
    } else {
        16 + u32::from(b.variant())
    };
    FIRST + slot
}

pub(super) fn source(tile: u32) -> u32 {
    let offset = tile - FIRST;
    match offset {
        0..=11 => 87 * 3 + offset % 3,
        12..=14 => 89 * 3 + offset % 3,
        16 => 40 * 3,
        17 => 39 * 3,
        18..=20 => 31 * 3,
        _ => 106 * 3,
    }
}

fn shade(rgb: [u8; 3], light: i32) -> [u8; 3] {
    rgb.map(|c| (i32::from(c) + light).clamp(0, 255) as u8)
}

fn ground(slot: u32, x: u32, y: u32) -> [u8; 3] {
    let kind = slot / 3;
    let face = slot % 3;
    let n = grain(slot + 812, x, y);
    let cell = grain(slot + 203, x / 2, y / 2);
    let coarse = match cell % 9 {
        0 => -21,
        1 | 2 => -10,
        3 | 4 => 13,
        _ => 0,
    };
    let mottled = coarse + (n % 33) as i32 - 16;
    if kind == 4 {
        // Irregular luminous pockets sit inside the fruiting body.
        // Turn the pattern on each face to avoid a repeating stripe.
        const LOBES: [&[u8; 16]; 16] = [
            b"3211233210123322",
            b"2100222210134433",
            b"1122322100123432",
            b"0234432211333321",
            b"1234431212232201",
            b"1233320123321002",
            b"2122210234421023",
            b"3210122234321134",
            b"4321011223211233",
            b"3320232210122221",
            b"2211344320233210",
            b"0102343322343321",
            b"1222332211233211",
            b"2331221010222112",
            b"3442122112121133",
            b"3321023322100234",
        ];
        let (u, v) = match face {
            1 => (15 - y, x),
            2 => (15 - x, 15 - y),
            _ => (x, y),
        };
        let lamp = match LOBES[v as usize][u as usize] {
            b'0' => [174, 60, 16],
            b'1' => [224, 100, 27],
            b'2' => [254, 151, 64],
            b'3' => [255, 198, 105],
            _ => [255, 235, 158],
        };
        return shade(lamp, mottled / 2);
    }
    let warped = !kind.is_multiple_of(2);
    if kind < 2 {
        // Use the same rock as the material below. Ragged tongues
        // break up the cap, with different roots in each forest.
        let roots = if warped {
            [4, 6, 4, 3, 3, 4, 5, 7, 4, 4, 3, 4, 3, 5, 5, 3]
        } else {
            [3, 4, 5, 4, 3, 6, 5, 3, 3, 4, 4, 6, 4, 5, 3, 4]
        };
        if face == 2 || face == 0 && y >= roots[x as usize] {
            let [r, g, b, _] = super::geology::pixel(87, face, x, y);
            return [r, g, b];
        }
        let fiber = match (warped, cell % 8, n % 5) {
            (true, 0 | 1, 0..=2) => [74, 119, 96],
            (true, 2, 1..=4) => [17, 149, 138],
            (true, 5 | 6, _) => [34, 109, 105],
            (true, _, _) => [13, 125, 116],
            (false, 0 | 1, 0..=2) => [137, 67, 65],
            (false, 2..=4, _) => [169, 18, 24],
            (false, 5, _) => [104, 28, 35],
            _ => [138, 20, 26],
        };
        let hanging = if face == 0 { -(y as i32 * 7) } else { 0 };
        return shade(fiber, hanging + mottled / 2);
    }

    // Cluster the spores and pick out one lit edge per nodule.
    let highlight = x.is_multiple_of(2) && y.is_multiple_of(2) && cell % 5 < 2;
    let wart = match (warped, highlight) {
        (false, true) => [171, 30, 29],
        (false, false) => [104, 5, 9],
        (true, true) => [24, 160, 164],
        (true, false) => [18, 115, 116],
    };
    shade(wart, mottled)
}

/// Match the centerline on both sides of a block boundary. Branches
/// alternate between the two edges and taper on the final segment.
fn tendril(slot: u32, x: u32, y: u32) -> Option<[u8; 3]> {
    let up = slot == 22 || slot == 24;
    let tip = slot < 23;
    let v = if up { 15 - y } else { y };
    if tip && v > if up { 13 } else { 10 } {
        return None;
    }
    let bend = [0, 0, 1, 1, 2, 2, 1, 0, -1, -2, -2, -1, -1, 0, 0, 0][v as usize];
    let d = x as i32 - 7 - bend;
    let side = if !(5..11).contains(&v) { 1 } else { -1 };
    // The growing end of a hanging vine is a compact crimson bud.
    // Reserve the orange spurs for the mature body.
    let shoot = (up || !tip)
        && match v {
            1 | 4 | 8 | 9 | 11 | 12 => (2..=4).contains(&(side * d)),
            0 | 3 | 7 => (4..=5).contains(&(side * d)),
            _ => false,
        };
    let n = grain(489 + slot, x, y);
    let mut rgb = if shoot {
        if up {
            [29, 166, 156]
        } else if d.abs() >= 4 {
            [246, 124, 66]
        } else {
            [205, 47, 32]
        }
    } else if tip && v >= 9 && !up {
        if !(0..=1).contains(&d) {
            return None;
        }
        [108, 10, 15]
    } else if (-1..=2).contains(&d)
        || (up && (-2..=3).contains(&d))
        || (!up && tip && d == -2 && v < 7)
    {
        match (up, d) {
            (true, 0 | 1) => [32, 175, 148],
            (true, -1 | 2) => [18, 145, 137],
            (true, _) => [6, 106, 108],
            (false, 0 | 1) => [157, 12, 17],
            _ => [96, 4, 9],
        }
    } else {
        return None;
    };
    if tip && up && v > 11 && d.abs() > 0 {
        return None;
    }
    if n.is_multiple_of(9) && !up && d == 1 {
        rgb = [224, 77, 34]
    }
    Some(shade(rgb, (n % 26) as i32 - 12))
}

fn pigment(slot: u32, x: u32, y: u32) -> Option<[u8; 3]> {
    match slot {
        0..=14 => Some(ground(slot, x, y)),
        16 => CRIMSON.sample(x, y),
        17 => WARPED.sample(x, y),
        18 => ROOTS.sample(x, y),
        19 => WARPED_ROOTS.sample(x, y),
        20 => SPROUTS.sample(x, y),
        _ => tendril(slot, x, y),
    }
}
pub(super) fn draw(pack: &RgbaImage, row: &mut RgbaImage) {
    for slot in (0..15).chain(16..25) {
        let tile = source(FIRST + slot);
        let (id, face) = (tile / 3, tile % 3);
        let look = super::is_original_face(pack, id, face);
        for x in 0..16 {
            for y in 0..16 {
                let Some([r, g, b]) = pigment(slot, x, y) else {
                    continue;
                };
                let rgba = [r, g, b, 255];
                let pixel = match look {
                    true => Rgba(rgba),
                    false => {
                        let base = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                        // Retain the generated cutout when a paint pack
                        // supplies a very different silhouette.
                        let mut out = Rgba(rgba);
                        if base[3] != 0 || slot < 16 {
                            for i in 0..3 {
                                out[i] = ((2 * u16::from(base[i]) + u16::from(rgba[i])) / 3) as u8;
                            }
                            out[3] = base[3];
                        }
                        out
                    }
                };
                row[(slot % 16 * 16 + x, 64 + slot / 16 * 16 + y)] = pixel;
            }
        }
    }
}

const CRIMSON: Tile = Tile {
    colors: &[
        0x4d0e17, 0x88101b, 0xb91420, 0xdc351e, 0xf8772a, 0xffb468, 0x45202c, 0x784043, 0xb15b3b,
    ],
    rows: &[
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b".....335..43....",
        b".....043.320....",
        b"....1.13230.3...",
        b"....321431230...",
        b".....023323.....",
        b".....3210221....",
        b"....230678.23...",
        b"....0..67...1...",
        b".......78.......",
        b".......67.......",
        b".......67.......",
    ],
};
const WARPED: Tile = Tile {
    colors: &[
        0x004646, 0x036f6b, 0x059488, 0x20b6a6, 0xfb5b14, 0xff9744, 0x391936, 0x592647, 0x823448,
    ],
    rows: &[
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"....23....32....",
        b"....3423.253....",
        b"....12432341....",
        b".....232223.....",
        b"....32254221....",
        b"....11067001....",
        b".......78.......",
        b".......67.......",
        b".......67.......",
    ],
};
const ROOTS: Tile = Tile {
    colors: &[0x420926, 0x680b27, 0x8b092c, 0xa50e2e, 0xc8172a, 0xe53225],
    rows: &[
        b"................",
        b"................",
        b".....3...2......",
        b"..2..23..21..3..",
        b"..12..3.12..23..",
        b"...3.33.240.3...",
        b"4..214.34..31..2",
        b"22..14.23..4..23",
        b".43..4132.24.32.",
        b"..43.324.243.3..",
        b"...41434.23.31.4",
        b"..12.243.22.32.3",
        b"23.442.2.243.143",
        b"14332.23.214.231",
        b"..12.11..3.3..20",
        b"..0..10...01..1.",
    ],
};
const WARPED_ROOTS: Tile = Tile {
    colors: &[0x014744, 0x00635e, 0x047b6c, 0x009a7d, 0x12b397, 0x4ec0a1],
    rows: &[
        b"................",
        b"................",
        b"......34...3....",
        b"...23..43..43...",
        b"..343..24.34.3..",
        b"..142.323.22.34.",
        b"3..34.14..3.342.",
        b"24..13.43.4..2.4",
        b"143.24.32.4.2.43",
        b".242.313.232.34.",
        b"..32.434.11..23.",
        b"32.4.214.3.23.2.",
        b"..231.13.2.34.03",
        b"...34.23.4.32.13",
        b"...24..3.2..1.2.",
        b"...12..1.1..0.1.",
    ],
};
const SPROUTS: Tile = Tile {
    colors: &[0x004644, 0x026660, 0x007b76, 0x0c9184, 0x1aac8c, 0x57d1a7],
    rows: &[
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"................",
        b"....3....3......",
        b"....23..34..3...",
        b".42.23..42.34...",
        b"..31.22.3..21.4.",
        b"..23.13.2.32.32.",
        b"...1..1.1.2..1..",
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{terrain, textures::canopy};

    #[test]
    fn vines_have_connected_shoots_and_continuous_stems() {
        use std::collections::BTreeSet;
        for slot in 21..=24 {
            let mut pixels: BTreeSet<_> = (0i32..16)
                .flat_map(|u| (0i32..16).map(move |v| (u, v)))
                .filter(|&(u, v)| tendril(slot, u as u32, v as u32).is_some())
                .collect();
            let start = if slot % 2 == 0 { 15 } else { 0 };
            assert!(pixels.contains(&(7, start)));
            assert_eq!(pixels.contains(&(7, 15 - start)), slot >= 23);
            let mut search = vec![(7, start)];
            while let Some((u, v)) = search.pop() {
                if pixels.remove(&(u, v)) {
                    for x in u - 1..=u + 1 {
                        for y in v - 1..=v + 1 {
                            search.push((x, y))
                        }
                    }
                }
            }
            assert!(pixels.is_empty(), "detached pixels in {slot} {pixels:?}");
        }
    }

    #[test]
    fn growing_tips_stay_distinct_from_fully_developed_vines() {
        let oranges = |slot| {
            (0..16).any(|x| {
                (0..16).any(|y| tendril(slot, x, y).is_some_and(|[r, g, _]| r > 220 && g > 100))
            })
        };
        assert!(!oranges(21));
        assert!(oranges(23));
        for (tip, body, edge) in [(21, 23, 0), (22, 24, 15)] {
            for x in 6..=9 {
                assert!(tendril(tip, x, edge).is_some());
                assert!(tendril(body, x, 15 - edge).is_some());
            }
        }
    }

    #[test]
    fn one_sheet_supplies_all_tips_segments_and_caps_without_painting_the_holes() {
        for look in Look::ALL {
            let mut pack = look.terrain();
            let sheet = canopy::sheet(&pack);
            let mut tiles = std::collections::BTreeSet::new();
            for &block in Block::ALL
                .iter()
                .filter(|b| matches!(b.launch_id(), 157 | 158))
            {
                for face in 0..3 {
                    let tile = terrain::tile_index(terrain::face_tile(block, face));
                    let i = canopy::index(tile).unwrap();
                    assert_eq!(tile, selector(block, face));
                    assert_eq!(source(tile), terrain::source_tile(block, face));
                    tiles.insert(tile);
                    let count = (0..256)
                        .filter(|p| sheet[(i % 16 * 16 + p % 16, i / 16 * 16 + p / 16)][3] >= 128)
                        .count();
                    if block.launch_id() == 157 {
                        assert_eq!(count, 256)
                    } else {
                        assert!((12..192).contains(&count));
                    }
                }
            }
            assert_eq!(tiles.len(), 24);
            // A translucent custom glowstone top changes one slot, without
            // recoloring the corresponding side or filling neighboring vines.
            let block = Block::Shroomlight;
            let top = selector(block, 1);
            let parent = source(top);
            pack[(parent % 16 * 16, parent / 16 * 16)] = Rgba([114, 88, 31, 100]);
            let custom = canopy::sheet(&pack);
            for tile in tiles {
                let i = canopy::index(tile).unwrap();
                let at = (i % 16 * 16, i / 16 * 16);
                if tile == top {
                    assert_eq!(custom[at][3], 100);
                } else {
                    assert_eq!(sheet[at], custom[at]);
                }
            }
        }
    }
}
