//! Original metalwork and open lattice. Wax seals a face without changing its
//! pattern. Only oxidation and a live lightning pulse change its pigment.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, Tile, is_original_face};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 1480;
pub(crate) const HEIGHT: u32 = COUNT.div_ceil(16) * 16 + 16;
const COUNT: u32 = 96;
type Rgb = [u8; 3];

// Four neighboring tiles per finish in the order bare, exposed,
// weathered and oxidized. A second set of four follows on each row.
// The pressed sheets, cuts, relief, rods, lattice and doors share a
// palette with the smaller sprites and fittings.
static ART: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/copper.png"), 8, 8);

pub(crate) fn patina(age: usize) -> [Rgb; 6] {
    const ALLOYS: [[u32; 6]; 4] = [
        [0x692f2d, 0x974834, 0xb35941, 0xd37250, 0xe48762, 0xffc18f],
        [0x554037, 0x815748, 0x986954, 0xb37f65, 0xc18e72, 0xd9b18d],
        [0x254e41, 0x38664c, 0x507e5d, 0x659b79, 0x72a782, 0x9dc69f],
        [0x195054, 0x266e64, 0x338678, 0x44a28e, 0x52b19b, 0x81d0b1],
    ];
    ALLOYS[age].map(|ink| {
        let [_, r, g, b] = ink.to_be_bytes();
        [r, g, b]
    })
}

pub(crate) fn selector(block: Block, face: u32) -> u32 {
    let age = u32::from(block.variant() % 4);
    FIRST
        + match block.launch_id() {
            218 => u32::from(block.variant()),
            222 => 3,
            228 | 229 => panel_slot(block, face, age),
            226 => 32 + 4 * u32::from(face != 0) + age,
            227 => 40 + 4 * u32::from(face != 0) + age,
            219 => 4 + age,
            220 if block.variant() >= 8 => 12 + age,
            220 | 224 | 225 => 8 + age,
            221 if block.rod_powered() => 28 + u32::from(face != 0),
            221 => 16 + 4 * face.min(2) + age,
            223 => match face {
                0 => 30,
                1 => 31,
                _ => 16,
            },
            _ => unreachable!(),
        }
}
pub(crate) const fn index(tile: u32) -> Option<u32> {
    if tile >= FIRST && tile < FIRST + COUNT {
        Some(tile - FIRST)
    } else {
        None
    }
}

/// A custom pack can influence the grain without flattening a motif.
/// All inputs are from the original 256 × 384 PNG.
pub(crate) fn source(tile: u32) -> u32 {
    match index(tile).unwrap() {
        0 => 3,
        1 => 4 * 3,
        2 => 15 * 3,
        3 => 89 * 3,
        4..=7 => 42 * 3 + 1,
        8..=11 => 98 * 3,
        12..=15 => 45 * 3,
        20..=23 | 29 => 42 * 3 + 1,
        30 => 50 * 3,
        31 => 50 * 3 + 1,
        32..=35 => 101 * 3,
        36..=39 => 101 * 3 + 2,
        44..=47 | 64..=87 => 42 * 3 + 1,
        88..=95 => 42 * 3 + 2,
        _ => 42 * 3,
    }
}

pub(crate) fn pigment(b: Block) -> Rgb {
    match b {
        Block::CopperOre => [143, 126, 111],
        Block::DeepslateCopperOre => [91, 85, 86],
        Block::RawCopperBlock => [172, 99, 59],
        Block::HoneycombBlock => [217, 134, 30],
        _ if b.launch_id() == 223 => [85, 216, 138],
        _ if b.rod_powered() => [154, 197, 213],
        _ => patina(usize::from(b.variant() % 4))[3],
    }
}

// Broken copper veins, with flecks of green along the fracture. The same
// outcrop carries across both rocks. Gaps expose the host underneath.
const VEIN: Tile = Tile {
    colors: &[
        0x673e34, 0x94533a, 0xba6846, 0xdd8056, 0xf0a274, 0x2b6153, 0x408573, 0x5a9c83,
    ],
    rows: &[
        b"................",
        b"..764.......52..",
        b".33253...3..63..",
        b".11.6...44......",
        b"..0....231......",
        b"........1...54..",
        b".....73..4.631..",
        b".43.621..3251...",
        b".35.20...5......",
        b".67.......76....",
        b".1.......324....",
        b"........5217....",
        b"..34.6..11.636..",
        b"..21652......72.",
        b"...5.7.......01.",
        b"................",
    ],
};

// Larger pieces of native copper interlock across the edges. Pockets of
// verdigris follow the cracks between ochre shadows and salmon facets.
const RAW_COPPER: Tile = Tile {
    colors: &[
        0x653727, 0x844732, 0x9f5137, 0xb56244, 0xce7951, 0xe8966d, 0xf9ac82, 0x375f50, 0x4a8b6a,
    ],
    rows: &[
        b"2343433223524124",
        b"3342543133223364",
        b"4336544223321153",
        b"4345322334470132",
        b"0343271133884418",
        b"4421773378124554",
        b"4332334447145344",
        b"6321121337803333",
        b"4212788322333242",
        b"1348814346524342",
        b"1233433365423343",
        b"2325441472327642",
        b"1144541723117543",
        b"1365455532108722",
        b"2223154410118314",
        b"1353235223721342",
    ],
};

fn mineral(i: u32, x: u32, y: u32) -> Rgb {
    if i == 2 {
        return RAW_COPPER.solid(x, y);
    }
    VEIN.sample(x, y).unwrap_or_else(|| {
        let host = if i == 0 {
            let [r, g, b, _] = super::geology::pixel(1, 0, x, y);
            [r, g, b]
        } else {
            super::quarry::slate(0, x, y)
        };
        // A sliver of shadow above the exposed metal seats it in the rock.
        if VEIN.sample(x, (y + 1) % 16).is_some() {
            host.map(|c| c.saturating_sub(21))
        } else {
            host
        }
    })
}

// The first four selectors reuse the ore and honeycomb textures.
// All orientations of a pierced panel address the same painted cutouts
// after panel_local has transformed the coordinates.
fn finish(i: u32, x: u32, y: u32) -> Option<Rgb> {
    let slot = match i {
        0..=2 => return Some(mineral(i, x, y)),
        3 => return Some(super::apiary::comb(x, y)),
        4..=55 => i - 4,
        56..=63 => i - 12,     // mirrored doors
        64..=87 => 52 + i % 4, // turned or folded hatches
        88..=95 => i - 32,     // door and hatch rims
        _ => unreachable!(),
    };
    ART.cutout(slot, x, y)
}

fn panel_slot(b: Block, face: u32, age: u32) -> u32 {
    let pose = b.copper_fixture().unwrap();
    if !pose.hatch {
        if face == 2 {
            return 88 + age;
        }
        let [x, _, z] = b.fixture_side().unwrap();
        let mirror = if pose.open {
            x > 0 || z > 0
        } else {
            (x < 0 || z > 0) == pose.right
        };
        return 48 + age + 4 * u32::from(pose.upper || face == 1) + 8 * u32::from(mirror);
    }
    let turn = u32::from(pose.turn);
    let transform = if pose.open {
        if face == 2 {
            return 92 + age;
        }
        match (turn >= 2, !pose.upper) {
            (false, false) => 0,
            (true, true) => 2,
            (true, false) => 4,
            (false, true) => 5,
        }
    } else {
        if face == 0 {
            return 92 + age;
        }
        turn
    };
    64 + transform * 4 + age
}

// Convert world UVs before sampling grain. Light, latch and texture edits
// follow each rotation on either side of the pierced panel.
fn panel_local(i: u32, x: u32, y: u32) -> (u32, u32) {
    match i {
        56..=63 | 80..=83 => (15 - x, y),
        68..=71 => (y, 15 - x),
        72..=75 => (15 - x, 15 - y),
        76..=79 => (15 - y, x),
        84..=87 => (x, 15 - y),
        _ => (x, y),
    }
}

// The world atlas leaves one transparent row between profiles and lattice.
// Inventory crops use contiguous logical indices and skip this padding.
pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    paint(pack, HEIGHT, 16)
}

// The terrain layout leaves a row for the apiary between the panels.
pub(super) fn atlas_slot(tile: u32) -> Option<u32> {
    index(tile).map(|slot| if slot < 32 { slot } else { slot + 16 })
}

#[cfg(test)]
pub(crate) fn inventory_sheet(pack: &RgbaImage) -> RgbaImage {
    paint(pack, COUNT, 0)
}

fn paint(pack: &RgbaImage, height: u32, gap: u32) -> RgbaImage {
    let mut row = RgbaImage::new(256, height);
    let mut looks = [None; 384];
    for i in 0..COUNT {
        let tile = source(FIRST + i);
        let (id, face) = (tile / 3, tile % 3);
        let look = *looks[tile as usize].get_or_insert_with(|| is_original_face(pack, id, face));
        for y in 0..16 {
            for x in 0..16 {
                let (u, v) = panel_local(i, x, y);
                let Some([r, g, b]) = finish(i, u, v) else {
                    continue;
                };
                let color = [r, g, b, 255];
                let sample = match look {
                    true => color,
                    false => {
                        let [rr, gg, bb, a] = pack[(tile % 16 * 16 + u, tile / 16 * 16 + v)].0;
                        let mix = |base: u8, tint: u8| {
                            (i32::from(base)
                                + (i32::from(tint) - i32::from(base)) * i32::from(a) / (7 * 255))
                                as u8
                        };
                        [mix(r, rr), mix(g, gg), mix(b, bb), 255]
                    }
                };
                let offset = if i >= 32 { gap } else { 0 };
                row[(i % 16 * 16 + x, i / 16 * 16 + y + offset)] = Rgba(sample);
            }
        }
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{face_tile, source_tile, tile_index};
    use std::collections::BTreeSet;

    fn pixels(art: &RgbaImage, i: u32) -> Vec<[u8; 4]> {
        (0..256)
            .map(|j| art[(i % 16 * 16 + j % 16, i / 16 * 16 + j / 16)].0)
            .collect()
    }

    #[test]
    fn copper_ores_share_inclusions_but_keep_their_hosts() {
        let mut inclusions = 0;
        let mut green = 0;
        for y in 0..16 {
            for x in 0..16 {
                let stone = mineral(0, x, y);
                let slate = mineral(1, x, y);
                if stone == slate {
                    inclusions += 1;
                    green += usize::from(stone[1] > stone[0]);
                } else {
                    assert!(stone[0] > slate[0], "host at {x},{y}");
                }
            }
        }
        assert!((40..=80).contains(&inclusions));
        assert!((inclusions / 4..inclusions / 2).contains(&green));
    }

    #[test]
    fn raw_copper_breaks_up_half_tile_repetition() {
        // Compare broad color families so grain cannot disguise a repeated stamp.
        let facet = |x, y| {
            let [r, g, _] = mineral(2, x, y);
            (g > r, r / 64)
        };
        for (dx, dy) in [(8, 0), (0, 8), (8, 8)] {
            let changed = (0..256)
                .filter(|j| facet(j % 16, j / 16) != facet((j % 16 + dx) % 16, (j / 16 + dy) % 16))
                .count();
            assert!(changed > 96, "repeat at {dx},{dy}");
        }
    }

    #[test]
    fn copper_runtime_faces_are_exclusive_sealed_in_pairs_and_scoped_to_pack_edits() {
        let mut used = BTreeSet::new();
        for &b in Block::ALL {
            for f in 0..3 {
                let t = tile_index(face_tile(b, f));
                if !b.is_copper_addition() {
                    assert_eq!(index(t), None, "{b:?}");
                    continue;
                }
                let slot = index(t).unwrap();
                used.insert(slot);
                assert_eq!(source_tile(b, f), source(t));
                assert_eq!(selector(b, f), t);
                if let Some(mut p) = b.patina() {
                    p.waxed = !p.waxed;
                    let other = b.with_patina(p).unwrap();
                    assert_eq!(face_tile(b, f), face_tile(other, f));
                    assert_eq!(pigment(b), pigment(other));
                }
                if b.is_waterlogged() {
                    assert_eq!(face_tile(b, f), face_tile(b.with_waterlogged(false), f));
                }
                if matches!(b.launch_id(), 224 | 225) {
                    let source = Block::from_item(220, b.variant().into()).unwrap();
                    assert_eq!(face_tile(b, f), face_tile(source, f));
                }
            }
        }
        assert_eq!(used, (0..COUNT).collect());
        let mut rows = BTreeSet::new();
        let dark = RgbaImage::from_pixel(256, 384, Rgba([12, 12, 12, 255]));
        let bright = RgbaImage::from_pixel(256, 384, Rgba([243, 243, 243, 255]));
        for pack in [
            Look::Classic.terrain(),
            crate::textures::repainted(),
            dark,
            bright,
        ] {
            let row = inventory_sheet(&pack);
            assert_eq!(row.dimensions(), (256, 96));
            let world = sheet(&pack);
            assert_eq!(world.dimensions(), (256, 112));
            for (x, y, pixel) in world.enumerate_pixels() {
                match y {
                    0..32 => assert_eq!(*pixel, row[(x, y)]),
                    32..48 => assert_eq!(pixel.0, [0; 4]),
                    _ => assert_eq!(*pixel, row[(x, y - 16)]),
                }
            }
            assert!(row.pixels().take(256 * 32).all(|px| px[3] == 255));
            for n in 32..48 {
                let painted = pixels(&row, n).into_iter().filter(|p| p[3] == 255).count();
                assert!((48..=215).contains(&painted), "{n} {painted}");
            }
            let unique = (0..COUNT).map(|t| pixels(&row, t)).collect::<BTreeSet<_>>();
            assert_eq!(unique.len(), COUNT as usize);
            assert!(rows.insert(row.into_raw()));
        }
        let mut pack = Look::Classic.terrain();
        let first = inventory_sheet(&pack);
        let t = source(FIRST + 11);
        let cell = (t % 16 * 16 + 7, t / 16 * 16 + 8);
        pack[cell] = Rgba([247, 222, 11, 255]);
        let edited = inventory_sheet(&pack);
        for slot in 0..COUNT {
            let before = pixels(&first, slot);
            let after = pixels(&edited, slot);
            if source(FIRST + slot) == t {
                assert_ne!(before[8 * 16 + 7], after[8 * 16 + 7]);
            } else {
                assert_eq!(before, after);
            }
        }
    }

    #[test]
    fn copper_relief_stays_legible_at_the_half_block_crop_and_through_a_pulse() {
        for style in Look::ALL {
            let row = inventory_sheet(&style.terrain());
            let sum = |slot: u32, x: u32, y: u32| {
                row[(slot % 16 * 16 + x, slot / 16 * 16 + y)].0[..3]
                    .iter()
                    .map(|&v| u32::from(v))
                    .sum::<u32>()
            };
            for age in 0..4 {
                for y in [4, 12] {
                    assert!(sum(8 + age, 8, y) > sum(8 + age, 7, y));
                }
                for x in [4, 12] {
                    assert!(sum(8 + age, x, 8) > sum(8 + age, x, 7));
                }
                assert!(sum(20 + age, 6, 7) > sum(20 + age, 7, 7));
                assert!(sum(29, 7, 7) > sum(20 + age, 7, 7));
                assert!(sum(28, 7, 10) > sum(16 + age, 7, 10));
            }
            for slot in [4, 8, 12] {
                let mut total = [[0i32; 3]; 4];
                for (age, tone) in total.iter_mut().enumerate() {
                    for p in pixels(&row, slot + age as u32) {
                        for j in 0..3 {
                            tone[j] += i32::from(p[j]);
                        }
                    }
                }
                let hue = total.map(|[r, g, _]| r - g);
                assert!(hue.windows(2).all(|pair| pair[0] > pair[1]), "{hue:?}");
                assert!(hue[0] > 0 && hue[3] < 0);
            }
        }
    }
}

#[test]
fn copper_lattice_uses_the_same_holes_on_every_pack_and_keeps_the_old_selectors() {
    use crate::terrain::{face_tile, tile_index};
    for b in Block::ALL
        .iter()
        .copied()
        .filter(|b| b.is_copper_addition())
    {
        let id = b.launch_id();
        let grade = u32::from(b.variant() % 4);
        for side in 0..3 {
            let tile = tile_index(face_tile(b, side));
            match id {
                226 => assert_eq!(tile, 1512 + grade + 4 * u32::from(side != 0)),
                227 => assert_eq!(tile, 1520 + grade + 4 * u32::from(side != 0)),
                228 => assert!((1528..1544).contains(&tile) || tile == 1568 + grade),
                229 => assert!((1544..1568).contains(&tile) || tile == 1572 + grade),
                _ => assert!((1480..1512).contains(&tile)),
            }
        }
    }
    let mut masks: Vec<Vec<bool>> = Vec::new();
    let mut variants: Vec<[u8; 4]> = Vec::new();
    for pack in [
        Look::Classic.terrain(),
        crate::textures::repainted(),
        RgbaImage::from_pixel(256, 384, Rgba([255, 255, 255, 255])),
        RgbaImage::from_pixel(256, 384, Rgba([0, 0, 0, 255])),
        RgbaImage::from_pixel(256, 384, Rgba([255, 0, 255, 0])),
    ] {
        let sheet = inventory_sheet(&pack);
        for group in 0u32..4 {
            let mut samples = std::collections::BTreeSet::new();
            for stage in 0u32..4 {
                let px = |x: u32, y: u32| sheet[((group * 4 + stage) * 16 + x, 32 + y)].0;
                let mask = (0..256)
                    .map(|n| {
                        let rgba = px(n % 16, n / 16);
                        assert!(matches!(rgba[3], 0 | 255));
                        if rgba[3] == 0 {
                            assert_eq!(rgba, [0; 4]);
                        }
                        rgba[3] == 255
                    })
                    .collect::<Vec<_>>();
                if masks.len() == group as usize {
                    masks.push(mask.clone());
                }
                assert_eq!(mask, masks[group as usize]);
                let rgb = px(7, 0);
                assert_eq!(rgb[3], 255);
                assert!(samples.insert(rgb));
                variants.push(rgb);
                if group == 0 {
                    for x in [2, 3, 7, 8, 12, 13] {
                        assert!((0..16).all(|y| px(x, y)[3] == 255));
                    }
                    for (x, y) in [(1, 7), (5, 2), (10, 13), (14, 8)] {
                        assert_eq!(px(x, y)[3], 255);
                    }
                    for (x, y) in [(0, 0), (5, 7), (10, 3), (15, 15)] {
                        assert_eq!(px(x, y)[3], 0);
                    }
                } else if group == 1 {
                    for v in [7, 8] {
                        for p in 0..16 {
                            assert_eq!((px(v, p)[3], px(p, v)[3]), (255, 255));
                        }
                    }
                } else {
                    for p in 0..16 {
                        for (x, y) in [
                            (p, 0),
                            (p, 1),
                            (p, 14),
                            (p, 15),
                            (0, p),
                            (1, p),
                            (14, p),
                            (15, p),
                        ] {
                            assert_eq!(px(x, y)[3], 255);
                        }
                    }
                    assert!(mask.iter().filter(|&&solid| !solid).count() > 72);
                }
            }
        }
    }
    // The supplied pack changes the grain, but cannot fill a hole.
    for tile in 0..16 {
        assert_ne!(variants[32 + tile], variants[48 + tile]);
    }
}
