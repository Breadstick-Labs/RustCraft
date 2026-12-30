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
    // Short reflections leave an uninterrupted view out the middle.
    Some(match (x, y) {
        (0 | 15, 0 | 15) => [125, 180, 195],
        (0, _) | (_, 0) => [187, 227, 233],
        (15, _) | (_, 15) => [156, 201, 215],
        (2..=5, _) if x + y == 7 => [220, 248, 245],
        (3..=4, _) if x + y == 9 => [178, 216, 232],
        (10..=13, _) if x + y == 23 => [213, 244, 247],
        (11..=12, _) if x + y == 21 => [173, 214, 228],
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
    // Blend fine fibres over broader clumps. The adjacent samples wrap
    // across the tile seam so the nap continues onto the next block.
    let fibre = |x: u32, y: u32| grain(35, x % 16, y % 16) >> 27;
    let tuft = grain(35, x / 2, y / 2) % 35;
    let here = fibre(x, y) + fibre(x, y + 1);
    let next = fibre(x + 1, y) + fibre(x + 1, y + 1);
    let level = (177 + (2 * here + next + tuft) / 2).min(252) as u8;
    [level, level + 3, level + 2]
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
    let edge = x.min(15 - x);
    if face == 2 || (face == 0 && y >= 14) {
        return workshop::plank(x, y);
    }
    if face == 0 {
        return match (edge, y) {
            (_, 13) => [103, 40, 42],
            (_, 12) => [238, 202, 150],
            (0 | 1, _) => [135, 34, 44],
            (_, 9) => [212, 73, 61],
            _ => [175, 48, 47],
        };
    }
    // One continuous seam along each long edge of the bed. Keep
    // stitches in the fabric's tonal range even on a white quilt.
    let weave = grain(26, x / 2, y / 2);
    match (edge, y % 8) {
        (0, _) => [143, 38, 42],
        (1, _) => [203, 67, 59],
        (2, 1..=5) => [185, 46, 44],
        _ if (x + y).is_multiple_of(8) => [173, 44, 42],
        _ if weave.is_multiple_of(4) => [198, 59, 54],
        _ => [190, 52, 49],
    }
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
