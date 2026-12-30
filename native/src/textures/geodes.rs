//! Amethyst. The mesh rotates each crossed pair away from its support.
//! Keep the roots on row 15 and frame the inventory portraits separately.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};

pub(crate) const FIRST: u32 = 2345;
pub(crate) const TOP: u32 = 2048;
pub(crate) const HEIGHT: u32 = 32;
const BLOCK: u16 = 4234;
const PARENT: u32 = 57; // Diamond block side, shared by all facets.

type Rows = &'static [&'static [u8; 16]];

// World tiles follow launch order. Portraits follow in the same order,
// omitting the two solid blocks, which already occupy the whole tile.
const TILES: [Rows; 10] = [
    FACETS,
    CLUSTER,
    FISSURE,
    LARGE,
    MEDIUM,
    SMALL,
    CLUSTER_ICON,
    LARGE_ICON,
    MEDIUM_ICON,
    SMALL_ICON,
];

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&i| i < TILES.len() as u32)
}

pub(crate) fn selector(id: u16, _face: u32) -> Option<u32> {
    let i = id.checked_sub(BLOCK)?;
    (i < 6).then_some(FIRST + u32::from(i))
}

// The last twenty selectors carry the growth axis to the shader.
// They sample the four upright cutouts and require no duplicate pixels.
pub(crate) fn oriented(id: u16, turn: u32) -> u32 {
    if turn == 0 {
        return selector(id, 0).unwrap();
    }
    let stage = match id {
        4235 => 0,
        4237..=4239 => u32::from(id - 4236),
        _ => unreachable!(),
    };
    FIRST + 10 + (turn - 1) * 4 + stage
}

pub(crate) fn icon(id: u16) -> Option<u32> {
    match id {
        4235 => Some(FIRST + 6),
        4237..=4239 => Some(FIRST + 7 + u32::from(id - 4237)),
        _ => selector(id, 0),
    }
}

pub(crate) fn source(_id: u16, _face: u32) -> u32 {
    PARENT * 3
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4234 => [147, 108, 193],
        4236 => [129, 92, 173],
        _ => [191, 148, 231],
    }
}

const CLASSIC: [u32; 10] = [
    0x281348, 0x3d255f, 0x573884, 0x7351a2, 0x8c65b9, 0xa97fd4, 0xc69be9, 0xdcb4ff, 0xffd9e2,
    0xfff4da,
];

// Interlocking plates wrap through the edges.
const FACETS: Rows = &[
    b"3442334213224563",
    b"2326433532224443",
    b"2566534312134313",
    b"2674332223435563",
    b"2432346333376533",
    b"2233334443856232",
    b"5333312343234232",
    b"4344333561312423",
    b"3354327863455332",
    b"2354356443455442",
    b"4343334312236543",
    b"5233322443335333",
    b"3133334443234223",
    b"1333435446532123",
    b"2345345476422333",
    b"2343224343133332",
];

// A deep, branching split with a pale broken lip. Dots expose the
// same unbroken mineral as the ordinary block, including at the edges.
const FISSURE: Rows = &[
    b"................",
    b"................",
    b"....61..........",
    b"....3.......71..",
    b"....01.....71...",
    b".....11...603...",
    b"......03.61.....",
    b".......016......",
    b".......12.......",
    b".....1201.......",
    b"...61...01......",
    b"..01.....03.....",
    b"..1.......016...",
    b"...........03...",
    b"................",
    b"................",
];

const SMALL: Rows = &[
    b".......6........",
    b"....5.765..5....",
    b"....34332142....",
];
const MEDIUM: Rows = &[
    b".......76.......",
    b"...64.7543..7...",
    b"....63454386....",
    b"....32133241....",
];
const LARGE: Rows = &[
    b"........7.......",
    b".......86...7...",
    b"...8757654.86...",
    b"...6536543765...",
    b"....43343232....",
];
const CLUSTER: Rows = &[
    b"........8.......",
    b".......87.......",
    b"......9865..7...",
    b"...87.7654.86...",
    b"...8657543975...",
    b"....654543651...",
    b"....43243232....",
];

const SMALL_ICON: Rows = &[
    b"........6.......",
    b".......65.......",
    b"......6544..6...",
    b"...65.5443.65...",
    b"...5434432543...",
    b"....43233242....",
    b"....21232121....",
];
const MEDIUM_ICON: Rows = &[
    b"........8.......",
    b".......865......",
    b".......765...8..",
    b"..87..6654..76..",
    b"..765.6543.865..",
    b"..65456543764...",
    b"...5435543652...",
    b"...3423432432...",
    b"....21213212....",
];
const LARGE_ICON: Rows = &[
    b"........7.......",
    b".......87.......",
    b"......9865...8..",
    b".....57654..87..",
    b"..87.66554.986..",
    b".8764545438765..",
    b".7654655437653..",
    b"..65436542654...",
    b"..54325432532...",
    b"...4323432421...",
    b"....21232112....",
];
const CLUSTER_ICON: Rows = &[
    b".........8......",
    b"........87......",
    b".......876......",
    b"......9865....8.",
    b".....987665..87.",
    b"...7.976554.986.",
    b".88766655439876.",
    b".98765655438765.",
    b".87654655437654.",
    b"..765465543654..",
    b"..654365443653..",
    b"...54355432542..",
    b"...4323432432...",
    b"....21123212....",
];

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    let look = is_original_face(pack, PARENT, 0);
    let (base, palette) = (FACETS, CLASSIC);
    let parent = source(BLOCK, 0);
    for (slot, &rows) in TILES.iter().enumerate() {
        let rows = if slot == 0 { base } else { rows };
        let margin = 16 - rows.len();
        let top = if slot < 6 { margin } else { margin / 2 };
        for (v, row) in rows.iter().enumerate() {
            for (u, &mark) in row.iter().enumerate() {
                let mark = match mark {
                    b'.' if slot == 2 => base[v][u],
                    b'.' => continue,
                    _ => mark,
                };
                let [_, r, g, b] = palette[usize::from(mark - b'0')].to_be_bytes();
                let mut color = [r, g, b, 255];
                let (x, y) = (u as u32, (v + top) as u32);
                if !look {
                    let tint = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    for c in 0..3 {
                        let delta = i32::from(tint[c]) - i32::from(color[c]);
                        color[c] =
                            (i32::from(color[c]) + delta * i32::from(tint[3]) / (5 * 255)) as u8;
                    }
                }
                art[(slot as u32 * 16 + x, y)] = Rgba(color);
            }
        }
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::imageops::crop_imm;

    fn tile(art: &RgbaImage, number: u32) -> RgbaImage {
        crop_imm(art, 16 * index(number).unwrap(), 0, 16, 16).to_image()
    }

    #[test]
    fn geodes_share_all_faces_and_only_crystals_use_portraits() {
        for id in [4233, 4240] {
            assert_eq!(selector(id, 0), None);
            assert_eq!(icon(id), None);
        }
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 10), None);
        for (i, portrait) in [0, 6, 2, 7, 8, 9].into_iter().enumerate() {
            let id = 4234 + i as u16;
            for face in 0..6 {
                assert_eq!(selector(id, face), Some(FIRST + i as u32));
                assert_eq!(source(id, face), 57 * 3);
            }
            assert_eq!(icon(id), Some(FIRST + portrait));
        }
    }

    #[test]
    fn crystal_profiles_grow_from_the_support_and_icons_stay_centered() {
        let classic = sheet(&Look::Classic.terrain());
        let repaint = sheet(&crate::textures::repainted());
        for i in 0..10 {
            let a = tile(&classic, FIRST + i);
            let b = tile(&repaint, FIRST + i);
            assert_ne!(a, b);
            assert!(a.pixels().zip(b.pixels()).all(|(p, q)| p[3] == q[3]));
        }
        for art in [&classic, &repaint] {
            assert!(art.pixels().all(|p| p[3] == 255 || p.0 == [0; 4]));
            let mut last = 0;
            let mut last_icon = 0;
            for (id, height, inset, icon_height) in [
                (4239, 3, 4, 7),
                (4238, 4, 3, 9),
                (4237, 5, 3, 11),
                (4235, 7, 3, 14),
            ] {
                let world = tile(art, selector(id, 0).unwrap());
                let portrait = tile(art, icon(id).unwrap());
                let visible = |image: &RgbaImage| image.pixels().filter(|p| p[3] != 0).count();
                assert!(visible(&world) > last);
                assert!(visible(&portrait) > last_icon);
                last = visible(&world);
                last_icon = visible(&portrait);
                for y in 0..16 {
                    let row = |img: &RgbaImage| (0..16).any(|x| img[(x, y)][3] == 255);
                    assert_eq!(row(&world), y >= 16 - height);
                    let top = (16 - icon_height) / 2;
                    assert_eq!(row(&portrait), (top..top + icon_height).contains(&y));
                }
                for x in 0..16 {
                    let occupied = (0..16).any(|y| world[(x, y)][3] == 255);
                    assert_eq!(occupied, (inset..16 - inset).contains(&x));
                }
                assert_eq!(world[(7, 15)][3], 255);
                assert_eq!(world[(8, 15)][3], 255);
            }
        }
    }

    #[test]
    fn custom_mineral_tints_preserve_all_silhouettes() {
        let mut pack = Look::Classic.terrain();
        let original = sheet(&pack);
        let parent = source(BLOCK, 0);
        for y in 0..16 {
            for x in 0..16 {
                pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)] = Rgba([0, 255, 0, 255]);
            }
        }
        let changed = sheet(&pack);
        for (a, b) in original.pixels().zip(changed.pixels()) {
            if a[3] == 0 {
                assert_eq!(a, b);
            } else {
                assert_eq!(b[3], 255);
                assert!(a[0] > b[0] && a[1] < b[1]);
            }
        }
    }

    #[test]
    fn budding_splits_the_center_but_preserves_the_outer_plate() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            let plain = tile(&art, selector(4234, 0).unwrap());
            let growing = tile(&art, selector(4236, 0).unwrap());
            for (x, y, p) in growing.enumerate_pixels() {
                assert_eq!((p[3], plain[(x, y)][3]), (255, 255));
                if x.min(y).min(15 - x).min(15 - y) < 2 {
                    assert_eq!(*p, plain[(x, y)]);
                }
            }
            assert!(growing[(7, 7)][0] < plain[(7, 7)][0] / 2);
        }
    }
}
