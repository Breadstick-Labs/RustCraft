//! Finishes that must join up across a wall, a step or a half slab.
//! Keep the end of a plank and a course of mortar on the same grid on
//! all their derivative blocks.
use super::{grain, stonework::Cut, workshop};

type Rgb = [u8; 3];

pub(super) fn brick(id: u32, x: u32, y: u32) -> Rgb {
    match id {
        45 | 108 => Cut::Clay,
        98 | 109 => Cut::Stone,
        _ => Cut::Nether,
    }
    .pixel(x, y)
}

pub(super) fn slab(face: u32, x: u32, y: u32) -> Rgb {
    let cut = if face == 0 {
        Cut::Slab
    } else {
        Cut::SmoothStone
    };
    cut.pixel(x, y)
}

pub(super) fn glass(x: u32, y: u32) -> Option<Rgb> {
    // A pair of broken highlights along one slant. Leave ample space
    // between the near and far reflections seen through a clear cube.
    Some(match (x, y) {
        (0 | 15, 0 | 15) => [146, 187, 198],
        (0, 3..=6) | (9..=13, 0) => [217, 241, 242],
        (0, _) | (_, 0) => [198, 222, 228],
        (15, 9..=12) | (3..=6, 15) => [159, 195, 205],
        (15, _) | (_, 15) => [174, 209, 216],
        (2..=4, _) if x + y == 6 => [204, 233, 237],
        (10..=11, _) if x + y == 24 => [185, 223, 229],
        (13, 11) => [144, 188, 197],
        _ => return None,
    })
}

pub(super) fn ice(x: u32, y: u32) -> [u8; 4] {
    // Thin windows between short, offset stress lines.
    const PLANE: [&[u8; 16]; 16] = [
        b"3433333344554344",
        b"4433434434453443",
        b"4333344545544445",
        b"3233343444535644",
        b"3332233444556534",
        b"3322223345364333",
        b"3232244333544333",
        b"2323334455433343",
        b"3333364554412332",
        b"3343655575433433",
        b"2336545655333333",
        b"4354555544343333",
        b"4344555333433433",
        b"3544564444343434",
        b"4555655544333443",
        b"4555544433444333",
    ];
    let tone = PLANE[y as usize][x as usize] - b'1';
    [
        [104, 142, 197, 140],
        [117, 158, 222, 147],
        [126, 168, 228, 158],
        [132, 175, 234, 169],
        [141, 183, 238, 177],
        [161, 195, 245, 189],
        [187, 215, 251, 201],
    ][usize::from(tone)]
}

pub(super) fn wool(x: u32, y: u32) -> Rgb {
    // Broken crescents cast a one-pixel shadow into the next tuft.
    const CURL: [&[u8; 16]; 16] = [
        b"5644212234545453",
        b"3324226532334555",
        b"5545112244556555",
        b"5432222044443145",
        b"5544333354433222",
        b"5534563365333226",
        b"4232331332654433",
        b"5454112332425564",
        b"4433265333354323",
        b"4434444355335423",
        b"4653421323444522",
        b"4231244243453234",
        b"4543654312563245",
        b"4344323234234432",
        b"4356322564545444",
        b"3422321223434654",
    ];
    let rank = usize::from(CURL[y as usize][x as usize] - b'0');
    let v = [158, 176, 192, 205, 218, 234, 246][rank];
    [v, v + 3, v + 2]
}

#[test]
fn wool_keeps_tuft_contrast_without_alternating_stripes() {
    let mut rows = [0u32; 2];
    let mut columns = [0u32; 2];
    let mut range = (u8::MAX, u8::MIN);
    for y in 0..16 {
        for x in 0..16 {
            let level = wool(x, y)[0];
            rows[y as usize % 2] += u32::from(level);
            columns[x as usize % 2] += u32::from(level);
            range = (range.0.min(level), range.1.max(level));
        }
    }
    assert!(range.1 - range.0 >= 45);
    for [even, odd] in [rows, columns] {
        assert!(even.abs_diff(odd) < 4 * 128);
    }
}

pub(super) fn quilt(face: u32, x: u32, y: u32) -> Rgb {
    if face == 2 {
        return workshop::plank(x, y);
    }
    // The narrow strip of cloth folded back below the pillow uses the
    // same swatch. A dark return edge separates it from the mattress.
    const COVER: super::Tile = super::Tile {
        colors: &[
            0x661828, 0x81202b, 0x982933, 0xa93039, 0xb63439, 0xc13b39, 0xce443e, 0xda5249,
            0xe65f4e, 0xed7161,
        ],
        rows: &[
            b"2655656655565562",
            b"2665665554555562",
            b"2765555545455462",
            b"2646666555455562",
            b"2376665555545762",
            b"2666666556567452",
            b"2666736666663662",
            b"2676664656666762",
            b"4554444434434654",
            b"3556556655555363",
            b"5778766777666765",
            b"3654544455555673",
            b"2666556555666662",
            b"2676555555666662",
            b"2645556656656562",
            b"2655666666655453",
        ],
    };
    if face == 1 {
        return COVER.solid(x, y);
    }
    let edge = x.min(15 - x);
    let row = match (y, edge) {
        (6, _) => 2,
        (7, 0) => 4,
        (7, _) => 6,
        (8 | 9, 0) => 2,
        (10, _) => 1,
        (11.., _) => 0,
        _ if grain(26, x / 3, y).is_multiple_of(5) => 4,
        _ => 3,
    };
    let [_, r, g, b] = COVER.colors[row].to_be_bytes();
    [r, g, b]
}

#[test]
fn clear_ice_leaves_more_windows_than_bright_fissures() {
    let mut windows = 0;
    let mut glints = 0;
    for i in 0..256 {
        let [_, _, _, opacity] = ice(i % 16, i / 16);
        assert!((1..255).contains(&opacity));
        windows += u32::from(opacity < 170);
        glints += u32::from(opacity > 180);
    }
    assert!(windows > 128 && (4..32).contains(&glints));
}
