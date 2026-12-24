//! Amethyst. The mesh rotates each crossed pair away from its support.
//! Keep the roots on row 15 and frame the inventory portraits separately.
use super::{Look, Rgba, RgbaImage, builtin};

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
    0x321b52, 0x503074, 0x694797, 0x8059af, 0x956fc6, 0xac84d9, 0xcba3ed, 0xe6c5ff, 0xffdbdb,
    0xfff6ec,
];
const STORY: [u32; 10] = [
    0x321846, 0x4c2d70, 0x624397, 0x7755b1, 0x9668cd, 0xb27fe2, 0xd19df2, 0xf4b9f7, 0xffd2bc,
    0xfff2c9,
];

// Interlocking plates wrap through the edges. Storybook groups them
// into wider planes with pairs of warm reflections along the splits.
const FACETS: Rows = &[
    b"3443224564432433",
    b"4454323454322464",
    b"6743223332556576",
    b"5542255423554465",
    b"4345576433224434",
    b"3345654322433243",
    b"2354432234553332",
    b"5423343458864565",
    b"4324465434543564",
    b"4238544322434443",
    b"3255433443254332",
    b"2344345654322233",
    b"3343254445323565",
    b"4544333322456756",
    b"5455434453454434",
    b"4343334566432334",
];
const PLANES: Rows = &[
    b"3445432334554333",
    b"4455433223455434",
    b"3444334565444433",
    b"2233345665433232",
    b"3332455544324564",
    b"5443444333345776",
    b"6644333334544556",
    b"5544455446554334",
    b"3434885434554323",
    b"3245544333444323",
    b"2345543222333344",
    b"3334433455444575",
    b"4432334566644544",
    b"3443343445554333",
    b"3344553223443322",
    b"2334554333454333",
];

// A deep, branching split with a pale broken lip. Dots expose the
// same unbroken mineral as the ordinary block, including at the edges.
const FISSURE: Rows = &[
    b"................",
    b"................",
    b"..1..........1..",
    b"..21.......61...",
    b"...105....710...",
    b"....106..610....",
    b"....2105501.....",
    b"......10012.....",
    b".....61000......",
    b"....710.2101....",
    b"...610....106...",
    b"...01......107..",
    b"..11........15..",
    b"..2..........1..",
    b"................",
    b"................",
];

const SMALL: Rows = &[
    b".......76.6.....",
    b"....75465353....",
    b".....211321.....",
];
const MEDIUM: Rows = &[
    b".......86.......",
    b"...76.7654.77...",
    b"....645543653...",
    b".....2132111....",
];
const LARGE: Rows = &[
    b".......87.......",
    b"...86.9764..7...",
    b"...7646543586...",
    b"....542543642...",
    b"....12123111....",
];
const CLUSTER: Rows = &[
    b".......97.......",
    b"......9864......",
    b"...87.7654.78...",
    b"...9767543975...",
    b"....653543642...",
    b"...7624543257...",
    b"....21123112....",
];

const SMALL_ICON: Rows = &[
    b".......76.......",
    b"......7654..7...",
    b"...7656543676...",
    b"...6546543643...",
    b"....54454353....",
    b".....324322.....",
    b"......2132......",
];
const MEDIUM_ICON: Rows = &[
    b".......87.......",
    b"......8764......",
    b"......7654..86..",
    b"..865.6654.765..",
    b"..765465537653..",
    b"...6545543653...",
    b"....543543542...",
    b"....32245322....",
    b"......2321......",
];
const LARGE_ICON: Rows = &[
    b".......87.......",
    b"......9874......",
    b".....887645..7..",
    b"..87.766543.875.",
    b".97656665438765.",
    b".87646565437654.",
    b"..765455543654..",
    b"..654335543542..",
    b"...5434543322...",
    b"....32244321....",
    b"......2321......",
];
const CLUSTER_ICON: Rows = &[
    b".......97.......",
    b"......9986......",
    b".....988765.....",
    b".....777654..8..",
    b".87..766554.986.",
    b".986.6765549875.",
    b".87656775547654.",
    b"..765456554654..",
    b"..665436543542..",
    b".87354465433478.",
    b".76532465432564.",
    b"..543235443443..",
    b"....32234322....",
    b"......2121......",
];

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    let look = builtin(pack, PARENT, 0);
    let (base, palette) = if look == Some(Look::Storybook) {
        (PLANES, STORY)
    } else {
        (FACETS, CLASSIC)
    };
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
                if look.is_none() {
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
        let story = sheet(&Look::Storybook.terrain());
        for i in 0..10 {
            let a = tile(&classic, FIRST + i);
            let b = tile(&story, FIRST + i);
            assert_ne!(a, b);
            assert!(a.pixels().zip(b.pixels()).all(|(p, q)| p[3] == q[3]));
        }
        for art in [&classic, &story] {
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
