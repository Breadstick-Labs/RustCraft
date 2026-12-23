//! Sensor faces on the world grid. Arrows point to the output. Light
//! detector strength and target pulses change the circuit, not the paint.
use super::{Look, Rgba, RgbaImage, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 2697;
pub(crate) const TOP: u32 = 2400;
pub(crate) const HEIGHT: u32 = 64;
const COUNT: u32 = 35;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&i| i < COUNT)
}

// Quarter turns from +Z toward +X, as seen from above.
pub(crate) fn turn([x, _, z]: [i32; 3]) -> u32 {
    match (x, z) {
        (0, 1) => 0,
        (1, 0) => 1,
        (0, -1) => 2,
        (-1, 0) => 3,
        _ => unreachable!(),
    }
}

pub(crate) fn selector(b: Block, face: u32) -> u32 {
    let on = u32::from(b.sensor_power() > 0);
    FIRST
        + match b.launch_id() {
            4284 => {
                let mode = u32::from(b.comparator_subtracts());
                match face {
                    0 => 16 + mode,
                    1 => turn(b.comparator_output_face().unwrap()) + mode * 4 + on * 8,
                    2 => 18 + on,
                    _ => 20,
                }
            }
            4285 => match face {
                0 => 21,
                1 => 22 + u32::from(b.daylight_inverted()),
                _ => 24,
            },
            4286 => match face {
                0 | 3 => {
                    let watch = b.observer_face().unwrap();
                    if watch.contains(&1) == (face == 0) {
                        25
                    } else {
                        26 + on
                    }
                }
                2 => 28,
                _ => {
                    let watch = b.observer_face().unwrap();
                    // Side walls project -Y down the sheet. The face opposite
                    // the watched block is the output in all six orientations.
                    29 + match watch[1] {
                        1 => 0,
                        -1 => 2,
                        _ => turn(watch.map(|d| -d)),
                    }
                }
            },
            4287 => 33 + u32::from(face != 0),
            _ => unreachable!(),
        }
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4284 => [194, 145, 138],
        4285 => [188, 151, 102],
        4286 => [105, 104, 110],
        4287 => [208, 119, 84],
        _ => unreachable!(),
    }
}

// Custom packs tint the glaze, timber, casing and bindings through
// existing repeater, plank, dispenser and cloth faces.
pub(crate) fn source(id: u16, face: u32) -> u32 {
    let parent = match id {
        4284 => 93,
        4285 => 5,
        4286 => 23,
        4287 => 35,
        _ => unreachable!(),
    };
    3 * parent
        + if id == 4287 && face != 0 {
            1
        } else {
            face.min(2)
        }
}

fn rotate(turn: u32, x: u32, y: u32) -> (u32, u32) {
    match turn % 4 {
        0 => (x, y),
        1 => (15 - y, x),
        2 => (15 - x, 15 - y),
        _ => (y, 15 - x),
    }
}

fn lamp(on: bool, story: bool, value: usize) -> u32 {
    (match (on, story) {
        (true, true) => [0xb02d37, 0xff5041, 0xffad55, 0xfff4b9],
        (true, false) => [0x9c1914, 0xf32b18, 0xff8021, 0xffff96],
        (false, true) => [0x472137, 0x70273d, 0xa53e4e, 0xcb6159],
        (false, false) => [0x381315, 0x65191b, 0x902222, 0xbb3e31],
    })[value]
}

fn comparator(slot: u32, x: u32, y: u32, story: bool) -> u32 {
    let stone = if story {
        [0x786471, 0xaca0a0, 0xd5c6ba, 0xf5e9d8]
    } else {
        [0x686366, 0x979090, 0xbeb9b5, 0xe0ddd7]
    };
    if (16..20).contains(&slot) {
        // The lower two rows run all the way around the stone foot.
        let low = slot == 16;
        return match y {
            15 => stone[0],
            14 => stone[2 + usize::from((4..10).contains(&x))],
            _ if y < if low { 12 } else { 9 } => {
                let band = y % 3;
                lamp(slot % 2 == 1, story, [1, 2, 1][band as usize])
            }
            13 => 0x513630,
            _ if x.is_multiple_of(2) => 0x97603e,
            _ => 0xde9d59,
        };
    }
    let (x, y) = rotate(slot, x, y);
    let u = x.min(15 - x);
    let edge = u.min(y.min(15 - y));
    if slot < 16 {
        let powered = slot & 8 != 0;
        let front = u >= 6 && (10..14).contains(&y);
        let back = (2..6).contains(&u) && (2..6).contains(&y);
        if front || back {
            let core = if front {
                u == 7 && (11..13).contains(&y)
            } else {
                (3..5).contains(&u) && (3..5).contains(&y)
            };
            return lamp(
                if front { slot & 4 != 0 } else { powered },
                story,
                if core { 3 } else { 1 },
            );
        }
        // Forked trace converging on the adjustable lamp.
        if u >= 7 && y < 10
            || (6..10).contains(&y) && (y - 3..=y - 2).contains(&u)
            || (3..5).contains(&y) && u >= 6
        {
            return lamp(powered, story, if y == 6 { 1 } else { 2 });
        }
    }
    match edge {
        0 => stone[1],
        1 if story => stone[3],
        _ if matches!((x, y), (2..=4, 12) | (10..=12, 8) | (8..=11, 2)) => stone[3],
        _ => stone[2],
    }
}

fn detector(slot: u32, x: u32, y: u32, story: bool) -> u32 {
    let wood = if story {
        [0x654047, 0x935346, 0xb5774c, 0xdba45f, 0xf4ce89]
    } else {
        [0x553922, 0x78502e, 0x996736, 0xbc884a, 0xe3b86e]
    };
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    if slot == 21 || slot == 24 {
        return match (u, y) {
            (_, 10) if slot == 21 => wood[4],
            (_, 11 | 15) if slot == 21 => wood[0],
            (0, _) => wood[1],
            (1, _) => wood[3],
            (_, 12..=14) if slot == 21 => wood[if y == 13 { 1 } else { 2 }],
            (_, _) if y % 4 == 3 => wood[1],
            (_, _) if (x + 3 * y) % 13 < 4 => wood[3],
            _ => wood[2],
        };
    }
    let glass = match (slot, story) {
        (22, false) => [0x997e64, 0xcbb99e, 0xeee6cf, 0xfffdf1],
        (22, true) => [0xb78260, 0xe3b473, 0xffdd97, 0xfff5cc],
        (_, false) => [0x353d6a, 0x485699, 0x687dc2, 0x9eccfa],
        (_, true) => [0x4b396f, 0x5e4d93, 0x8978c2, 0xaec5f4],
    };
    match u.min(v) {
        0 => wood[1],
        1 => wood[3],
        _ => match ((x - 2) % 4, (y - 2) % 4) {
            (0, _) | (_, 0) => glass[0],
            (1, 1) | (1, 2) | (2, 1) if story => glass[3],
            (1, 1) | (2, 1) => glass[3],
            (3, _) | (_, 3) => glass[1],
            _ => glass[2],
        },
    }
}

fn observer(slot: u32, x: u32, y: u32, story: bool) -> u32 {
    let iron = if story {
        [0x272238, 0x443950, 0x60566c, 0x79748b, 0xa09aad, 0xd7d4d0]
    } else {
        [0x202124, 0x353338, 0x515055, 0x68686b, 0x939292, 0xc6c5bf]
    };
    let (x, y) = rotate(slot.saturating_sub(29), x, y);
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    let edge = u.min(v);
    if edge == 0 {
        return iron[1];
    }
    if edge == 1 {
        return iron[if u + v == 3 { 4 } else { 2 }];
    }
    match slot {
        // Square brows and a notched straight mouth on the watching face.
        25 => match (u, y) {
            (3..=5, 5..=7) | (4..=7, 10) | (4, 11) => iron[0],
            (3..=5, 4) | (4..=7, 9) => iron[3],
            (3..=5, 8) | (5..=7, 11) => iron[5],
            (2..=3, 12..=13) | (6..=7, 2) => iron[3],
            _ => iron[4],
        },
        26 | 27 => match (edge, u + v) {
            (6.., 13..) => lamp(slot == 27, story, if edge == 7 { 3 } else { 1 }),
            (4.., 10..) => iron[0],
            (_, 9) => iron[4],
            _ => iron[2],
        },
        28 => match (u, v) {
            (_, 3 | 4) => iron[4],
            (2 | 3, 6..) => iron[1],
            (5.., 6..) => iron[2],
            _ => iron[3],
        },
        _ => {
            let arrow = u >= 7 && (3..10).contains(&y) || (7..12).contains(&y) && u >= y - 4;
            if arrow {
                iron[5]
            } else if edge == 2 || v == 3 {
                iron[2]
            } else {
                iron[3]
            }
        }
    }
}

fn target(slot: u32, x: u32, y: u32, story: bool) -> u32 {
    let straw = if story {
        [0xa75c3d, 0xc4824b, 0xe1ae63, 0xffda8c, 0xffeab9]
    } else {
        [0xa17237, 0xbe9149, 0xe2ba69, 0xf3da97, 0xffedc1]
    };
    let dye = if story {
        [0x9d3443, 0xcc443e, 0xe75c43]
    } else {
        [0x962727, 0xc43528, 0xe14b33]
    };
    let (x, y) = if slot == 33 { (y, x) } else { (x, y) };
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    let edge = u.min(v);
    let strand = ((x / if story { 5 } else { 3 }) + y * 3) % 5;
    // Clipped corners and frays interrupt the painted rings, leaving a
    // complete four-texel centre on all six faces.
    match (edge, u + v) {
        (0, _) => straw[(strand % 2) as usize],
        (1 | 2, 5..) | (4, 9..) | (6.., _) => {
            dye[if edge >= 6 { 1 } else { (strand % 3) as usize }]
        }
        _ if matches!((x, y), (2..=4, 3) | (11..=13, 10) | (6..=8, 14)) => straw[1],
        _ => straw[2 + (strand % 3) as usize],
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for slot in 0..COUNT {
        let (id, face) = match slot {
            0..=15 => (4284, 1),
            16..=17 => (4284, 0),
            18..=20 => (4284, 2),
            21 => (4285, 0),
            22 | 23 => (4285, 1),
            24 => (4285, 2),
            25 => (4286, 0),
            26..=28 => (4286, 2),
            29..=32 => (4286, 1),
            33 => (4287, 0),
            _ => (4287, 1),
        };
        let parent = source(id, face);
        let look = builtin(pack, parent / 3, face);
        let story = look == Some(Look::Storybook);
        for y in 0..16 {
            for x in 0..16 {
                let rgb = match id {
                    4284 => comparator(slot, x, y, story),
                    4285 => detector(slot, x, y, story),
                    4286 => observer(slot, x, y, story),
                    _ => target(slot, x, y, story),
                };
                let [_, r, g, b] = rgb.to_be_bytes();
                let mut color = Rgba([r, g, b, 255]);
                if look.is_none() {
                    let wash = pack[(parent % 16 * 16 + x, parent / 16 * 16 + y)];
                    let base = super::pixel(parent / 3, face, x, y);
                    for c in 0..3 {
                        let delta = i32::from(wash[c]) - i32::from(base[c]);
                        color[c] = (i32::from(color[c]) + delta * i32::from(wash[3]) / 1020)
                            .clamp(0, 255) as u8;
                    }
                }
                art[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = color;
            }
        }
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{face_index, face_tile, part_face, tile_index, visual_parts};

    #[test]
    fn sensor_faces_and_lamps_follow_all_six_world_directions() {
        for (axis, positive, arrow) in [
            (0, true, 3),
            (0, false, 1),
            (1, true, 0),
            (1, false, 2),
            (2, true, 2),
            (2, false, 0),
        ] {
            let mut watch = [0; 3];
            watch[axis] = if positive { 1 } else { -1 };
            for on in [false, true] {
                let observer = Block::observer(watch, on);
                let slot = |axis, side| {
                    index(tile_index(face_tile(
                        observer,
                        face_index(observer, axis, side),
                    )))
                    .unwrap()
                };
                assert_eq!(slot(axis, positive), 25);
                assert_eq!(slot(axis, !positive), 26 + u32::from(on));
                for high in [true, false] {
                    assert_eq!(slot(if axis == 1 { 2 } else { 1 }, high), 29 + arrow);
                    assert_eq!(slot(if axis == 0 { 2 } else { 0 }, high), 28);
                }
                if axis == 1 {
                    continue;
                }
                for subtract in [false, true] {
                    let b = Block::comparator(watch, subtract, on);
                    let shape = rustcraft_voxel::shape::item(b);
                    let parts = visual_parts(b, &shape);
                    assert_eq!(parts.len(), 7);
                    assert_eq!(parts[0], shape.parts()[0]);
                    for (i, pair) in parts[1..].as_chunks::<2>().0.iter().enumerate() {
                        let front = i == 2;
                        let head = pair[1];
                        let center = i32::from(head.min[axis]) + 2;
                        assert_eq!((center - 8) * watch[axis], if front { 4 } else { -4 });
                        assert_eq!(head.min[1], pair[0].max[1]);
                        assert_eq!(head.max[1], if front && !subtract { 7 } else { 10 });
                        let tile = selector(b, part_face(b, &head, 0, true));
                        assert_eq!(
                            index(tile),
                            Some(if front {
                                16 + u32::from(subtract)
                            } else {
                                18 + u32::from(on)
                            })
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn sensor_pixels_preserve_mode_power_and_bullseye_in_both_looks() {
        for look in Look::ALL {
            let art = sheet(&look.terrain());
            let pixel = |b, face, x: u32, y: u32| {
                let slot = index(selector(b, face)).unwrap();
                art[(slot % 16 * 16 + x, slot / 16 * 16 + y)].0
            };
            for &b in Block::ALL {
                match b.launch_id() {
                    4284 => {
                        let [dx, _, dz] = b.comparator_output_face().unwrap();
                        let at = |x: i32, z: i32| pixel(b, 1, (8 + x) as u32, (8 + z) as u32);
                        assert_eq!(at(4 * dx, 4 * dz)[0] > 230, b.comparator_subtracts());
                        assert_eq!(
                            at(-4 * dx + 4 * dz, -4 * dz + 4 * dx)[0] > 230,
                            b.sensor_power() > 0
                        );
                        assert_eq!(at(0, 0)[0] > 230, b.sensor_power() > 0);
                    }
                    4285 => {
                        let [r, _, blue, _] = pixel(b, 1, 3, 3);
                        assert_eq!(blue > r, b.daylight_inverted());
                    }
                    4286 => {
                        let watch = b.observer_face().unwrap();
                        let port = if watch.contains(&1) { 3 } else { 0 };
                        assert_eq!(pixel(b, port, 7, 7)[0] > 230, b.sensor_power() > 0);
                    }
                    4287 => {
                        for face in 0..3 {
                            for x in 6..10 {
                                let [r, g, _, a] = pixel(b, face, x, 7);
                                assert!(r > 2 * g && a == 255);
                            }
                            assert!(pixel(b, face, 5, 7)[1] > 128);
                        }
                    }
                    _ => (),
                }
            }
        }
    }
}
