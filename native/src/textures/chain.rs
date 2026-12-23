//! Forged links. Each view uses the four central texels of the same
//! 16-unit grid as the iron model, including its overlapping shoulders.
use super::{Look, Rgba, RgbaImage, builtin, copper};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 1873;
pub(crate) const TOP: u32 = 1568;
pub(crate) const HEIGHT: u32 = 32;
const VIEWS: u32 = 6;

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..FIRST + 4 * VIEWS)
        .contains(&tile)
        .then(|| tile - FIRST)
}

// Rows are the chain axis, columns are the face normal (both XYZ).
// The shader projects onto Z/-Y, X/Z, X/-Y respectively. The two
// end views put the wide part of the terminal across U or across V.
const VIEW: [[u32; 3]; 3] = [[5, 3, 2], [1, 4, 0], [3, 0, 4]];

pub(crate) fn selector(b: Block, face: u32) -> u32 {
    FIRST + u32::from(b.variant() % 4) * VIEWS + VIEW[b.chain_axis().unwrap()][face as usize]
}

pub(crate) fn source(tile: u32) -> u32 {
    42 * 3 + u32::from(index(tile).unwrap() % VIEWS >= 4)
}

pub(crate) fn pigment(b: Block) -> [u8; 3] {
    copper::door_inks(usize::from(b.variant() % 4))[3]
}

// Brighter, longer reflections and plum shadows on Storybook's copper.
// Indices 6 and 7 are islands of oxide, then the last bare flecks,
// then lighter green deposits on the fully oxidized links.
pub(crate) fn inks(age: usize, story: bool) -> [[u8; 3]; 8] {
    const ENAMEL: [[u32; 6]; 4] = [
        [0x632b39, 0x9e4341, 0xbf5c42, 0xe07b49, 0xf7aa61, 0xffdc96],
        [0x513041, 0x754440, 0x97584b, 0xb67a57, 0xd99966, 0xf2c184],
        [0x233941, 0x355754, 0x427661, 0x5b9872, 0x88b87b, 0xbada94],
        [0x1b3549, 0x1b5e65, 0x22877a, 0x35b39a, 0x63d3a9, 0xa0edbc],
    ];
    let ramp = |i: usize| {
        if story {
            ENAMEL[i].map(|v| {
                let [_, r, g, b] = v.to_be_bytes();
                [r, g, b]
            })
        } else {
            copper::door_inks(i)
        }
    };
    let [a, b, c, d, e, f] = ramp(age);
    let accent = ramp([0, 2, 1, 2][age]);
    [a, b, c, d, e, f, accent[2], accent[4]]
}

// At a crossing one link is seen edge-on through the other. Darken the
// contact, leaving a bright ridge on each side of the central opening.
const OUTER: [&[u8; 4]; 16] = [
    b"3542", b"4223", b"3226", b"6227", b"3113", b"2102", b"1551", b"1441", b"1331", b"1221",
    b"2013", b"6114", b"7225", b"4223", b"5222", b"2432",
];
const INNER: [&[u8; 4]; 16] = [
    b"1221", b"1331", b"1441", b"1661", b"3012", b"4113", b"5226", b"4227", b"3223", b"6224",
    b"7113", b"2102", b"1331", b"1661", b"1441", b"1221",
];
const END: [&[u8; 4]; 4] = [b"2463", b"3542", b"3542", b"1632"];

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
    let looks = [0, 1].map(|face| builtin(pack, 42, face));
    for slot in 0..4 * VIEWS {
        let tile = source(FIRST + slot);
        let look = looks[(tile % 3) as usize];
        let story = look == Some(Look::Storybook);
        let mut palette = inks((slot / VIEWS) as usize, story);
        if story {
            palette[4] = palette[5];
        }
        for y in 0..16 {
            for x in 0..16 {
                let mut rgb = palette[mark(slot % VIEWS, x, y)];
                if look.is_none() {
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
    fn chain_patinas_reach_the_link_rails_in_both_looks() {
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 24), None);
        let mut views = BTreeSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, HEIGHT));
            for slot in 0..24 {
                let age = (slot / VIEWS) as usize;
                let palette = inks(age, look == Look::Storybook);
                let pixel = |x, y| art[(slot % 16 * 16 + x, slot / 16 * 16 + y)].0;
                let tile: Vec<_> = (0..256).map(|i| pixel(i % 16, i / 16)).collect();
                assert!(tile.iter().all(|p| p[3] == 255));
                assert!(views.insert(tile));
                if slot % VIEWS == 0 {
                    assert_eq!(pixel(6, 3)[..3], palette[6]);
                    assert_eq!(pixel(9, 3)[..3], palette[7]);
                    assert_eq!(
                        pixel(6, 1)[..3],
                        palette[if look == Look::Storybook { 5 } else { 4 }]
                    );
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
        for slot in 0..24 {
            let p = (slot % 16 * 16 + sample.0, slot / 16 * 16 + sample.1);
            assert_eq!(before[p] != after[p], slot % VIEWS < 4);
            assert_eq!(after[p][3], 255);
        }
    }
}
