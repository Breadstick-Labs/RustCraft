//! Fungal gardens occupy two rows after the mangrove tiles. A pack
//! replaces a face via its parent material, independently of other faces.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, Sheet};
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

// The two kinds of nylium grow directly over the current rock.
// Three larger fruiting bodies share their pattern across rotated
// faces. The remaining nine tiles are transparent plants and vines.
static FUNGI: Sheet = Sheet::new(include_bytes!("../../assets/classic/fungi.png"), 4, 4);

fn pigment(slot: u32, x: u32, y: u32) -> Option<[u8; 3]> {
    let face = slot % 3;
    match slot {
        0..=5 => {
            if face != 2
                && let Some(fiber) = FUNGI.cutout(slot / 3 * 2 + face, x, y)
            {
                return Some(fiber);
            }
            let [r, g, b, _] = super::geology::pixel(87, face, x, y);
            Some([r, g, b])
        }
        6..=14 => {
            let (u, v) = match face {
                1 => (15 - y, (x + 6) % 16),
                2 => ((x + 5) % 16, (y + 9) % 16),
                _ => (x, y),
            };
            Some(FUNGI.opaque(4 + (slot - 6) / 3, u, v))
        }
        16..=24 => FUNGI.cutout(7 + slot - 16, x, y),
        _ => None,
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
                .filter(|&(u, v)| pigment(slot, u as u32, v as u32).is_some())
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
                (0..16).any(|y| pigment(slot, x, y).is_some_and(|[r, g, _]| r > 220 && g > 100))
            })
        };
        assert!(!oranges(21));
        assert!(oranges(23));
        for (tip, body, edge) in [(21, 23, 0), (22, 24, 15)] {
            for x in 6..=9 {
                assert!(pigment(tip, x, edge).is_some());
                assert!(pigment(body, x, 15 - edge).is_some());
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
