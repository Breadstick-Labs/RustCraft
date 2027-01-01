//! Ice and frozen masonry. All six faces and each profile cut the same field,
//! so the bond stays in phase at the half-block line.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, Tile, is_original_face};

pub(crate) const FIRST: u32 = 2009;
pub(crate) const TOP: u32 = 1712;
pub(crate) const HEIGHT: u32 = 16;

const PARENTS: [u32; 5] = [79, 79, 80, 79, 79];
pub(crate) const SNOWY_SOIL: u32 = FIRST + PARENTS.len() as u32;

fn material(id: u16) -> Option<usize> {
    match id {
        4154 => Some(0),
        4155..=4158 => Some(1),
        4159..=4162 => Some(2),
        4171 => Some(3),
        4172 => Some(4),
        _ => None,
    }
}

pub(crate) fn selector(id: u16, _face: u32) -> Option<u32> {
    material(id).map(|slot| FIRST + slot as u32)
}

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|_| tile <= SNOWY_SOIL)
}

pub(crate) fn source(id: u16, _face: u32) -> u32 {
    PARENTS[material(id).unwrap()] * 3
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    [
        [133, 165, 219],
        [144, 176, 225],
        [220, 232, 236],
        [152, 186, 234],
        [94, 147, 226],
    ][material(id).unwrap()]
}

type Rows = [&'static [u8; 16]; 16];

// An eight-point rosette cut into a panel. A narrow ledge inside the
// recess picks out the crystal tips and the diamond in the center.
const CHISELED: Rows = [
    b"5677788877766665",
    b"7634445555555434",
    b"7345665115665434",
    b"7456654114566544",
    b"7461154004511644",
    b"6451016116101544",
    b"6456100770016543",
    b"6411017997101143",
    b"6422127997212243",
    b"6456110770116543",
    b"6452026116202543",
    b"7462254004522643",
    b"7456654224566543",
    b"7356655225565433",
    b"6577766666555433",
    b"4333333333323332",
];

// Long blocks with two planes along each bevel. The streaks stop inside
// each face. Shift the end joint by half a length on the lower course.
const ICE: Rows = [
    b"7776666256777788",
    b"8877775278888899",
    b"7755653165566788",
    b"5556643165567766",
    b"4565542165676654",
    b"4454442155565544",
    b"3333332143333333",
    b"1122211011122111",
    b"6788877777777762",
    b"7899888877788762",
    b"6756666777665521",
    b"6655556765544421",
    b"6544467654445521",
    b"5444566544556521",
    b"4333443333333321",
    b"1112221111111110",
];

// Compressed snow retains soft banks along the edges and shallow scoops
// in the middle. Use the same two tall courses as sun-dried bricks.
const SNOW: Rows = [
    b"7741477788715777",
    b"6551677776615676",
    b"6662566655515666",
    b"6651565544514566",
    b"5541566555614555",
    b"5541555665514555",
    b"3320233443202333",
    b"1120011112100111",
    b"5777774167887751",
    b"6676655166666651",
    b"6566555266544551",
    b"6555665166555662",
    b"5566664155666551",
    b"4555544155555541",
    b"2333332023344320",
    b"0111111001111210",
];

// Packed ice. Milky overlapping flakes with a few bright edges on
// the compressed layers. Carry the larger flakes across the edges.
const PACKED: Rows = [
    b"5578334544555446",
    b"5665667755443345",
    b"6645666864436734",
    b"5556667543377754",
    b"6744667488855566",
    b"6554466756735665",
    b"4445566555745554",
    b"4445765555688754",
    b"4455444555876553",
    b"3538834555766573",
    b"3375684455566673",
    b"7455565667455588",
    b"7455545556754677",
    b"6355565445764655",
    b"6335544446555555",
    b"6888334554454554",
];

// Blue ice. Longer splinters in a deep lens, with interrupted light
// on the cut edges and a second layer showing through the gaps.
const BLUE: Rows = [
    b"4445553344334554",
    b"4455533334666544",
    b"4554333333444533",
    b"3554333326544454",
    b"6654445675444456",
    b"6754444563344566",
    b"5665444452345665",
    b"4554445443347654",
    b"4554346553376544",
    b"4453357755554434",
    b"4454676455545544",
    b"3555554455443345",
    b"4773444554333334",
    b"5766344543333333",
    b"4557434443333455",
    b"4454566654334554",
];

fn tile(slot: usize) -> Tile {
    let rows = [&CHISELED, &ICE, &SNOW, &PACKED, &BLUE][slot];
    let colors: &[u32] = match slot {
        4 => &[
            0x224699, 0x3156ad, 0x3a68c1, 0x497bd2, 0x588edf, 0x689feb, 0x7baef5, 0x93c5f9,
            0xb3dafa,
        ],

        2 => &[
            0xa8bec8, 0xbdd5da, 0xcadee2, 0xd4e6ea, 0xe0eef0, 0xe6eff3, 0xedf4f7, 0xf4f8f8,
            0xf9fbf9,
        ],

        _ => &[
            0x3e5998, 0x5573b8, 0x6381c5, 0x7295d4, 0x84a7df, 0x95b7eb, 0xa5c7f2, 0xb7d8f8,
            0xcbe8fb, 0xe1f1fc,
        ],
    };
    Tile { colors, rows }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for (slot, id) in PARENTS.into_iter().enumerate() {
        let look = is_original_face(pack, id, 0);
        let art = tile(slot);
        let parent = id * 3;
        for y in 0..16 {
            for x in 0..16 {
                let mut color = art.solid(x, y);
                if !look {
                    let wash = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    let base = super::pixel(id, 0, x, y);
                    for c in 0..3 {
                        let delta = i32::from(wash[c]) - i32::from(base[c]);
                        color[c] = (i32::from(color[c]) + delta * i32::from(wash[3]) / (4 * 255))
                            .clamp(0, 255) as u8;
                    }
                }
                let [r, g, b] = color;
                sheet[(slot as u32 * 16 + x, y)] = Rgba([r, g, b, 255]);
            }
        }
    }
    // A short uneven lip crosses the soil face. Sample both installed
    // parent tiles so resource packs keep their own snow and soil grain.
    for x in 0..16 {
        let edge = 3 + super::grain(80, x / 2, 0) % 3;
        for y in 0..16 {
            let id = if y < edge { 80 } else { 3 };
            let slot = id * 3;
            let pixel = pack[(slot % 16 * 16 + x, slot / 16 * 16 + y)];
            let fallback = super::pixel(id, 0, x, y);
            let alpha = u16::from(pixel[3]);
            let mut color = [0, 0, 0, 255];
            for c in 0..3 {
                let value =
                    (u16::from(pixel[c]) * alpha + u16::from(fallback[c]) * (255 - alpha)) / 255;
                color[c] = if y == edge { value * 4 / 5 } else { value } as u8;
            }
            sheet[((SNOWY_SOIL - FIRST) * 16 + x, y)] = Rgba(color);
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_faces_keep_the_same_bond_and_pack_parent() {
        assert_eq!(selector(4153, 0), None);
        assert_eq!(selector(4163, 0), None);
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(selector(4170, 0), None);
        assert_eq!(selector(4173, 0), None);
        assert_eq!(index(SNOWY_SOIL), Some(5));
        assert_eq!(index(SNOWY_SOIL + 1), None);
        for (ids, slot, parent) in [
            (4154..=4154, 0, 79),
            (4155..=4158, 1, 79),
            (4159..=4162, 2, 80),
            (4171..=4171, 3, 79),
            (4172..=4172, 4, 79),
        ] {
            for id in ids {
                for face in 0..3 {
                    assert_eq!(selector(id, face).and_then(index), Some(slot));
                    assert_eq!(source(id, face), parent * 3);
                }
            }
        }
    }

    #[test]
    fn classic_keeps_snow_light_and_ice_faceted() {
        let mut tiles = std::collections::HashSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert_eq!(art.dimensions(), (256, 16));
            for (x, _, pixel) in art.enumerate_pixels() {
                if x < 80 {
                    assert_eq!(pixel[3], 255);
                    assert!(pixel.0[..3].iter().all(|&c| c < 255));
                } else if x < 96 {
                    assert_eq!(pixel[3], 255);
                } else {
                    assert_eq!(pixel[3], 0);
                }
            }
            for x in [0, 16, 32, 48, 64] {
                let tile = image::imageops::crop_imm(&art, x, 0, 16, 16).to_image();
                assert!(tiles.insert(tile.into_raw()));
            }
            // One joint on the long ice course, two on the shorter snow
            // course. Both bottoms sit immediately above the half cut.
            for (y, ice, snow) in [(0, 7, 3), (8, 15, 7)] {
                let red = |x: u32, v: u32| i32::from(art[(x, y + v)][0]);
                assert!(red(16 + ice, 3) + 35 < red(16 + ice - 2, 3));
                for joint in [snow, snow + 8] {
                    assert!(red(32 + joint, 3) + 15 < red(32 + joint - 1, 3));
                }
                assert!(red(18, 7) + 45 < red(18, 2));
                assert!(red(34, 7) + 15 < red(34, 2));
                assert!(red(18, 3) + 40 < red(34, 3));
            }
        }
    }

    #[test]
    fn snowy_soil_uses_the_installed_snow_and_dirt_faces() {
        let mut pack = Look::Classic.terrain();
        let snow = Rgba([222, 242, 252, 255]);
        let dirt = Rgba([115, 80, 65, 255]);
        for (slot, color) in [(80 * 3, snow), (3 * 3, dirt)] {
            for x in 0..16 {
                for y in 0..16 {
                    pack[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = color;
                }
            }
        }
        let art = sheet(&pack);
        for x in 80..96 {
            let edge = (0..16).take_while(|&y| art[(x, y)] == snow).count() as u32;
            assert!((3..=5).contains(&edge));
            assert_eq!(art[(x, edge)], Rgba([92, 64, 52, 255]));
            assert!((edge + 1..16).all(|y| art[(x, y)] == dirt));
        }
    }

    #[test]
    fn blue_ice_stays_deeper_than_packed_ice() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            let mean = |id| -> [u8; 3] {
                let offset = index(selector(id, 0).unwrap()).unwrap() * 16;
                let tile = image::imageops::crop_imm(&art, offset, 0, 16, 16).to_image();
                std::array::from_fn(|c| {
                    (tile.pixels().map(|p| u32::from(p[c])).sum::<u32>() / 256) as u8
                })
            };
            let packed = mean(4171);
            let blue = mean(4172);
            assert!(packed[0] > blue[0].saturating_add(40));
            assert!(packed[1] > blue[1].saturating_add(25));
            assert_eq!(pigment(4171), packed);
            assert_eq!(pigment(4172), blue);
        }
    }

    #[test]
    fn ice_edits_reach_raw_ice_and_both_finishes_but_leave_snow_alone() {
        let mut pack = Look::Classic.terrain();
        let original = sheet(&pack);
        for id in [4155, 4159] {
            let parent = source(id, 0);
            let at = (parent % 16 * 16 + 3, parent / 16 * 16 + 5);
            let saved = pack[at];
            pack[at] = Rgba([0, 0, 0, 255]);
            for (x, y, pixel) in sheet(&pack).enumerate_pixels() {
                let affected = if id == 4155 {
                    x < 32 || (48..80).contains(&x)
                } else {
                    (32..48).contains(&x)
                };
                assert_eq!(
                    *pixel != original[(x, y)],
                    affected && x % 16 == 3 && y == 5
                );
            }
            pack[at] = Rgba([0, 0, 0, 0]);
            assert_eq!(sheet(&pack), original);
            pack[at] = saved;
        }
    }
}
