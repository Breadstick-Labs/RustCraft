//! Saplings use a single alpha mask. Leaves retain three independent
//! faces so a pack may paint a different crown and underside.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, variants};
use rustcraft_voxel::Block;

const FIRST: u32 = 624;
// Ten saplings use the legacy row and slots 0..6. Five hanging
// stages follow. Eleven non-oak crowns need three separate faces each.
const LEAVES: u32 = ROOT - 11 * 3;
const _: () = assert!(LEAVES >= FIRST + 12);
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
        (18, 1..=11) => Some(LEAVES + (species - 1) * 3 + face),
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

// The first row holds young trees, common vines and fine hanging roots.
// The second carries the twelve leaf sprays. Exposed and buried roots,
// soft earth, two carpets and hanging moss share the third row.
// The last row holds five propagule stages and the azalea faces.
fn art(slot: u32, x: u32, y: u32) -> [u8; 4] {
    static ART: super::Sheet =
        super::Sheet::new(include_bytes!("../../assets/classic/canopy.png"), 12, 4);
    ART.pixel(slot, x, y)
}

pub(super) fn sprout(species: u32, x: u32, y: u32) -> Option<[u8; 3]> {
    let [r, g, b, a] = art(species, x, y);
    (a != 0).then_some([r, g, b])
}

pub(super) fn floor(i: u32, x: u32, y: u32) -> Option<u32> {
    let slot = match i {
        7 | 8 => 33 + i - 7,
        11 | 12 => 35,
        13..=19 => 41 + i - 13,
        20 => 11,
        _ => unreachable!(),
    };
    // A continuing strand meets the next tile with the same stem
    // positions as at the ceiling, before narrowing to a free end.
    let v = if i == 12 && y >= 8 { 15 - y } else { y };
    let [r, g, b, a] = art(slot, x, v);
    (a != 0).then_some(u32::from_be_bytes([0, r, g, b]))
}

pub(super) fn leaf(species: u32, face: u32, x: u32, y: u32) -> [u8; 4] {
    let (u, v) = match face {
        1 => (15 - y, (x + 7) % 16),
        2 => ((x + 5) % 16, (y + 10) % 16),
        _ => (x, y),
    };
    art(12 + species, u, v)
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut row = RgbaImage::new(256, HEIGHT);

    for id in [6, 18] {
        for face in 0..if id == 6 { 1 } else { 3 } {
            let source = id * 3 + face;
            let built = super::is_original_face(pack, id, face);
            let species = if id == 6 { 3..10 } else { 1..12 };
            for m in species {
                let block = Block::from_item(id as u16, m.into()).unwrap();
                let slot = selector(block, face).unwrap() - FIRST;
                for y in 0..16 {
                    for x in 0..16 {
                        let pixel = if built {
                            let raw = if id == 6 {
                                art(m, x, y)
                            } else {
                                leaf(m, face, x, y)
                            };
                            Rgba(raw)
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
    let built = super::is_original_face(pack, 6, 0);
    for age in 0..=4 {
        for y in 0..16 {
            for x in 0..16 {
                let mut raw = art(36 + age, x, y);
                if raw[3] == 0 {
                    continue;
                }

                if !built {
                    let source = pack[(2 * 16 + x, 16 + y)];
                    let tint = variants::tint(source, Block::MangrovePropagule);
                    if source[3] > 0 {
                        raw = tint.0;
                    }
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
        let tile = ground_source(ROOT + slot);
        let face = tile % 3;
        let built = super::is_original_face(pack, tile / 3, face);
        for y in 0_u32..16 {
            for x in 0_u32..16 {
                let (u, v) = if slot == 9 { (y, x) } else { (x, y) };
                let cut = if slot == 9 { 3 } else { slot };
                let shade = art(24 + cut, u, v);
                if shade[3] == 0 {
                    continue;
                }
                let raw = pack[(tile % 16 * 16 + u, tile / 16 * 16 + v)];

                row[(slot * 16 + x, 48 + y)] = match built {
                    true => Rgba(shade),
                    false => {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shoots_reach_their_support_and_propagules_grow_downward() {
        for (slot, support) in (0..10).map(|s| (s, 15)).chain((36..41).map(|s| (s, 0))) {
            let mut pixels = std::collections::HashSet::new();
            for y in 0..16 {
                for x in 0..16 {
                    if art(slot, x, y)[3] == 255 {
                        pixels.insert((x as i32, y as i32));
                    }
                }
            }
            assert!(
                pixels.contains(&(7, support)) || pixels.contains(&(8, support)),
                "slot {slot}"
            );
            if slot >= 36 {
                assert_eq!(
                    pixels.iter().map(|&(_, y)| y).max(),
                    Some((3 + (slot - 36) * 3) as i32)
                );
            }
            let mut ends: Vec<_> = (0..16).map(|x| (x, support)).collect();
            while let Some((x, y)) = ends.pop() {
                if pixels.remove(&(x, y)) {
                    ends.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
                }
            }
            assert!(pixels.is_empty(), "slot {slot} detached {pixels:?}");
        }
    }

    #[test]
    fn each_species_has_a_distinct_crown_and_honors_custom_alpha() {
        for look in Look::ALL {
            let mut pack = look.terrain();
            let built = sheet(&pack);
            let mut silhouettes = std::collections::HashSet::new();
            let mut colors = std::collections::HashSet::new();
            for (id, max) in [(6, 9), (18, 11)] {
                for m in (if id == 6 { 3 } else { 1 })..=max {
                    let block = Block::from_item(id, m).unwrap();
                    let tile = crate::terrain::tile_index(crate::terrain::face_tile(block, 0));
                    let i = index(tile).unwrap();
                    assert_eq!(Some(tile), selector(block.placed(), 0));
                    let art: Vec<_> = (0..256)
                        .map(|p| built[(i % 16 * 16 + p % 16, i / 16 * 16 + p / 16)])
                        .collect();
                    let mask: Vec<_> = art.iter().map(|c| c[3] != 0).collect();
                    assert!(mask.contains(&false) && mask.contains(&true));
                    assert!(silhouettes.insert(mask), "{block:?}");
                    assert!(colors.insert(art));
                }
            }
            for (id, face) in [(6u32, 0), (18, 1)] {
                let source = id * 3 + face;
                let sample = Rgba([36, 133, 98, 87]);
                pack[(source % 16 * 16, source / 16 * 16)] = sample;
                let changed = sheet(&pack);
                for m in (if id == 6 { 3 } else { 1 })..=if id == 6 { 9 } else { 11 } {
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
