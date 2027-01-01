//! Compact resources. Pillars use the quarry convention for their third
//! face, so even a custom wash turns with the length of a bale or bone.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, Tile, is_original_face};

pub(crate) const FIRST: u32 = 1852;
pub(crate) const TOP: u32 = 1536;
pub(crate) const HEIGHT: u32 = 32;

// Editable parents in the launch PNG, in resource ID order. Use the
// deposits for unrefined metals so ingot-block edits stay independent.
const PARENTS: [u32; 7] = [16, 24, 103, 19, 49, 14, 15];
const COUNT: u32 = PARENTS.len() as u32 * 3;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&i| i < COUNT)
}

pub(crate) fn selector(id: u16, face: u32) -> Option<u32> {
    (4096..=4102)
        .contains(&id)
        .then(|| FIRST + 3 * u32::from(id - 4096) + face.min(2))
}

fn turned(id: u16, face: u32) -> bool {
    matches!(id, 4097 | 4099) && face == 2
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    let parent = PARENTS[usize::from(id - 4096)];
    parent * 3 + if turned(id, face) { 0 } else { face.min(2) }
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4096 => [37, 39, 47],
        4097 => [230, 222, 200],
        4098 => [49, 66, 42],
        4099 => [206, 159, 49],
        4100 => [70, 63, 76],
        4101 => [227, 166, 49],
        4102 => [180, 137, 108],
        _ => unreachable!(),
    }
}

type Rows = [&'static [u8; 16]; 16];

// Cleaved coal flakes. The broken, low-contrast planes continue across
// tile boundaries, unlike the border around a cast metal block.
const COAL: Rows = [
    b"1212112233321132",
    b"1122121222222120",
    b"1222121111223212",
    b"1432233212332301",
    b"2202333324233221",
    b"1121222221111222",
    b"0122211112011121",
    b"3233232221011111",
    b"4321441112200222",
    b"2332211321122212",
    b"1233330312134301",
    b"1223222132242021",
    b"1111122332221222",
    b"2232222233312223",
    b"3313322212222233",
    b"2210212212211112",
];

// Chalky outer shell with narrow lengthwise channels and a porous core.
const BONE: Rows = [
    b"5556534555554456",
    b"4555545655654466",
    b"5665545655663466",
    b"5555545556553466",
    b"5554445556545566",
    b"6555545555555566",
    b"5554445565555566",
    b"5555545655555566",
    b"5555545556655566",
    b"5534545565665556",
    b"6424655655565525",
    b"6435645665665636",
    b"5535545665655455",
    b"5555544355665456",
    b"5555544355554465",
    b"5555545355554456",
];
const MARROW: Rows = [
    b"5666666555556666",
    b"6665555655566566",
    b"6666664555566556",
    b"6555343333355556",
    b"6554313333335566",
    b"6553332333334556",
    b"5554233322134555",
    b"6543333341431355",
    b"6542133323324455",
    b"6553242332234555",
    b"6553331334324555",
    b"6555344221245555",
    b"6555533423345555",
    b"5556655545555555",
    b"5556655555665566",
    b"5566555555566666",
];

// Overlapping, pressed fronds. A single cord crosses over the top and bottom.
const KELP: Rows = [
    b"2222222701111222",
    b"3322222712222223",
    b"1101101601111111",
    b"2222222612222222",
    b"0001111701111111",
    b"0010000700110100",
    b"1111001702222221",
    b"3323222712323333",
    b"2221111701011112",
    b"2322211611122223",
    b"3332233622233333",
    b"1111000600000111",
    b"2221211601011111",
    b"3333333623223233",
    b"1111111700001011",
    b"3333323622223233",
];
const KELP_END: Rows = [
    b"3222101603223322",
    b"2211112713233212",
    b"1211001613232222",
    b"1111101603233231",
    b"1211110612232221",
    b"1001001612322321",
    b"1111001604432331",
    b"7776676777677777",
    b"0000001622221120",
    b"0111013633233211",
    b"0011123634333311",
    b"0101122633333322",
    b"0101012624323221",
    b"1011011712322232",
    b"1121022612233221",
    b"1321101622223232",
];

// Split stalks caught under two madder-red bindings.
const STRAW: Rows = [
    b"2241144224434244",
    b"2232145324425344",
    b"2242145424335334",
    b"8887778777887888",
    b"1131123223313123",
    b"1233145324335233",
    b"1232145324425233",
    b"1233145324334233",
    b"1232245324425223",
    b"1232245324334332",
    b"1222344314424333",
    b"1232255334424333",
    b"7777777887787878",
    b"1221134313214213",
    b"2333144325425334",
    b"2331144225334244",
];
const CHAFF: Rows = [
    b"4322234322323424",
    b"3311335323333433",
    b"3232334424333434",
    b"2312444323444433",
    b"2235454332314532",
    b"2245333323123533",
    b"4344333321133433",
    b"5443333112233125",
    b"5553334232333335",
    b"5333333542433234",
    b"4444454232334335",
    b"2342432322434324",
    b"3333243243433323",
    b"3323344535544334",
    b"4333434343553432",
    b"3322343224434323",
];

// A folded rim with clipped corners and a brushed, recessed field.
const NETHERITE: Rows = [
    b"2222222222222222",
    b"2555555444444420",
    b"2511111111111320",
    b"2513332233333320",
    b"2512454332333320",
    b"2512423432233320",
    b"2513233333333320",
    b"2413333333323320",
    b"2412333333222320",
    b"2412333333222320",
    b"2412233222212320",
    b"2412223323210320",
    b"2412233322333320",
    b"2433333333333320",
    b"2222222222222220",
    b"0000000000000000",
];

// Bright irregular kernels with amber clefts. The iron below fractures
// into wider ledges, separated by deeper oxide seams.
const GOLD: Rows = [
    b"2345434212331223",
    b"3422155312333234",
    b"4575622103335313",
    b"6653115432267422",
    b"4311334443676431",
    b"1312333435653313",
    b"3334344463321033",
    b"3346516641332333",
    b"4763233324335633",
    b"3343211345354223",
    b"4213333454423223",
    b"4243267245312433",
    b"3244676544136421",
    b"1244643122237612",
    b"3342210432332434",
    b"3431444433332233",
];
const IRON: Rows = [
    b"2334453213254322",
    b"3255432014676322",
    b"3574221036536324",
    b"3643322323322153",
    b"4322121233423333",
    b"3211221356243231",
    b"1130223432143453",
    b"0154322245345432",
    b"4567542311014311",
    b"4443224320131433",
    b"4267044312343433",
    b"3132222564521266",
    b"2222226753310543",
    b"2154226432101022",
    b"2232672122332213",
    b"3321322222322232",
];

fn tile(id: u16, face: u32) -> Tile {
    let (rows, colors): (&Rows, &[u32]) = match id {
        4096 => (
            &COAL,
            (&[
                0x080809, 0x0f0e10, 0x161519, 0x1e1d21, 0x28272a, 0x333135, 0x4c494f,
            ]),
        ),
        4097 => (
            if face == 1 { &MARROW } else { &BONE },
            (&[
                0xa99e83, 0xbfb498, 0xcec5a9, 0xd4ccaf, 0xded6bd, 0xe7e1cb, 0xf5efd9,
            ]),
        ),
        4098 => (
            if face == 0 { &KELP } else { &KELP_END },
            (&[
                0x0f190d, 0x162213, 0x203018, 0x29391a, 0x33452b, 0x424e36, 0x77735c, 0x928b70,
                0xccc6a0,
            ]),
        ),
        4099 => (
            if face == 1 { &CHAFF } else { &STRAW },
            (&[
                0x76451a, 0x98631d, 0xb17f1c, 0xd2a727, 0xe8bd39, 0xf9d961, 0x792a20, 0x912c18,
                0xc04e2d,
            ]),
        ),
        4100 => (
            &NETHERITE,
            (&[
                0x1b1518, 0x271f22, 0x342c2f, 0x413939, 0x52484a, 0x655858, 0x75686b,
            ]),
        ),
        4101 => (
            &GOLD,
            (&[
                0x965115, 0xb27113, 0xcb8a15, 0xe1a119, 0xefb727, 0xffda55, 0xfff085, 0xfffac2,
            ]),
        ),
        4102 => (
            &IRON,
            (&[
                0x51413b, 0x67544a, 0x836c57, 0x9c7c63, 0xb39176, 0xcca98a, 0xe2c2a0, 0xf4dabc,
            ]),
        ),
        _ => unreachable!(),
    };
    Tile { rows, colors }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for slot in 0..COUNT {
        let id = 4096 + (slot / 3) as u16;
        let face = slot % 3;
        let parent = source(id, face);
        let look = is_original_face(pack, parent / 3, parent % 3);

        let art = tile(id, face);
        for y in 0..16 {
            for x in 0..16 {
                let (u, v) = if turned(id, face) { (y, x) } else { (x, y) };
                // Offset the broken surfaces on the upper and lower cuts.
                let base = match (id, face) {
                    (4096 | 4101 | 4102, 1) => art.solid((x + 7) % 16, (y + 3) % 16),
                    (4096 | 4101 | 4102, 2) => art.solid((x + 2) % 16, (y + 9) % 16),
                    _ => art.solid(u, v),
                };
                let [r, g, b] = base;
                let mut pixel = [r, g, b, 255];
                if !look {
                    // Carry only the color change from the parent. Unedited
                    // and fully transparent texels preserve the material.
                    let reference = super::pixel(parent / 3, parent % 3, u, v);
                    let wash = pack[(parent % 16 * 16 + u, parent / 16 * 16 + v)];
                    for c in 0..3 {
                        let delta = i32::from(wash[c]) - i32::from(reference[c]);
                        pixel[c] = (i32::from(pixel[c]) + delta * i32::from(wash[3]) / (4 * 255))
                            .clamp(0, 255) as u8;
                    }
                }
                sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba(pixel);
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(sheet: &RgbaImage, slot: u32, x: u32, y: u32) -> Rgba<u8> {
        sheet[(slot % 16 * 16 + x, slot / 16 * 16 + y)]
    }

    #[test]
    fn resource_slots_and_faces_stay_separate() {
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 21), None);
        assert_eq!(selector(4095, 0), None);
        assert_eq!(selector(4103, 0), None);
        let sheets =
            [crate::textures::original(), crate::textures::repainted()].map(|pack| sheet(&pack));
        for atlas in &sheets {
            assert_eq!(atlas.dimensions(), (256, 32));
            for (x, y, p) in atlas.enumerate_pixels() {
                assert_eq!(p[3], if y < 16 || x < 80 { 255 } else { 0 });
            }
            for slot in 0..21 {
                let id = 4096 + (slot / 3) as u16;
                let face = slot % 3;
                assert_eq!(selector(id, face).and_then(index), Some(slot));
                assert_eq!(
                    source(id, face) / 3,
                    [16, 24, 103, 19, 49, 14, 15][slot as usize / 3]
                );
                let differs = |a: &RgbaImage, b: &RgbaImage, other| {
                    (0..256).any(|i| at(a, slot, i % 16, i / 16) != at(b, other, i % 16, i / 16))
                };
                assert!(differs(&sheets[0], &sheets[1], slot));
                for other in 0..slot {
                    if slot / 3 != other / 3 {
                        assert!(differs(atlas, atlas, other));
                    }
                }
            }
            // Pale core and chopped straw only on the end, never on
            // the turned side of a horizontal pillar.
            for slot in [3, 9] {
                for i in 0..256 {
                    assert_eq!(
                        at(atlas, slot, i % 16, i / 16),
                        at(atlas, slot + 2, i / 16, i % 16)
                    );
                }
                assert_ne!(at(atlas, slot, 7, 7), at(atlas, slot + 1, 7, 7));
            }
        }
    }

    #[test]
    fn editing_one_parent_washes_only_its_faces_and_turns_with_the_fibers() {
        let mut pack = Look::Classic.terrain();
        let original = sheet(&pack);
        for slot in 0..21 {
            let parent = source(4096 + (slot / 3) as u16, slot % 3);
            let pos = (parent % 16 * 16 + 3, parent / 16 * 16 + 6);
            let old = pack[pos];
            pack[pos] = Rgba([0, 255, 255, 255]);
            let edited = sheet(&pack);
            for i in 0..21 {
                let touched = i == slot || matches!((slot, i), (3, 5) | (5, 3) | (9, 11) | (11, 9));
                let (x, y) = if matches!(i, 5 | 11) { (6, 3) } else { (3, 6) };
                assert_eq!(at(&edited, i, x, y) != at(&original, i, x, y), touched);
            }
            pack[pos] = Rgba([0, 255, 255, 0]);
            assert_eq!(sheet(&pack), original);
            pack[pos] = old;
        }
    }
}
