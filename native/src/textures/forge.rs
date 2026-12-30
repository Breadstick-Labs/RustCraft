//! Forge finishes. All surfaces are cropped in cell space, including
//! the wheel cheeks and the matching feet on the portable models.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 2889;
pub(crate) const TOP: u32 = 2592;
pub(crate) const HEIGHT: u32 = 64;

pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..FIRST + HEIGHT)
        .contains(&tile)
        .then(|| tile - FIRST)
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    match id {
        4299 => [3, 4, 15][face.min(2) as usize],
        4300 => [15, 127, 15, 17][face as usize],
        _ => 126 + face.min(2),
    }
}

pub(crate) fn selector(block: Block, face: u32) -> u32 {
    let (mount, turn) = block.workshop_pose().unwrap_or_default();
    FIRST
        + match block.launch_id() {
            4300 => 60 + face,
            4299 => {
                36 + 3 * u32::from(match mount {
                    0 => turn % 2,
                    1 => 2 + turn,
                    _ => 6 + turn % 2,
                }) + face.min(2)
            }
            id => 12 * u32::from(id - 4296) + 3 * u32::from(turn) + face.min(2),
        }
}

type Rgb = [u8; 3];

fn anvil(wear: u32, turn: u32, face: u32, x: u32, y: u32) -> Rgb {
    let edge = x.min(15 - x);

    let value = match face {
        0 => match (edge, y) {
            (_, 0) => 85,
            (_, 1..=2) if wear > 0 && x + y == 6 => 54,
            (_, 1..=3) if wear == 2 && x == 9 + y => 51,
            (_, 1..=4) => match super::grain(4296, x / 3, y / 2) % 5 {
                0 => 62,
                1 => 79,
                _ => 73,
            },
            (_, 5) => 55,
            (6 | 7, 6..=10) => {
                if x == 6 {
                    61
                } else {
                    51
                }
            }
            (_, 6..=10) => 48,
            (_, 11) => 82,
            (_, 12) => 64,
            (_, 13..=14) if (x + y / 7) % 8 < 4 => 66,
            (_, 13..=14) => 59,
            _ => 49,
        },
        1 => {
            let (u, v) = match turn {
                0 => (x, y),
                1 => (y, 15 - x),
                2 => (15 - x, 15 - y),
                _ => (15 - y, x),
            };
            let split = |u, v| {
                (wear >= 1
                    && matches!(
                        (u, v),
                        (3..=4, 5) | (5, 6..=7) | (6, 7) | (7, 8) | (6, 5) | (7, 4)
                    ))
                    || (wear == 2
                        && matches!(
                            (u, v),
                            (7, 7)
                                | (8..=9, 8)
                                | (9, 9..=10)
                                | (10..=11, 11)
                                | (12, 12)
                                | (10..=11, 7)
                                | (11, 6)
                                | (12, 5)
                                | (7, 9)
                                | (6, 10..=11)
                                | (5, 12)
                        ))
            };
            if split(u, v) {
                36
            } else if split(u + 1, v) || split(u, v + 1) {
                106
            } else if u == 3 || v == 0 {
                89
            } else if u == 12 || v == 15 {
                62
            } else if matches!(
                (u, v),
                (6..=8, 3..=4) | (7..=10, 5..=7) | (5..=8, 8..=9) | (8..=9, 10)
            ) {
                96
            } else {
                match super::grain(4298, u / 2, v / 2) % 4 {
                    0 => 84,
                    1 => 72,
                    _ => 78,
                }
            }
        }
        _ => {
            if edge.min(y.min(15 - y)) == 2 {
                74
            } else {
                55
            }
        }
    };

    [value, value - 1, value + 3]
}

fn wheel_face(pose: u32, face: u32, x: u32, y: u32) -> Rgb {
    // In the axle plane the mount changes the center of the wheel.
    let (u, v) = match pose {
        0 | 1 => (8, 6),
        2 | 3 => (6, 8),
        4 | 5 => (10, 8),
        _ => (8, 10),
    };
    let dx = (2 * x + 1).abs_diff(2 * u);
    let dy = (2 * y + 1).abs_diff(2 * v);

    let grain = super::grain(4299, x / 2, y / 2) % 5;
    if face == 2 {
        return match (dx, dy) {
            (1, 1) => {
                if (x + y).is_multiple_of(3) {
                    [138, 133, 124]
                } else {
                    [90, 85, 82]
                }
            }
            (1 | 3, 1 | 3) => [81, 49, 28],
            (5, 1 | 3 | 5) | (1 | 3, 5) => [98, 63, 36],
            _ if grain < 2 => [84, 57, 31],
            _ => [110, 77, 46],
        };
    }
    let value = if face == 0 {
        match dx * dx + dy * dy {
            0..=22 => 54,
            23..=52 => 92,
            53..=95 => 123,
            96..=118 => 133,
            _ => 145,
        }
    } else if (x / 2 + y) % 7 < 2 {
        121
    } else {
        141
    };
    let l = value + grain as u8 * 4;
    [l, l - 1, l - 1]
}

fn table(face: u32, x: u32, y: u32) -> Rgb {
    let e = x.min(15 - x);
    let rim = e.min(y.min(15 - y));
    let timber = match super::grain(4300, x / 2, y / 3) % 5 {
        0 => [100, 46, 37],
        1 | 2 => [116, 53, 41],
        _ => [124, 58, 44],
    };
    if face == 1 {
        return match (rim, x, y) {
            (0, _, _) => [54, 54, 64],
            (1 | 2, 2, 2 | 13) | (1 | 2, 13, 2 | 13) => [32, 30, 39],
            (_, 5..=10, 6..=9) if !(x + y).is_multiple_of(4) => [72, 71, 83],
            _ => match super::grain(4300, x / 3, y / 2) % 5 {
                0 => [44, 42, 52],
                1 => [63, 61, 75],
                _ => [52, 51, 64],
            },
        };
    }
    if face == 3 {
        return if y % 4 == 3 { [77, 37, 30] } else { timber };
    }
    // Hammer and open tongs on one rail, a backed saw and a file on
    // the next. Both aprons use the dark steel of the work surface.
    const HAMMER: [&[u8; 12]; 9] = [
        b".sss...s..s.",
        b"mmsmm..m..m.",
        b"hhmhh...mm..",
        b"..w.....ss..",
        b"..w....m..m.",
        b"..w....m..m.",
        b"..w....h..h.",
        b"..h....h..h.",
        b"............",
    ];
    const SAW: [&[u8; 12]; 9] = [
        b"wwwww....m..",
        b"w...w....m..",
        b"hhhhh....s..",
        b"ssmm.....m..",
        b".mmm.....s..",
        b".sm......m..",
        b"..m......h..",
        b"..h......w..",
        b".........w..",
    ];
    match (e, y) {
        (_, 0) => [79, 77, 90],
        (_, 1) => [51, 49, 62],
        (0, _) | (_, 2 | 15) => [38, 31, 36],
        (1, _) => [60, 51, 53],
        (_, 3 | 13) => [83, 37, 31],
        (_, 4..=12) => {
            let tools = if face == 0 { HAMMER } else { SAW };
            match tools[(y - 4) as usize][(x - 2) as usize] {
                b's' => [168, 165, 168],
                b'm' => [103, 105, 120],
                b'h' => [53, 42, 44],
                b'w' => [178, 105, 58],
                _ => timber,
            }
        }
        _ => timber,
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(256, HEIGHT);
    for slot in 0..64 {
        let (id, face) = match slot {
            0..=35 => (4296 + (slot / 12) as u16, slot % 3),
            36..=59 => (4299, slot % 3),
            _ => (4300, slot - 60),
        };
        let parent = source(id, face);
        let look = is_original_face(pack, parent / 3, parent % 3);
        for y in 0..16 {
            for x in 0..16 {
                let mut rgb = match id {
                    4299 => wheel_face((slot - 36) / 3, face, x, y),
                    4300 => table(face, x, y),
                    _ => anvil(slot / 12, slot / 3 % 4, face, x, y),
                };
                let offset = match look {
                    true => [0; 3],
                    false => {
                        let texel = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                        let original = super::pixel(parent / 3, parent % 3, x, y);
                        std::array::from_fn(|i| {
                            (i32::from(texel[i]) - i32::from(original[i])) * i32::from(texel[3])
                                / 1020
                        })
                    }
                };
                for i in 0..3 {
                    rgb[i] = (i32::from(rgb[i]) + offset[i]).clamp(0, 255) as u8;
                }
                let [r, g, b] = rgb;
                out[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = Rgba([r, g, b, 255]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{face_index, face_tile, part_face, partial_block, tile_index};
    use rustcraft_voxel::shape;
    use std::collections::BTreeSet;

    #[test]
    fn forge_mesh_sources_cover_all_mounts_and_wear_grades() {
        let mut used = BTreeSet::new();
        let mut count = 0;
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4296..=4300))
        {
            count += 1;
            assert_eq!(partial_block(b), b != Block::SmithingTable);
            let shape = shape::item(b);
            let mut faces = BTreeSet::new();
            for part in shape.parts() {
                for axis in 0..3 {
                    for positive in [false, true] {
                        let face = part_face(b, part, axis, positive);
                        faces.insert(face);
                        let tile = tile_index(face_tile(b, face));
                        assert_eq!(tile, selector(b, face));
                        used.insert(index(tile).unwrap());
                        if b == Block::SmithingTable {
                            let expected = match (axis, positive) {
                                (0, _) => 0,
                                (1, true) => 1,
                                (2, _) => 2,
                                _ => 3,
                            };
                            assert_eq!(face_index(b, axis, positive), expected);
                        }
                    }
                }
            }
            assert_eq!(faces.len(), if b == Block::SmithingTable { 4 } else { 3 });
        }
        assert_eq!(count, 25);
        assert_eq!(used, (0..64).collect());
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + 64), None);
    }

    #[test]
    fn forge_wear_fractures_grow_and_turn_with_the_striking_face() {
        let mut looks = BTreeSet::new();
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            assert!(art.pixels().all(|p| p[3] == 255));
            let read = |b, x, y| {
                let i = index(selector(b, 1)).unwrap();
                art[(i % 16 * 16 + x, i / 16 * 16 + y)]
            };
            let mut last = 0;
            for b in [Block::Anvil, Block::ChippedAnvil, Block::DamagedAnvil] {
                let mut fractures = 0;
                for y in 0..16 {
                    for x in 3..13 {
                        let c = read(b, x, y);
                        assert_eq!(
                            c[1] < 40,
                            read(b.with_workshop_pose(0, 1), 15 - y, x)[1] < 40
                        );
                        fractures += u32::from(c[1] < 40);
                    }
                }
                assert_eq!(fractures == 0, b == Block::Anvil);
                if b != Block::Anvil {
                    assert!(fractures > last);
                }
                last = fractures;
            }
            assert!(looks.insert(art.into_raw()));
        }
    }
}
