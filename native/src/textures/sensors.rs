//! Sensor faces on the world grid. Arrows point to the output. Light
//! detector strength and target pulses change the circuit, not the paint.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};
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

fn lamp(on: bool, value: usize) -> u32 {
    (match on {
        true => [0xb31121, 0xf21a26, 0xff3b3d, 0xffb88d],

        false => [0x320d16, 0x4d111b, 0x6a121e, 0x98222b],
    })[value]
}

fn comparator(slot: u32, x: u32, y: u32) -> u32 {
    let stone = [0x716769, 0x9c9694, 0xc7c1b8, 0xdfdcd1];
    if (16..20).contains(&slot) {
        // Lower two rows are the quartz plate. Front and rear stems
        // meet the lamp at three, five and six texels above the floor.
        let joint = match slot {
            16 => 13,
            17 => 11,
            _ => 10,
        };
        return match y {
            15 => stone[0],
            14 => stone[2 + usize::from((4..10).contains(&x))],
            _ if y < joint => lamp(
                slot % 2 == 1,
                if y + 1 == joint {
                    1
                } else {
                    2 + usize::from(x % 2 == 1)
                },
            ),
            13 => 0x633a2a,
            _ if x.is_multiple_of(2) => 0x8e5f3a,
            _ => 0xba834a,
        };
    }
    let (x, y) = rotate(slot, x, y);
    let u = x.min(15 - x);
    let edge = u.min(y.min(15 - y));
    if slot < 16 {
        let powered = slot & 8 != 0;
        let front = u == 7 && (11..13).contains(&y);
        let back = (3..5).contains(&u) && (3..5).contains(&y);
        if front || back {
            return lamp(
                if front { slot & 4 != 0 } else { powered },
                if x % 2 == 1 && y % 2 == 1 { 2 } else { 3 },
            );
        }
        // Separate leads run from the output to two redstone pins.
        if u == 7 && (7..=14).contains(&y)
            || (4..=8).contains(&y) && u == y - 1
            || u == 4 && (2..=5).contains(&y)
        {
            return lamp(powered, if y % 3 == 1 { 1 } else { 2 });
        }
        if u >= 6 && (10..=13).contains(&y) || (2..6).contains(&u) && (2..6).contains(&y) {
            return stone[1];
        }
    }
    match edge {
        0 => stone[1],
        _ if matches!(
            (x, y),
            (1..=4, 11) | (10..=13, 8) | (7..=10, 2) | (4..=6, 13)
        ) =>
        {
            stone[3]
        }
        _ => stone[2],
    }
}

// Daylight cells, observer faces and straw targets. Four arrow poses
// turn one drawing. Signal changes affect only the output, and the two
// target faces keep their rings lined up as the straw grain changes.
fn surface(slot: u32, x: u32, y: u32) -> [u8; 3] {
    static ART: super::Sheet =
        super::Sheet::new(include_bytes!("../../assets/classic/signals.png"), 4, 3);
    match slot {
        0..=20 => {
            let [_, r, g, b] = comparator(slot, x, y).to_be_bytes();
            [r, g, b]
        }
        21..=28 => ART.opaque(slot - 21, x, y),
        29..=32 => {
            let (u, v) = rotate(slot - 29, x, y);
            ART.opaque(8, u, v)
        }
        _ => ART.opaque(slot - 24, x, y),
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
        let look = is_original_face(pack, parent / 3, face);

        for y in 0..16 {
            for x in 0..16 {
                let [r, g, b] = surface(slot, x, y);

                let mut color = Rgba([r, g, b, 255]);
                if !look {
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
                        let center = i32::from(head.min[axis]) + 1;
                        assert_eq!(head.max[axis] - head.min[axis], 2);
                        assert_eq!((center - 8) * watch[axis], if front { 4 } else { -4 });
                        assert_eq!(head.min[1], pair[0].max[1]);
                        assert_eq!(
                            head.max[1],
                            if !front {
                                8
                            } else if subtract {
                                7
                            } else {
                                5
                            }
                        );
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
    fn sensor_pixels_preserve_mode_power_and_bullseye() {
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
                            for y in 0..16 {
                                for x in 0..16 {
                                    let [r, g, _, a] = pixel(b, face, x, y);
                                    assert_eq!(a, 255);
                                    let edge = x.min(y).min(15 - x).min(15 - y);
                                    assert_eq!(
                                        u16::from(r) > 2 * u16::from(g),
                                        matches!(edge, 1 | 4 | 7),
                                        "{x},{y}"
                                    );
                                }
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
