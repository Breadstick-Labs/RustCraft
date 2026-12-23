//! Forge finishes. All surfaces are cropped in cell space, including
//! the wheel cheeks and the matching feet on the portable models.
use super::{Look, Rgba, RgbaImage, builtin};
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
            (_, 0) => 118,
            (_, 1) => 89,
            (4..=5, 2) if wear > 0 => 34,
            (4..=5, 3) | (6, 4) if wear == 2 => 25,
            (_, 2..=4) if (x + 2 * y) % 13 < 3 => 85,
            (_, 2..=4) => 70,
            (_, 5..=6) => 42,
            (6, 7..=10) => 81,
            (_, 7..=10) => 58,
            (_, 11) => 105,
            (_, 12) => 89,
            (3, 13..=14) => 78,
            (_, 13..=14) => 60,
            _ => 38,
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
                        (3..=4, 5) | (5, 5..=6) | (6..=7, 7) | (7, 8) | (8, 9) | (6, 4) | (7, 3)
                    ))
                    || (wear == 2
                        && matches!(
                            (u, v),
                            (7, 5..=8)
                                | (8, 8)
                                | (9, 9..=11)
                                | (10..=11, 12)
                                | (12, 13)
                                | (8..=9, 7)
                                | (10, 6)
                                | (11..=12, 5)
                                | (5, 11..=12)
                                | (6, 10)
                                | (7, 9)
                        ))
            };
            if split(u, v) {
                23
            } else if split(u + 1, v) || split(u, v + 1) {
                161
            } else if u == 3 || v == 0 {
                142
            } else if u == 12 || v == 15 {
                54
            } else if (u + v / 2) % 9 < 2 {
                115
            } else {
                97
            }
        }
        _ => {
            if edge.min(y.min(15 - y)) == 2 {
                88
            } else {
                59
            }
        }
    };
    [value - 4, value, value + 8]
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
    let grain = ((x / 2 * 7 + y / 2 * 3) % 5) as u8;
    if face == 2 {
        return match (dx, dy) {
            (1, 1) => [238, 177, 92],
            (1, 3) | (3, 1) => [85, 52, 36],
            (3, 3) => [157, 93, 46],
            (5, _) | (_, 5) => [88, 51, 38],
            _ if x.is_multiple_of(2) => [183, 122, 65],
            _ => [128, 77, 45],
        };
    }
    let value = if face == 0 {
        match dx.max(dy) {
            0..=5 => 74,
            7 => 135,
            9 => 173,
            _ => 207,
        }
    } else if (x / 2 + y).is_multiple_of(7) {
        159
    } else {
        186
    };
    let l = value + grain * 5;
    [l, l, l - 4]
}

fn table(face: u32, x: u32, y: u32) -> Rgb {
    let e = x.min(15 - x);
    let rim = e.min(y.min(15 - y));
    let timber = match (x / 3 + y / 2) % 4 {
        0 => [143, 64, 47],
        1 => [111, 43, 38],
        _ => [128, 51, 39],
    };
    match face {
        1 => match (rim, e, y.min(15 - y)) {
            (_, 1, 1) => [218, 171, 119],
            (0, ..) => [97, 102, 113],
            (2, ..) => [41, 38, 47],
            (_, 5..=6, 5..=6) => [55, 52, 63],
            _ if (x + y / 2) % 9 < 2 => [84, 81, 93],
            _ => [69, 67, 78],
        },
        3 => {
            if y.is_multiple_of(4) {
                [72, 36, 32]
            } else {
                timber
            }
        }
        _ => match (e, y) {
            (1, 1 | 13) => [224, 154, 85],
            (_, 0) => [114, 110, 120],
            (_, 1) => [66, 61, 73],
            (_, 2 | 14) => [48, 33, 38],
            (0 | 2, _) => [62, 34, 34],
            (1, _) => [99, 47, 34],
            (_, 15) => [74, 37, 32],
            (_, 3 | 12) if face == 2 => [76, 33, 29],
            (_, 4) if face == 2 => [186, 90, 60],
            (4..=5, 6..=9) if face == 2 => [143, 150, 166],
            (4, 5 | 10..=11) if face == 2 => [210, 146, 83],
            (7, 6..=7) if face == 2 => [68, 46, 48],
            (6..=7, 8) if face == 2 => [178, 182, 190],
            (5..=6, 4) if face == 0 => [217, 212, 198],
            (4..=7, 5 | 6) if face == 0 => [153, 155, 166],
            (4..=7, 7) if face == 0 => [63, 56, 63],
            (5, 8..=12) if face == 0 => [216, 141, 74],
            (6, 8..=12) if face == 0 => [80, 42, 31],
            _ => timber,
        },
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
        let look = builtin(pack, parent / 3, parent % 3);
        for y in 0..16 {
            for x in 0..16 {
                let mut rgb = match id {
                    4299 => wheel_face((slot - 36) / 3, face, x, y),
                    4300 => table(face, x, y),
                    _ => anvil(slot / 12, slot / 3 % 4, face, x, y),
                };
                let offset = match look {
                    Some(Look::Classic) => [0; 3],
                    Some(Look::Storybook) => {
                        let light = if (x / 4 + y / 3).is_multiple_of(3) {
                            10
                        } else {
                            -3
                        };
                        [light + 14, light + 3, light - 2]
                    }
                    None => {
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
