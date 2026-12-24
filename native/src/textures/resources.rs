//! Compact resources. Pillars use the quarry convention for their third
//! face, so even a custom wash turns with the length of a bale or bone.
use super::{Look, Rgba, RgbaImage, Tile, builtin};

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
    b"2134332212344432",
    b"2122100146543321",
    b"5431023323322110",
    b"3212554211100123",
    b"1103443213432343",
    b"0343332102321542",
    b"5432211032110223",
    b"2321124654321101",
    b"1100233432212342",
    b"0233212211034542",
    b"2564321034433211",
    b"3443212455321032",
    b"2122103322101343",
    b"1032211100234553",
    b"2125544321233221",
    b"3213343220101234",
];

// Chalky outer shell with narrow lengthwise channels and a porous core.
const BONE: Rows = [
    b"4554545545455444",
    b"4554544555455454",
    b"4544534555554554",
    b"3545534545544555",
    b"3555545545544555",
    b"4555545545544554",
    b"4554545554544454",
    b"4544545554554354",
    b"4545544654554354",
    b"4545554654454454",
    b"4545554554455454",
    b"4555454553455454",
    b"4555454553455454",
    b"4555454554455454",
    b"4455454544555554",
    b"4455455545555544",
];
const MARROW: Rows = [
    b"4555554455554554",
    b"5565544444455555",
    b"5554433223344655",
    b"5543221222234455",
    b"5432233221122345",
    b"5422122210222245",
    b"4322023322221234",
    b"4322223212232234",
    b"4321322112222234",
    b"5422222223311234",
    b"5432221322212245",
    b"5432102232222345",
    b"5543222211233455",
    b"5554432223344555",
    b"5565544444555655",
    b"4555545555555554",
];

// Overlapping, pressed fronds. A two-strand cord wraps under the bundle.
const KELP: Rows = [
    b"3443201873444433",
    b"2110112872112211",
    b"0344443781033332",
    b"3443221782432112",
    b"2211012873210243",
    b"0133343870123442",
    b"3444212783443211",
    b"2111023782110012",
    b"1234442871023444",
    b"4433221872344322",
    b"2110023783321101",
    b"0233443781102343",
    b"3443221870234432",
    b"2111232873443211",
    b"0234443782211012",
    b"4322111781033444",
];
const KELP_END: Rows = [
    b"3212343872134321",
    b"2312442872124432",
    b"3421321783212343",
    b"4322132784321234",
    b"3213232872432123",
    b"2134321871323212",
    b"1023210560121101",
    b"8877887678778877",
    b"7788778787887788",
    b"0112016506122101",
    b"2343213782323432",
    b"3432123783432343",
    b"4321232874321234",
    b"3212343873212323",
    b"2123432782123432",
    b"1234321781234321",
];

// Split stalks caught under two madder-red bindings.
const STRAW: Rows = [
    b"2343134523241523",
    b"2342134423141324",
    b"3242233423142314",
    b"8788787788787788",
    b"6676676676677666",
    b"1021212302130212",
    b"2342323514241324",
    b"3452423414341424",
    b"3451424314322423",
    b"2431424325323423",
    b"1432425324313413",
    b"8877878877877888",
    b"7667666766766677",
    b"0211202212102212",
    b"1424233423233413",
    b"2424134523242413",
];
const CHAFF: Rows = [
    b"3244233123452134",
    b"2321435423232432",
    b"4532124321433542",
    b"2423341245321323",
    b"3144253234213244",
    b"4312321442134312",
    b"3421432432342123",
    b"2243523323542344",
    b"5124321432231432",
    b"4312432543123213",
    b"3244313232432345",
    b"1432134243523123",
    b"2323442532142342",
    b"4352321324314523",
    b"3241432145233214",
    b"2132344323421432",
];

// A folded rim with clipped corners and a brushed, recessed field.
const NETHERITE: Rows = [
    b"0111111122211110",
    b"1665566655555541",
    b"1512222222222531",
    b"1523433444553131",
    b"1524334445533131",
    b"1623344455333131",
    b"1623444553334131",
    b"1524445433344131",
    b"1524454333443131",
    b"1524543334433131",
    b"1524333344333131",
    b"1623333443334131",
    b"1523334433343131",
    b"1411111111111131",
    b"1343333344333331",
    b"0111111111111110",
];

// Bright irregular kernels with amber clefts. The iron below fractures
// into wider ledges, separated by deeper oxide seams.
const GOLD: Rows = [
    b"1455431564332141",
    b"5765442544325643",
    b"6654432432214432",
    b"5543321121013322",
    b"3432210345106454",
    b"4511104654315765",
    b"5431245554216654",
    b"4325642333214432",
    b"3214421221103322",
    b"1103210104564221",
    b"2011345544654354",
    b"5545676543443256",
    b"4325544432322144",
    b"3214433221221033",
    b"2113322111156542",
    b"1101210145454321",
];
const IRON: Rows = [
    b"1155544321554321",
    b"5665443215443332",
    b"5444433234433221",
    b"4333321324321111",
    b"3221114554323554",
    b"5453157665435544",
    b"5442265544324433",
    b"4332244443213322",
    b"3321144333212111",
    b"2114512232155554",
    b"1045655113565544",
    b"2455544423544433",
    b"5444433322443332",
    b"4323322211322245",
    b"3321113554221544",
    b"2211115442655432",
];

// The Storybook ramps gather close values into larger shapes and pull
// the shadows toward plum. Keep cords and end grain in both looks.
fn tile(id: u16, face: u32, story: bool) -> Tile {
    let (rows, colors): (&Rows, &[u32]) = match id {
        4096 => (
            &COAL,
            if story {
                &[
                    0x151425, 0x211f32, 0x29263a, 0x302d41, 0x34354d, 0x515875, 0x717996,
                ]
            } else {
                &[
                    0x101219, 0x191b22, 0x22242c, 0x292c33, 0x33373f, 0x424854, 0x5a6371,
                ]
            },
        ),
        4097 => (
            if face == 1 { &MARROW } else { &BONE },
            if story {
                &[
                    0x947271, 0xba9382, 0xd4b398, 0xe5c6a7, 0xf1ddbf, 0xf8ebd4, 0xfff9e8,
                ]
            } else {
                &[
                    0xa18a72, 0xbba68a, 0xcdbb9e, 0xdccbad, 0xe4dac2, 0xeee7d4, 0xf9f5e7,
                ]
            },
        ),
        4098 => (
            if face == 0 { &KELP } else { &KELP_END },
            if story {
                &[
                    0x13232c, 0x1b3131, 0x224039, 0x285141, 0x436e4d, 0x8c613d, 0xcc9451, 0xe3bd75,
                    0xffe0a2,
                ]
            } else {
                &[
                    0x142018, 0x203123, 0x2b3c29, 0x384a2d, 0x4b5e37, 0x626140, 0x87815b, 0x9d9b7b,
                    0xccc6a0,
                ]
            },
        ),
        4099 => (
            if face == 1 { &CHAFF } else { &STRAW },
            if story {
                &[
                    0x7e412e, 0xa34c27, 0xcf7929, 0xe69f37, 0xffc857, 0xffed99, 0x78243b, 0xa82d44,
                    0xe4564f,
                ]
            } else {
                &[
                    0x76451a, 0x9c6b1e, 0xbd8c26, 0xd3a831, 0xe8c550, 0xffe580, 0x792a20, 0x9c3523,
                    0xc04e2d,
                ]
            },
        ),
        4100 => (
            &NETHERITE,
            if story {
                &[
                    0x191326, 0x2a2038, 0x3e304b, 0x4a3b56, 0x564869, 0x736487, 0x9b92b1,
                ]
            } else {
                &[
                    0x171520, 0x25222d, 0x322d39, 0x403943, 0x504957, 0x645969, 0x817785,
                ]
            },
        ),
        4101 => (
            &GOLD,
            if story {
                &[
                    0x8f3a2f, 0xb24d25, 0xd67423, 0xf6932a, 0xffb938, 0xffda52, 0xffea86, 0xfffee0,
                ]
            } else {
                &[
                    0x905118, 0xaf6b17, 0xca8519, 0xe4a020, 0xf4be37, 0xffd954, 0xffeb8a, 0xfff9ce,
                ]
            },
        ),
        4102 => (
            &IRON,
            if story {
                &[
                    0x543747, 0x734851, 0x9d6156, 0xbf8265, 0xd99c71, 0xeeb58d, 0xf9d7ae, 0xffeed8,
                ]
            } else {
                &[
                    0x634639, 0x7d563e, 0x94684d, 0xae8060, 0xc99975, 0xdeb48d, 0xf3cdaa, 0xffe5c6,
                ]
            },
        ),
        _ => unreachable!(),
    };
    Tile { rows, colors }
}

// Storybook detail stays on the binding or metalwork. Coordinate these
// marks in the same frame as the straw, including the turned side.
fn accent(id: u16, face: u32, x: u32, y: u32, base: [u8; 3]) -> [u8; 3] {
    match (id, face, x, y) {
        // A loop of twine tucked under the crossing on the top.
        (4098, 1, 5..=6, 5) | (4098, 1, 4, 6) | (4098, 1, 9..=10, 10) => [224, 172, 90],
        (4098, 1, 5..=6, 6) | (4098, 1, 9..=10, 9) => [144, 96, 50],
        // Pale stitches bridge the edges of the red canvas.
        (4099, 0 | 2, 3 | 4, 3) | (4099, 0 | 2, 11 | 12, 11) => [255, 212, 125],
        (4099, 0 | 2, 4 | 5, 4) | (4099, 0 | 2, 10 | 11, 12) => [204, 136, 70],
        // Polished corners on an otherwise dark, folded rim.
        (4100, _, 2 | 13, 2 | 13) => [165, 146, 180],
        (4100, _, 3 | 12, 2 | 13) | (4100, _, 2 | 13, 3 | 12) => [115, 93, 141],
        _ => base,
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut sheet = RgbaImage::new(256, HEIGHT);
    for slot in 0..COUNT {
        let id = 4096 + (slot / 3) as u16;
        let face = slot % 3;
        let parent = source(id, face);
        let look = builtin(pack, parent / 3, parent % 3);
        let story = look == Some(Look::Storybook);
        let art = tile(id, face, story);
        for y in 0..16 {
            for x in 0..16 {
                let (u, v) = if turned(id, face) { (y, x) } else { (x, y) };
                // Offset the broken surfaces on the upper and lower cuts.
                let base = match (id, face) {
                    (4096 | 4101 | 4102, 1) => art.solid((x + 7) % 16, (y + 3) % 16),
                    (4096 | 4101 | 4102, 2) => art.solid((x + 2) % 16, (y + 9) % 16),
                    _ => art.solid(u, v),
                };
                let [r, g, b] = if story {
                    accent(id, face, u, v, base)
                } else {
                    base
                };
                let mut pixel = [r, g, b, 255];
                if look.is_none() {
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
    fn resource_slots_and_faces_stay_separate_in_both_looks() {
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 21), None);
        assert_eq!(selector(4095, 0), None);
        assert_eq!(selector(4103, 0), None);
        let sheets = Look::ALL.map(|look| sheet(&look.terrain()));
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
