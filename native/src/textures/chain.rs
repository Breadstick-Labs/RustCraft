//! One shared set of link projections across four copper finishes and iron.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, copper, is_original_face};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 1873;
pub(crate) const TOP: u32 = 1568;
pub(crate) const HEIGHT: u32 = 32;
const VIEWS: u32 = 6;
// The ore atlas follows the original copper selectors. Map the six
// projections of iron into spaces at the end of the chain sheet.
const IRON: u32 = 1625;
const COPPER: u32 = 4 * VIEWS;

pub(crate) fn index(tile: u32) -> Option<u32> {
    if (IRON..IRON + VIEWS).contains(&tile) {
        Some(COPPER + tile - IRON)
    } else {
        tile.checked_sub(FIRST).filter(|i| *i < COPPER)
    }
}

// Rows are the chain axis, columns are the face normal (both XYZ).
// The shader projects onto Z/-Y, X/Z, X/-Y respectively. The two
// end views put the wide part of the terminal across U or across V.
const VIEW: [[u32; 3]; 3] = [[5, 3, 2], [1, 4, 0], [3, 0, 4]];

pub(crate) fn selector(b: Block, face: u32) -> u32 {
    let first = if b.is_copper_chain() {
        FIRST + u32::from(b.variant() % 4) * VIEWS
    } else {
        IRON
    };
    first + VIEW[b.chain_axis().unwrap()][face as usize]
}

pub(crate) fn source(tile: u32) -> u32 {
    let slot = index(tile).unwrap();
    // Retain the broad, end and narrow iron-pack faces on every axis.
    let face = match slot % VIEWS {
        4 | 5 => 1,
        0 | 2 if slot >= COPPER => 2,
        _ => 0,
    };
    42 * 3 + face
}

pub(crate) fn pigment(b: Block) -> [u8; 3] {
    copper::patina(usize::from(b.variant() % 4))[3]
}

// The outer link has two exposed shoulders. Save most of the
// contrast for the one-pixel turns, with muted tarnish at the joints.
pub(crate) fn inks(age: usize) -> [[u8; 3]; 8] {
    let [a, b, c, d, e, f] = copper::patina(age);
    let accent = copper::patina([0, 2, 1, 2][age]);
    let worn = |r: [u8; 3], s: [u8; 3]| std::array::from_fn(|i| (r[i] / 2) + (s[i] / 2));
    [a, b, c, d, e, f, worn(d, accent[2]), worn(d, accent[3])]
}

const STEEL: [[u8; 3]; 8] = [
    [26, 25, 36],
    [39, 40, 56],
    [50, 52, 71],
    [67, 71, 89],
    [89, 94, 109],
    [144, 151, 165],
    [73, 78, 97],
    [58, 61, 80],
];

const OUTER: [&[u8; 4]; 16] = [
    b"3442", b"4322", b"3222", b"6227", b"3112", b"3212", b"2421", b"1321", b"1321", b"1221",
    b"4112", b"3212", b"3226", b"4323", b"5323", b"2432",
];
const INNER: [&[u8; 4]; 16] = [
    b"1221", b"1321", b"1321", b"1221", b"3212", b"3212", b"4323", b"5322", b"4322", b"6227",
    b"3212", b"3102", b"1321", b"1221", b"1321", b"1221",
];
const END: [&[u8; 4]; 4] = [b"2433", b"4342", b"3322", b"1221"];

fn mark(view: u32, x: u32, y: u32) -> usize {
    let across = |i: u32| (i.clamp(6, 9) - 6) as usize;
    let key = match view {
        0 => OUTER[y as usize][across(x)],
        1 => INNER[y as usize][across(x)],
        2 => OUTER[x as usize][across(15 - y)],
        3 => INNER[x as usize][across(y)],
        4 => END[across(y)][across(x)],
        _ => END[across(x)][across(15 - y)],
    };
    usize::from(key - b'0')
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    let looks = [0, 1, 2].map(|face| is_original_face(pack, 42, face));
    for slot in 0..COPPER + VIEWS {
        let tile = source(if slot < COPPER {
            FIRST + slot
        } else {
            IRON + slot - COPPER
        });
        let look = looks[(tile % 3) as usize];

        let palette = if slot < COPPER {
            inks((slot / VIEWS) as usize)
        } else {
            STEEL
        };

        for y in 0..16 {
            for x in 0..16 {
                let mut rgb = palette[mark(slot % VIEWS, x, y)];
                if !look {
                    let grain = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
                    for c in 0..3 {
                        let shift = i32::from(grain[c]) - i32::from(rgb[c]);
                        rgb[c] =
                            (i32::from(rgb[c]) + shift * i32::from(grain[3]) / (7 * 255)) as u8;
                    }
                }
                sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] =
                    Rgba([rgb[0], rgb[1], rgb[2], 255]);
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn chain_views_use_the_long_axis_on_every_projection() {
        // For each shader projection, identify which coordinate runs
        // along the chain. End views are perpendicular to that axis.
        for (axis, views) in VIEW.iter().enumerate() {
            for (normal, [u, v]) in [[2, 1], [0, 2], [0, 1]].into_iter().enumerate() {
                match views[normal] {
                    0 | 1 => assert_eq!(v, axis),
                    2 | 3 => assert_eq!(u, axis),
                    4 | 5 => assert_eq!(normal, axis),
                    _ => unreachable!(),
                }
            }
        }
        for row in 0..16 {
            for u in 6..10 {
                assert_eq!(mark(0, u, row), mark(2, row, 15 - u));
                assert_eq!(mark(1, u, row), mark(3, row, u));
                assert_eq!(mark(4, u, row), mark(5, row, 15 - u));
            }
        }
    }

    #[test]
    fn chain_patinas_reach_the_link_rails() {
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 24), None);
        let mut views = BTreeSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, HEIGHT));
            for slot in 0..COPPER + VIEWS {
                let age = (slot / VIEWS) as usize;
                let palette = if slot < COPPER { inks(age) } else { STEEL };
                let pixel = |x, y| art[(slot % 16 * 16 + x, slot / 16 * 16 + y)].0;
                let tile: Vec<_> = (0..256).map(|i| pixel(i % 16, i / 16)).collect();
                assert!(tile.iter().all(|p| p[3] == 255));
                assert!(views.insert(tile));
                if slot % VIEWS == 0 {
                    assert_eq!(pixel(6, 3)[..3], palette[6]);
                    assert_eq!(pixel(9, 3)[..3], palette[7]);
                    assert_eq!(pixel(6, 1)[..3], palette[4]);
                }
            }
        }
    }

    #[test]
    fn chain_custom_grain_uses_side_and_end_tiles_independently() {
        let mut pack = Look::Classic.terrain();
        let before = sheet(&pack);
        let side = 42 * 3;
        let sample = (7, 8);
        pack[(side % 16 * 16 + sample.0, side / 16 * 16 + sample.1)] = Rgba([255; 4]);
        let after = sheet(&pack);
        for slot in 0..COPPER + VIEWS {
            let p = (slot % 16 * 16 + sample.0, slot / 16 * 16 + sample.1);
            let altered = if slot < COPPER {
                slot % VIEWS < 4
            } else {
                matches!(slot % VIEWS, 1 | 3)
            };
            assert_eq!(before[p] != after[p], altered);
            assert_eq!(after[p][3], 255);
        }
    }
}
