//! Porous sulfur and the ribbed crystals that grow from cave walls.
use super::{Look, Rgba, RgbaImage, builtin};

pub(crate) const FIRST: u32 = 2441;
pub(crate) const TOP: u32 = 2144;
pub(crate) const HEIGHT: u32 = 32;
const POTENT: u16 = 4248;
const SPIKE: u16 = 4249;
const PORTRAIT: u32 = 23;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot <= PORTRAIT)
}

pub(crate) fn selector(id: u16, face: u32) -> Option<u32> {
    match id {
        POTENT => Some(FIRST + face.min(2)),
        SPIKE => Some(spike(false, 0, false)),
        _ => None,
    }
}

// Each group runs from the free end back to its support.
pub(crate) fn spike(hanging: bool, thickness: u8, wet: bool) -> u32 {
    debug_assert!(thickness < 5);
    FIRST + 3 + u32::from(thickness) + 5 * u32::from(hanging) + 10 * u32::from(wet)
}

pub(crate) fn icon(id: u16) -> Option<u32> {
    (id == SPIKE).then_some(FIRST + PORTRAIT)
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    match id {
        POTENT => 19 * 3 + face.min(2),
        SPIKE => 12 * 3,
        _ => unreachable!(),
    }
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        POTENT => [226, 212, 102],
        SPIKE => [215, 200, 97],
        _ => unreachable!(),
    }
}

// Chalky deposits curl around clusters of recessed gas pores. The
// stone is opaque even at the bottom of a pit. Bubbles belong to water.
const CRUST: [&[u8; 16]; 16] = [
    b"5667554455666655",
    b"6665444445677665",
    b"5654434566555555",
    b"5443217665555456",
    b"5445886555543566",
    b"6556655555432456",
    b"6655546655568755",
    b"5655566765566554",
    b"4275665555555444",
    b"4886555446654445",
    b"5555443216677676",
    b"5665552886544566",
    b"6765467655444555",
    b"6655666555432655",
    b"5445555445577655",
    b"5556665435666554",
];

fn crust(face: u32, x: u32, y: u32) -> usize {
    let (u, v) = match face {
        1 => (y + 7, 20 - x),
        2 => (x + 10, y + 9),
        _ => (x, y),
    };
    usize::from(CRUST[v as usize % 16][u as usize % 16] - b'0')
}

// Half widths from the attachment to the far end. A free tip occupies
// eleven rows. Merged tips meet in a continuous four-texel core.
const RADII: [[u32; 16]; 6] = [
    [3, 3, 3, 2, 3, 3, 2, 2, 1, 1, 1, 0, 0, 0, 0, 0],
    [3, 3, 3, 2, 3, 3, 2, 2, 2, 3, 3, 2, 2, 2, 2, 2],
    [4, 4, 4, 4, 3, 3, 4, 4, 4, 3, 3, 3, 4, 4, 3, 3],
    [5, 5, 5, 4, 4, 5, 5, 5, 4, 4, 4, 5, 5, 5, 4, 4],
    [6, 6, 6, 6, 5, 5, 6, 6, 5, 5, 5, 6, 6, 5, 5, 5],
    [0, 6, 6, 6, 5, 5, 4, 5, 5, 4, 3, 3, 3, 2, 2, 0],
];

fn crystal(slot: u32, x: u32, y: u32) -> Option<usize> {
    let pose = slot - 3;
    let portrait = slot == PORTRAIT;
    let hanging = portrait || pose % 10 >= 5;
    let t = if hanging { y } else { 15 - y };
    let profile = if portrait { 5 } else { pose as usize % 5 };
    let rows = &RADII[profile];
    let mut radius = rows[t as usize];
    if x >= 8 && (2..14).contains(&t) && radius >= 2 {
        radius = rows[t as usize + 1].max(2);
    }
    let d = x.min(15 - x);
    if d + radius < 8 {
        return None;
    }
    // Stagger shallow bands on the two sides of a central cleavage.
    let fault = [0, 1, 1, 2, 4, 4, 5, 5][(7 - d) as usize];
    let rib = (t + fault + 2 * u32::from(x >= 8) + profile as u32) % 6;
    let edge = d + radius == 8;
    let shade = match (x, rib) {
        (7, 1..=2) | (6, 1) => 8,
        (_, 0) if edge => 2,
        (_, 0) => 3,
        (_, 1) => 6,
        (8.., 4..=5) if edge => 2,
        (8.., 4..=5) => 3,
        (8.., _) => 4,
        (..=6, _) if edge => 4,
        _ => 6,
    };
    Some(match crust(0, x, t) {
        1..=3 => shade.min(3),
        7.. => shade.max(6),
        _ => shade,
    })
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for slot in 0..=PORTRAIT {
        let stone = slot < 3;
        let parent = source(if stone { POTENT } else { SPIKE }, slot);
        let look = builtin(pack, parent / 3, parent % 3);
        let palette: [u32; 8] = if look == Some(Look::Storybook) {
            [
                0x916036, 0xad753c, 0xcd9745, 0xe5b854, 0xefd975, 0xfce98b, 0xffea91, 0xfff5b7,
            ]
        } else {
            [
                0x8c7029, 0xaa8d39, 0xc2ac4a, 0xd5c254, 0xe4d660, 0xede477, 0xf4ee90, 0xfbf8a9,
            ]
        };
        for y in 0..16 {
            for x in 0..16 {
                let shade = if stone {
                    crust(slot, x, y)
                } else if let Some(shade) = crystal(slot, x, y) {
                    shade
                } else {
                    continue;
                };
                let shade = match (look, shade) {
                    (Some(Look::Storybook), 7 | 8) => 8,
                    (Some(Look::Storybook), 4) if stone => 5,
                    _ => shade,
                };
                let [_, r, g, b] = palette[shade - 1].to_be_bytes();
                let mut pixel = Rgba([r, g, b, 255]);
                if (13..PORTRAIT).contains(&slot) {
                    // Retain the silhouette under the separate water surface.
                    pixel[0] = r - 28;
                    pixel[2] = b.saturating_add(32);
                }
                if look.is_none() {
                    let edit = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    let base = super::pixel(parent / 3, parent % 3, x, y);
                    for c in 0..3 {
                        let delta = (i32::from(edit[c]) - i32::from(base[c])) * i32::from(edit[3])
                            / (4 * 255);
                        pixel[c] = (i32::from(pixel[c]) + delta).clamp(0, 255) as u8;
                    }
                }
                art[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = pixel;
            }
        }
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(slot: u32, x: u32, y: u32) -> (u32, u32) {
        (slot % 16 * 16 + x, slot / 16 * 16 + y)
    }

    #[test]
    fn porous_stone_and_free_standing_portrait_have_separate_routes() {
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 24), None);
        for id in [4135, 4247, 4250] {
            assert_eq!(selector(id, 0), None);
            assert_eq!(icon(id), None);
        }
        assert_eq!(icon(4248), None);
        assert_eq!(icon(4249).and_then(index), Some(23));
        for face in 0..3 {
            assert_eq!(selector(4248, face).and_then(index), Some(face));
            assert_eq!(selector(4249, face).and_then(index), Some(3));
            assert_eq!(source(4248, face), 57 + face);
            assert_eq!(source(4249, face), 36);
        }
        let mut seen = std::collections::HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, 32));
            for slot in 0..32 {
                let tile: Vec<_> = (0..256).map(|i| art[at(slot, i % 16, i / 16)]).collect();
                if slot >= 24 {
                    assert!(tile.iter().all(|p| p.0 == [0; 4]));
                    continue;
                }
                assert!(seen.insert(tile.clone()), "{look:?} duplicate {slot}");
                if slot < 3 {
                    assert!(tile.iter().all(|p| p[3] == 255));
                } else {
                    assert!(tile.iter().all(|p| p.0 == [0; 4] || p[3] == 255));
                }
                if slot == 23 {
                    assert_eq!(tile[7][3], 0);
                    assert_eq!(tile[15 * 16 + 7][3], 0);
                    assert_eq!(tile[16 + 2][3], 255);
                    assert_eq!(tile[14 * 16 + 2][3], 0);
                }
            }
        }
    }

    #[test]
    fn both_directions_hold_their_support_and_meet_across_a_four_pixel_merge() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            for hanging in [false, true] {
                for (shape, (foot, neck, length)) in [
                    (6, 2, 11),
                    (6, 4, 16),
                    (8, 6, 16),
                    (10, 8, 16),
                    (12, 10, 16),
                ]
                .into_iter()
                .enumerate()
                {
                    let dry = index(spike(hanging, shape as u8, false)).unwrap();
                    let wet = index(spike(hanging, shape as u8, true)).unwrap();
                    assert_eq!(wet, dry + 10);
                    for t in 0..16 {
                        let y = if hanging { t } else { 15 - t };
                        let mut width = 0;
                        for x in 0..16 {
                            let a = art[at(dry, x, y)];
                            let b = art[at(wet, x, y)];
                            assert_eq!(a[3], b[3]);
                            if a[3] != 0 {
                                assert!(a[0] > b[0] && a[2] < b[2]);
                                width += 1;
                            }
                        }
                        assert_eq!(width > 0, t < length);
                        if t == 0 {
                            assert_eq!(width, foot);
                        }
                        if t == length - 1 {
                            assert_eq!(width, neck);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn custom_top_edit_cannot_cut_holes_or_repaint_a_spike() {
        let mut pack = Look::Classic.terrain();
        let mut expected = sheet(&pack);
        assert_eq!(sheet(&RgbaImage::new(256, 384)), expected);
        pack[at(58, 4, 9)] = Rgba([0, 0, 0, 255]);
        let altered = sheet(&pack);
        assert!(altered[at(1, 4, 9)][0] < expected[at(1, 4, 9)][0]);
        expected[at(1, 4, 9)] = altered[at(1, 4, 9)];
        assert_eq!(altered, expected);
    }
}
