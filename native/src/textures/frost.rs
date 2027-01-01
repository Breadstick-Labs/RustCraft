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
        [143, 175, 230],
        [140, 172, 227],
        [227, 240, 243],
        [145, 177, 230],
        [103, 149, 228],
    ][material(id).unwrap()]
}

type Rows = [&'static [u8; 16]; 16];

// An eight-point rosette cut into a panel. A narrow ledge inside the
// recess picks out the crystal tips and the diamond in the center.
const CHISELED: Rows = [
    b"6666666666666666",
    b"5564433333334454",
    b"5444666666664444",
    b"5446553333656444",
    b"5365344334535634",
    b"5365436556345634",
    b"5363466446643634",
    b"5363354654533634",
    b"5453354534533634",
    b"5663466446643634",
    b"5365436556345634",
    b"5365344334435634",
    b"5446553333556444",
    b"5444666666656344",
    b"5544333333334454",
    b"5444444444444444",
];

// Long blocks with two planes along each bevel. The streaks stop inside
// each face. Shift the end joint by half a length on the lower course.
const ICE: Rows = [
    b"7655454135657677",
    b"5444455135546566",
    b"5463454245445554",
    b"3446554155444433",
    b"4465455255554345",
    b"4556553266564444",
    b"3545344255364454",
    b"1111122011121211",
    b"7556766665556551",
    b"5555566654544442",
    b"5465565675575651",
    b"3445555665656551",
    b"4454666556566652",
    b"4444556555557652",
    b"4434444434556552",
    b"1112212111221120",
];

// Compressed snow retains soft banks along the edges and shallow scoops
// in the middle. Use the same two tall courses as sun-dried bricks.
const SNOW: Rows = [
    b"6662778676525676",
    b"6661566765625665",
    b"5572555567614655",
    b"5561455666615665",
    b"6651455666516555",
    b"6451555675516554",
    b"5651655555524545",
    b"1110112121102212",
    b"8787876266776771",
    b"7777766166666671",
    b"7677777275656671",
    b"6666776155566661",
    b"6565557256655651",
    b"6555565266654441",
    b"4444455165555441",
    b"1211121011211210",
];

// Milky diagonal bands continue across the edges of the field.
const PACKED: Rows = [
    b"4333346655555444",
    b"4344456545554444",
    b"4444554445553344",
    b"5555763446644344",
    b"6666734446453345",
    b"7767343544433356",
    b"7654335544333657",
    b"7643355443335567",
    b"6443444433457676",
    b"4434545443566775",
    b"4344444434637764",
    b"3443434447577654",
    b"5533333476775554",
    b"5443335655764455",
    b"5532345577754455",
    b"5333355676554555",
];

// Blue ice. Longer splinters in a deep lens, with interrupted light
// on the cut edges and a second layer showing through the gaps.
const BLUE: Rows = [
    b"5654773244344466",
    b"6546732344444555",
    b"5454433444446556",
    b"3433333455466675",
    b"3333444555666753",
    b"2224445656667632",
    b"2244455676777243",
    b"2344555666766343",
    b"3445545567754432",
    b"4455554676644433",
    b"4555657555445344",
    b"5566655454564434",
    b"5566544444734445",
    b"5665653335334344",
    b"6566542332333555",
    b"6565423323334446",
];

fn tile(slot: usize) -> Tile {
    let rows = [&CHISELED, &ICE, &SNOW, &PACKED, &BLUE][slot];
    let colors: &[u32] = match slot {
        4 => &[
            0x3158a5, 0x4069bb, 0x4b76ce, 0x5382d7, 0x618ee1, 0x6a99ea, 0x79a9f2, 0x9ac7fc,
            0xb9dafa,
        ],
        2 => &[
            0xb8cfd9, 0xc9dfe6, 0xd2e5ec, 0xd8eaf0, 0xe0edf2, 0xe7f3f6, 0xeef7f9, 0xf5fbfc,
            0xf9fcfe,
        ],
        _ => &[
            0x526ea9, 0x607fc0, 0x708fd0, 0x7b9bd8, 0x88a9e3, 0x98b8ed, 0xa4c4f2, 0xb8d3f7,
            0xc9e4fc, 0xddecfc,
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
