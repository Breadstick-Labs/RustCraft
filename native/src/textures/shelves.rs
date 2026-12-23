//! Planed ledges, a shaded lining and square stock cut across the grain.
//! The open ends and movable dividers are geometry, so the same four
//! surfaces cover every combination of chain and water state.
use super::{Look, Rgba, RgbaImage, builtin, timber};

pub(crate) const FIRST: u32 = 3497;
pub(crate) const TOP: u32 = 3200;
pub(crate) const HEIGHT: u32 = 64;
const WOODS: u32 = 13;
const _: () = assert!(FIRST - 1929 == TOP - 1632 && WOODS * 4 <= HEIGHT);

pub(crate) fn selector(id: u16, face: u32) -> Option<u32> {
    (4354..=4366)
        .contains(&id)
        .then(|| FIRST + u32::from(id - 4354) * 4 + face)
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < WOODS * 4)
}

pub(crate) fn source(face: u32) -> u32 {
    15 + if face == 3 { 1 } else { face }
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    if id == 4366 {
        [207, 177, 83]
    } else {
        timber::WOOD[usize::from(id - 4354)][2]
    }
}

// A long curl over a pair of pin knots. The lower rail starts at a
// different cut. The broader, paired bands suit the painted finish.
fn grain(wood: u32, x: u32, y: u32, painted: bool) -> i32 {
    let u = (x + wood * 7 + y / 8 * 9) % 16;
    let v = (y + wood * 3) % 8;
    if wood == 12 {
        return match (u % 5, v) {
            (0, _) => -26,
            (1, _) => 21,
            (_, 1) if u < 6 => -18,
            (_, 5) if u >= 6 => -18,
            _ => 0,
        };
    }
    let bend = match u {
        3..=5 => 2,
        2 | 6..=7 => 1,
        _ => 0,
    };
    let band = (v + bend) % 8;
    if painted {
        match (u, band) {
            (3..=5, 4..=5) => -22,
            (_, 0..=1) => 16,
            (_, 2..=3) => -9,
            (8..=13, 6) => 9,
            _ => 0,
        }
    } else {
        match (u, band) {
            (3..=5, 4) => -31,
            (3..=4, 5) => 15,
            (0..=9, 1) | (11..=14, 6) => 16,
            (_, 2) | (8..=12, 5) => -13,
            (9..=13, 4) | (0..=4, 7) => 8,
            _ => 0,
        }
    }
}

fn paint(wood: u32, face: u32, x: u32, y: u32, story: bool) -> [u8; 3] {
    let base = pigment(4354 + wood as u16);
    let figure = grain(wood, x, y, story);
    let delta = match face {
        // Chamfer, sapwood and a fine shadow line along both inside lips.
        0 => match y {
            0 | 12 => 32 + figure / 2,
            3 | 15 => -31 + figure / 2,
            4 => -63 + figure / 3,
            5..=11 => -41 + figure / 2,
            _ => figure + 6,
        },
        1 => match y {
            0 | 15 => 15 + figure / 2,
            4 | 11 => 27 + figure / 2,
            _ => figure,
        },
        // Vertical stock. Cut ends have nested, blunt growth rings.
        _ if !(4..12).contains(&y) && wood != 12 => {
            let r = x.min(15 - x).abs_diff(2).max((y % 4).abs_diff(2));
            [-21, 9, -15, 6, -4, 12][r as usize]
        }
        _ => grain(wood, y, x, story) + if y == 4 || y == 11 { -13 } else { 10 },
    };
    std::array::from_fn(|i| {
        let mid = i32::from(base[i]);
        let value = if delta < 0 {
            delta * (mid + 78) / 216
        } else {
            delta * (330 - mid) / 180
        };
        let tint = if story {
            if delta < -10 {
                [-5, -8, 9][i]
            } else {
                [9, 2, -6][i]
            }
        } else {
            0
        };
        (mid + value + tint).clamp(10, 255) as u8
    })
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let looks = [0, 1, 2].map(|f| builtin(pack, 5, f));
    RgbaImage::from_fn(256, HEIGHT, |px, py| {
        let slot = px / 16 + py / 16 * 16;
        if slot >= WOODS * 4 {
            return Rgba([0; 4]);
        }
        let face = slot % 4;
        let (x, y) = if face == 3 {
            (py % 16, px % 16)
        } else {
            (px % 16, py % 16)
        };
        let tile = source(face);
        let parent = tile % 3;
        let look = looks[parent as usize];
        let mut rgb = paint(slot / 4, parent, x, y, look == Some(Look::Storybook));
        if look.is_none() {
            let edit = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
            let base = super::pixel(5, parent, x, y);
            for c in 0..3 {
                let delta =
                    (i32::from(edit[c]) - i32::from(base[c])) * i32::from(edit[3]) / (4 * 255);
                rgb[c] = (i32::from(rgb[c]) + delta).clamp(0, 255) as u8;
            }
        }
        Rgba([rgb[0], rgb[1], rgb[2], 255])
    })
}

#[test]
fn shelf_wood_faces_and_transposed_tops_survive_pack_switches() {
    use std::collections::BTreeSet;
    let mut fronts = BTreeSet::new();
    assert_eq!(index(FIRST - 1), None);
    assert_eq!(index(FIRST + 52), None);
    for look in Look::ALL {
        let sheet = sheet(&look.terrain());
        for id in 4354..=4366 {
            let mut panel = Vec::new();
            let pixel = |face, x: u32, y: u32| {
                let slot = index(selector(id, face).unwrap()).unwrap();
                sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
            };
            for x in 0..16 {
                for y in 0..16 {
                    assert_eq!(pixel(1, x, y), pixel(3, y, x));
                    assert_eq!(pixel(0, x, y)[3], 255);
                    panel.push(pixel(0, x, y).0);
                }
            }
            assert!(fronts.insert(panel), "{id}");
        }
    }
}

#[test]
fn shelf_pack_edits_follow_their_face_across_the_whole_family() {
    let mut pack = Look::Classic.terrain();
    let original = sheet(&pack);
    for parent in [15, 16, 17] {
        let p = &mut pack[(parent % 16 * 16 + 2, parent / 16 * 16 + 6)];
        *p = Rgba([0, 255, 0, 255]);
        let changed = sheet(&pack);
        for wood in 0..WOODS {
            for face in 0..4 {
                let slot = wood * 4 + face;
                let (x, y) = if face == 3 { (6, 2) } else { (2, 6) };
                let pos = (slot % 16 * 16 + x, slot / 16 * 16 + y);
                assert_eq!(original[pos] != changed[pos], source(face) <= parent);
            }
        }
    }
}
