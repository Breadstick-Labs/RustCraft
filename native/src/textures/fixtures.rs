//! Small lights use world-projected UVs. Lantern panes occupy only four
//! columns and five rows, between the folded frame and the foot.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, chain, is_original_face};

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
        _ => chain::inks(usize::from((id - 4179) % 4))[3],
    }
}

fn glow(id: u16) -> [Rgb; 5] {
    match id {
        4174 => [
            [203, 80, 26],
            [248, 147, 40],
            [255, 206, 72],
            [255, 236, 137],
            [255, 253, 211],
        ],
        4175 | 4176 => [
            [14, 117, 160],
            [18, 186, 221],
            [78, 227, 248],
            [138, 251, 255],
            [221, 255, 255],
        ],
        _ => [
            [37, 122, 79],
            [58, 179, 111],
            [115, 225, 145],
            [166, 248, 180],
            [226, 255, 220],
        ],
    }
}

fn lantern(id: u16, face: u32, x: u32, y: u32) -> Rgb {
    let iron = [
        [27, 29, 42],
        [40, 44, 61],
        [58, 63, 82],
        [79, 88, 107],
        [119, 134, 151],
        [173, 183, 185],
    ];
    let ink = |band: usize| {
        if id < 4179 {
            iron[band]
        } else {
            let age = usize::from((id - 4179) % 4);
            let patch = matches!(
                (age, x, y),
                (1, 5..=6, 9..=11) | (2, 10, 12..=14) | (3, 7..=8, 7..=8)
            );
            chain::inks(age)[if patch {
                6 + usize::from(band > 2)
            } else {
                band
            }]
        }
    };
    let u = x.min(15 - x);
    if face != 0 {
        // The bail takes two pixels in the folded cap. A dark return
        // on the opposite rim keeps the edge visible from below.
        let cap = [
            b"344443", b"235432", b"341142", b"231132", b"232222", b"122221",
        ];
        let foot = [
            b"122221", b"230031", b"103201", b"102201", b"120021", b"011110",
        ];
        if u < 5 || y.min(15 - y) < 5 {
            return ink(2);
        }
        let plate = if face == 1 { cap } else { foot };
        return ink(usize::from(plate[y as usize - 5][x as usize - 5] - b'0'));
    }

    // A pale heart catches the glass along a diagonal. The corners
    // pick up the color of the flame behind the posts.
    if u >= 6 && (10..=14).contains(&y) {
        let glass = [b"0120", b"1231", b"2342", b"2443", b"1321"];
        return glow(id)[usize::from(glass[(y - 10) as usize][(x - 6) as usize] - b'0')];
    }
    let band = match (x, y) {
        (6, 5) | (7, 4) | (7, 7) => 4,
        (_, 0..=6) => 2,
        (6..=8, 7) => 3,
        (_, 8) => 1,
        (6..=9, 9) => 3,
        (5, 11..=13) | (10, 12..=14) => 3,
        (7..=8, 15) => 2,
        (6 | 9, 15) => 1,
        (_, 15) => 0,
        _ => 2,
    };
    ink(band)
}

// The wall mount is four texels up. Keep the tapered crown and the
// charred grain aligned on either projection of every mount.
pub(super) fn torch(id: u16, face: u32, x: u32, y: u32) -> Rgb {
    let u = x % 6;
    let pale = u == 1;
    match face {
        0 => match (pale, y) {
            (true, 5 | 9) => [111, 63, 38],
            (false, 5 | 9) => [72, 43, 32],
            (true, 7 | 11 | 14) => [151, 94, 54],
            (true, _) => [171, 117, 63],
            (false, 7 | 11 | 14) => [103, 62, 40],
            _ => [122, 78, 49],
        },
        1 => glow(id)[match (u, y % 4) {
            (1, 1) | (1 | 2, 2) => 4,
            (1, 3) | (2, 1) => 3,
            (2, 3) | (1 | 2, 0) => 2,
            (_, 3) => 1,
            _ => 0,
        }],
        _ if id == 4176 => {
            if pale {
                [72, 117, 128]
            } else {
                [40, 59, 76]
            }
        }
        _ if pale => [223, 137, 52],
        _ => [161, 74, 36],
    }
}

// Symmetric across the diagonal so either horizontal shaft reads the
// same as a vertical one. Only the wider socket uses the purple glaze.
fn rod(face: u32, x: u32, y: u32) -> Rgb {
    let (u, v) = (x.min(15 - x), y.min(15 - y));
    let ink = [
        [109, 93, 103],
        [145, 130, 134],
        [194, 179, 172],
        [228, 218, 198],
        [255, 248, 231],
    ];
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
            let look = is_original_face(pack, parent / 3, face);

            let tile = selector(id, face).unwrap();
            let suspended = hanging(id).filter(|_| face == 0);
            for y in 0..16 {
                for x in 0..16 {
                    let mut rgb = match id {
                        4176 => torch(id, face, x, y),
                        4177 => rod(face, x, y),
                        _ => lantern(id, face, x, y),
                    };
                    if !look {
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
