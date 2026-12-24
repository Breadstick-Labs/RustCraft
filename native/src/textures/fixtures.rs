//! Small lights use world-projected UVs. Lantern panes occupy only four
//! columns and five rows, between the folded frame and the foot.
use super::{Look, Rgba, RgbaImage, builtin, chain};

pub(crate) const FIRST: u32 = 2073;
pub(crate) const TOP: u32 = 1776;
pub(crate) const HEIGHT: u32 = 32;

type Rgb = [u8; 3];
const KINDS: [u16; 8] = [4174, 4175, 4176, 4177, 4179, 4180, 4181, 4182];

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < 30)
}

pub(crate) fn selector(id: u16, face: u32) -> Option<u32> {
    let kind = match id {
        4174..=4177 => id - 4174,
        4179..=4186 => 4 + (id - 4179) % 4,
        _ => return None,
    };
    Some(FIRST + 3 * u32::from(kind) + face.min(2))
}

// Suspended lanterns sit one texel higher. The cap and foot keep their UVs.
pub(crate) fn hanging(id: u16) -> Option<u32> {
    let slot = match id {
        4174 | 4175 => id - 4174,
        4179..=4186 => 2 + (id - 4179) % 4,
        _ => return None,
    };
    Some(FIRST + 24 + u32::from(slot))
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    let parent = if id == 4176 { 50 } else { 89 };
    3 * parent + face.min(2)
}

pub(crate) fn pigment(id: u16) -> Rgb {
    match id {
        4174 => [255, 183, 80],
        4175 | 4176 => [63, 219, 243],
        4177 => [251, 245, 233],
        _ => chain::inks(usize::from((id - 4179) % 4), false)[3],
    }
}

fn glow(id: u16, story: bool) -> [Rgb; 4] {
    match (id, story) {
        (4174, false) => [
            [206, 85, 29],
            [252, 152, 38],
            [255, 212, 95],
            [255, 248, 182],
        ],
        (4174, true) => [
            [205, 69, 52],
            [255, 133, 64],
            [255, 199, 91],
            [255, 252, 212],
        ],
        (4175 | 4176, false) => [
            [11, 110, 150],
            [17, 189, 220],
            [73, 238, 248],
            [192, 255, 255],
        ],
        (4175 | 4176, true) => [
            [47, 86, 161],
            [27, 163, 221],
            [88, 228, 255],
            [224, 255, 255],
        ],
        (_, false) => [
            [26, 131, 68],
            [68, 203, 95],
            [143, 243, 121],
            [226, 255, 185],
        ],
        (_, true) => [
            [29, 126, 83],
            [45, 201, 114],
            [126, 252, 136],
            [233, 255, 208],
        ],
    }
}

fn lantern(id: u16, face: u32, x: u32, y: u32, story: bool) -> Rgb {
    let iron = if story {
        [
            [38, 30, 53],
            [55, 45, 77],
            [74, 70, 103],
            [100, 102, 138],
            [153, 165, 191],
            [246, 190, 106],
        ]
    } else {
        [
            [27, 29, 42],
            [40, 44, 61],
            [58, 63, 82],
            [79, 88, 107],
            [119, 134, 151],
            [173, 183, 185],
        ]
    };
    let ink = |band: usize| {
        if id < 4179 {
            iron[band]
        } else {
            let age = usize::from((id - 4179) % 4);
            let patch = matches!(
                (age, x, y),
                (1, 5..=6, 9..=11) | (2, 10, 12..=14) | (3, 7..=8, 7..=8)
            );
            chain::inks(age, story)[if patch {
                6 + usize::from(band > 2)
            } else {
                band
            }]
        }
    };
    let u = x.min(15 - x);
    if face != 0 {
        let v = y.min(15 - y);
        return ink(match (face, u.min(v), u + v) {
            (1, 7, _) => 1,
            (1, 6, _) if story => 5,
            (1, 6, _) => 4,
            (1, _, _) => 2,
            (_, 7, _) => 3,
            (_, 6, _) => 0,
            (_, _, 10) => 1,
            _ => 2,
        });
    }
    // An off-center flame behind the glass, with a broader pool of
    // reflected light in Storybook. Copper ages only on the frame.
    if u >= 6 && (10..=14).contains(&y) {
        let step = match (x, y) {
            (7, 12..=13) | (8, 13) => 3,
            (8, 12) if story => 3,
            (7, 11) | (8, 12) | (6 | 9, 13) | (7 | 8, 14) => 2,
            (6 | 9, 10 | 14) => 0,
            _ => 1,
        };
        return glow(id, story)[step];
    }
    ink(match y {
        0..=6 if u == 6 => 3,
        0..=6 => 2,
        7 if x < 8 => 4,
        7 => 3,
        8 => 1,
        9 if u == 5 => 1,
        9 if story && u == 6 => 5,
        9 => 3,
        15 if u == 5 => 0,
        15 if u == 7 => 3,
        15 => 2,
        12..=13 if x == 5 => 4,
        12..=13 => 3,
        _ => 2,
    })
}

// Torch centers are at 2, 8 or 14 on the projected axis, depending on
// the wall. The crown keeps its bright middle in every orientation.
fn torch(face: u32, x: u32, y: u32, story: bool) -> Rgb {
    let inner = |v: u32| matches!(v % 6, 1 | 2);
    match face {
        0 => {
            let wood = if story {
                [[77, 40, 46], [133, 69, 50], [218, 146, 73]]
            } else {
                [[72, 42, 32], [122, 72, 39], [191, 125, 64]]
            };
            wood[if y % 4 == 3 { 0 } else { 1 + (x % 2) as usize }]
        }
        1 => {
            // Flame starts at row 5 on the floor, row 1 on walls.
            let step = match (inner(x), matches!(y % 4, 1 | 2)) {
                (true, true) => 3,
                (true, false) => 2,
                (false, true) => 1,
                _ => 0,
            };
            glow(4176, story)[step]
        }
        _ if inner(x) && story => [222, 166, 79],
        _ if inner(x) => [128, 105, 79],
        _ => [57, 51, 65],
    }
}

// Symmetric across the diagonal so either horizontal shaft reads the
// same as a vertical one. Only the wider socket uses the purple glaze.
fn rod(face: u32, x: u32, y: u32, story: bool) -> Rgb {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let ink = if story {
        [
            [70, 53, 98],
            [129, 98, 153],
            [190, 153, 200],
            [226, 216, 248],
            [255, 248, 255],
        ]
    } else {
        [
            [76, 60, 82],
            [129, 110, 131],
            [185, 166, 179],
            [230, 221, 208],
            [255, 249, 230],
        ]
    };
    ink[match face {
        0 if x == 7 || y == 7 => 4,
        0 => 3,
        1 => 4,
        _ if u == 6 || v == 6 => 0,
        _ if u == 7 && v == 7 => 1,
        _ if u.min(v) == 0 => 1,
        _ => 2,
    }]
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::from_pixel(256, HEIGHT, Rgba([0, 0, 0, 255]));
    for id in KINDS {
        for face in 0..3 {
            let parent = source(id, face);
            let look = builtin(pack, parent / 3, face);
            let story = look == Some(Look::Storybook);
            let tile = selector(id, face).unwrap();
            let suspended = hanging(id).filter(|_| face == 0);
            for y in 0..16 {
                for x in 0..16 {
                    let mut rgb = match id {
                        4176 => torch(face, x, y, story),
                        4177 => rod(face, x, y, story),
                        _ => lantern(id, face, x, y, story),
                    };
                    if look.is_none() {
                        let tint = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                        let base = super::pixel(parent / 3, face, x, y);
                        for c in 0..3 {
                            let delta = (i32::from(tint[c]) - i32::from(base[c]))
                                * i32::from(tint[3])
                                / (4 * 255);
                            rgb[c] = (i32::from(rgb[c]) + delta).clamp(0, 255) as u8;
                        }
                    }
                    let [r, g, b] = rgb;
                    let mut put = |tile, row| {
                        let slot = tile - FIRST;
                        art[(slot % 16 * 16 + x, slot / 16 * 16 + row)] = Rgba([r, g, b, 255]);
                    };
                    put(tile, y);
                    if let Some(side) = suspended {
                        put(side, (y + 15) % 16);
                    }
                }
            }
        }
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(art: &RgbaImage, tile: u32, x: u32, y: u32) -> Rgba<u8> {
        let slot = index(tile).unwrap();
        art[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
    }

    #[test]
    fn each_mount_uses_its_own_crop_and_only_wax_reuses_a_finish() {
        for id in [50, 91, 4114, 4173, 4178, 4187] {
            assert_eq!(selector(id, 0), None);
            assert_eq!(hanging(id), None);
        }
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 30), None);
        let mut tiles = std::collections::HashSet::new();
        for id in KINDS {
            for face in 0..3 {
                let tile = selector(id, face).unwrap();
                assert!(tiles.insert(index(tile).unwrap()));
                if id >= 4179 {
                    assert_eq!(selector(id + 4, face), Some(tile));
                    assert_eq!(hanging(id + 4), hanging(id));
                    assert_eq!(pigment(id + 4), pigment(id));
                }
            }
            if matches!(id, 4176 | 4177) {
                assert_eq!(hanging(id), None);
            } else {
                assert!(tiles.insert(index(hanging(id).unwrap()).unwrap()));
            }
        }
        assert_eq!(tiles.len(), 30);
    }

    #[test]
    fn glazed_centers_clear_the_rails_and_copper_ages_without_dimming() {
        let mut crops = std::collections::HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, 32));
            assert!(art.pixels().all(|p| p[3] == 255));
            let at = |id, x, y| sample(&art, selector(id, 0).unwrap(), x, y);
            for id in [4174, 4175, 4179, 4180, 4181, 4182] {
                let mut crop = Vec::new();
                for x in 5..=10 {
                    for y in 9..=15 {
                        let p = at(id, x, y);
                        assert_eq!(p, sample(&art, hanging(id).unwrap(), x, y - 1));
                        if id >= 4179 && (6..10).contains(&x) && (10..15).contains(&y) {
                            assert_eq!(p, at(4179, x, y));
                        }
                        crop.push(p);
                    }
                }
                assert!(crops.insert(crop));
                let core = at(id, 7, 13);
                assert!(core[1] > 235 && core[1] > at(id, 5, 13)[1]);
                let edge = at(id, 6, 11);
                match id {
                    4174 => assert!(edge[0] > edge[1] && edge[1] > edge[2]),
                    4175 => assert!(edge[2] > edge[1] && edge[1] > edge[0]),
                    _ => assert!(edge[1] > edge[0] && edge[1] > edge[2]),
                }
            }
            let fire = selector(4176, 1).unwrap();
            for offset in [0, 6, 12] {
                for x in 0..4 {
                    for y in 1..4 {
                        assert_eq!(
                            sample(&art, fire, offset + x, y),
                            sample(&art, fire, 6 + x, y + 4)
                        );
                    }
                }
            }
            for x in 0..16 {
                assert_eq!(at(4177, x, 7), at(4177, 7, x));
                assert!(at(4177, x, 7)[0] > 240);
            }
            assert!(sample(&art, selector(4177, 2).unwrap(), 7, 1)[0] < 200);
        }
    }

    #[test]
    fn edited_parent_tints_only_its_matching_face_and_follows_the_mount() {
        let mut pack = Look::Classic.terrain();
        let before = sheet(&pack);
        for (id, face) in [(4174, 0), (4176, 1)] {
            let tile = source(id, face);
            let pos = (tile % 16 * 16 + 7, tile / 16 * 16 + 7);
            pack[pos] = Rgba([0, 255, 255, 255]);
            let after = sheet(&pack);
            for key in KINDS {
                for plane in 0..3 {
                    let slot = selector(key, plane).unwrap();
                    let changed =
                        |slot, y| sample(&before, slot, 7, y) != sample(&after, slot, 7, y);
                    let expected = source(key, plane) == tile;
                    assert_eq!(changed(slot, 7), expected);
                    assert!(!changed(slot, 6));
                    if let Some(side) = hanging(key).filter(|_| plane == 0) {
                        assert_eq!(changed(side, 6), expected);
                    }
                }
            }
            pack[pos][3] = 0;
            assert_eq!(sheet(&pack), before);
        }
    }
}
