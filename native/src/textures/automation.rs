//! The service plate closes the bottom and back. A small arrow, a pair
//! of jaws or the edge of the grid marks the direction of delivery.
#[cfg(test)]
use super::Look;
use super::{Rgba, RgbaImage, is_original_face};
use rustcraft_voxel::Automation;

pub(crate) const FIRST: u32 = 3689;
pub(crate) const TOP: u32 = 3392;
pub(crate) const HEIGHT: u32 = 64;
const DROPPER: u16 = 4377;
const CRAFTER: u16 = 4378;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST)
        .filter(|s| matches!(s, 0..=12 | 16..=62))
}

pub(crate) fn source(id: u16, face: u32) -> u32 {
    let parent = match (id, face) {
        (DROPPER, _) => 4,
        (CRAFTER, 1) => 58,
        (CRAFTER, _) => 42,
        _ => unreachable!(),
    };
    parent * 3
        + if id == DROPPER && face == 1 {
            2
        } else {
            face.min(2)
        }
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        DROPPER => [120, 118, 118],
        CRAFTER => [180, 123, 76],
        _ => unreachable!(),
    }
}

pub(crate) fn face(pose: Automation, axis: usize, positive: bool) -> u32 {
    let sign = if positive { 1 } else { -1 };
    match (sign * pose.front[axis], sign * pose.top[axis]) {
        (1, _) => 0,
        (_, 1) => 1,
        (0, 0) => 2,
        _ => 3,
    }
}

// Project a tangent into the same UV basis as block_uv in voxel.wgsl.
// Wall U runs east or south, wall V runs down, horizontal V runs south.
pub(super) fn turn([x, y, z]: [i32; 3], horizontal: bool) -> u32 {
    match if horizontal { [x, z] } else { [x + z, -y] } {
        [0, -1] => 0,
        [1, 0] => 1,
        [0, 1] => 2,
        [-1, 0] => 3,
        _ => unreachable!(),
    }
}

pub(crate) fn selector(id: u16, pose: Automation, face: u32) -> u32 {
    let power = u32::from(pose.triggered);
    let phase = power + 2 * u32::from(pose.crafting);
    let vertical = pose.front[1] != 0;
    FIRST
        + match (id, face) {
            (DROPPER, 0) => 2 * u32::from(vertical) + power,
            (DROPPER, 1 | 2) => 4 + power * 4 + turn(pose.front, face == 1 && !vertical),
            (DROPPER, 3) => 12,
            (CRAFTER, 0) => 16 + phase * 4 + turn(pose.top, vertical),
            (CRAFTER, 1) => 32 + phase * 4 + turn(pose.front, !vertical),
            (CRAFTER, 2) => 48 + power * 4 + turn(pose.front, false),
            (CRAFTER, 3) => 56,
            _ => unreachable!(),
        }
}

// Rotate the painted panels after selecting the state. Power and the
// crafting pulse are independent, even while the jaws are still open.
fn panel(slot: u32) -> u32 {
    match slot {
        0..=3 => 11 + slot / 2 + 16 * (slot % 2),
        4..=7 => 13,
        8..=11 => 29,
        12 => 14,
        16..=55 => 16 + (slot - 16) / 4,
        56 => 26,
        _ => unreachable!(),
    }
}

// Closed piston sides share the upright terrain tile. Keep just the
// other three rotations of each in the spare slots after the crafter.
// Rotate the pack's actual pixels so custom lettering travels as well.
const COLLARS: u32 = 57;
pub(crate) fn collar(id: u16, front: [i32; 3], horizontal: bool) -> u32 {
    let n = turn(front, horizontal);
    if n == 0 {
        u32::from(id) * 3
    } else {
        FIRST + COLLARS + 3 * u32::from(id == 29) + n - 1
    }
}

fn panel_uv(turn: u32, x: u32, y: u32) -> (u32, u32) {
    match turn {
        1 => (y, 15 - x),
        2 => (15 - x, 15 - y),
        3 => (15 - y, x),
        _ => (x, y),
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let mut art = RgbaImage::new(256, HEIGHT);
    for slot in (0..=12).chain(16..=56) {
        let (id, face, turn) = match slot {
            0..=3 => (DROPPER, 0, 0),
            4..=11 => (DROPPER, 2, slot % 4),
            12 => (DROPPER, 3, 0),
            16..=31 => (CRAFTER, 0, slot % 4),
            32..=47 => (CRAFTER, 1, slot % 4),
            48..=55 => (CRAFTER, 2, slot % 4),
            _ => (CRAFTER, 3, 0),
        };
        let parent = source(id, face);
        let look = is_original_face(pack, parent / 3, parent % 3);

        let painting = panel(slot);
        for x in 0..16 {
            for y in 0..16 {
                let (u, v) = panel_uv(turn, x, y);

                let [r, g, b] = super::MACHINERY.opaque(painting, u, v);
                let mut color = Rgba([r, g, b, 255]);
                if !look {
                    let edit = pack[(parent % 16 * 16 + u, parent / 16 * 16 + v)];
                    let base = super::pixel(parent / 3, parent % 3, u, v);
                    for c in 0..3 {
                        let delta = (i32::from(edit[c]) - i32::from(base[c])) * i32::from(edit[3])
                            / (4 * 255);
                        color[c] = (i32::from(color[c]) + delta).clamp(0, 255) as u8;
                    }
                }
                art[(slot % 16 * 16 + x, slot / 16 * 16 + y)] = color;
            }
        }
    }
    for id in [33_u16, 29] {
        let tile = u32::from(id) * 3;
        for front in [[1, 0, 0], [0, -1, 0], [-1, 0, 0]] {
            let rotation = turn(front, false);
            let slot = collar(id, front, false) - FIRST;
            for y in 0..16 {
                for x in 0..16 {
                    let (u, v) = panel_uv(rotation, x, y);
                    art[(slot % 16 * 16 + x, slot / 16 * 16 + y)] =
                        pack[(tile % 16 * 16 + u, tile / 16 * 16 + v)];
                }
            }
        }
    }
    art
}

#[test]
fn automation_arrows_point_to_the_exit_and_the_jaws_open_towards_the_grid() {
    use rustcraft_voxel::Block;
    for look in Look::ALL {
        let art = sheet(&look.terrain());
        for &block in Block::ALL {
            let Some(pose) = block.automation() else {
                continue;
            };
            for axis in 0..3 {
                for positive in [false, true] {
                    let panel = face(pose, axis, positive);
                    if panel == 3 || panel == 0 && block.launch_id() == DROPPER {
                        continue;
                    }
                    let slot = index(selector(block.launch_id(), pose, panel)).unwrap();
                    let [x, y, z] = if panel == 0 { pose.top } else { pose.front };
                    let [du, dv] = match axis {
                        0 => [z, -y],
                        1 => [x, z],
                        _ => [x, -y],
                    };
                    let radius = if panel == 1 && block.launch_id() == CRAFTER {
                        6
                    } else {
                        4
                    };
                    let brightness = |offset| {
                        let u = (7 + du * offset) as u32;
                        let v = (7 + dv * offset) as u32;
                        let [r, g, b, a] = art[(slot % 16 * 16 + u, slot / 16 * 16 + v)].0;
                        assert_eq!(a, 255);
                        u32::from(r) + u32::from(g) + u32::from(b)
                    };
                    assert!(
                        brightness(radius) > brightness(-radius),
                        "{block:?} {panel} {slot}"
                    );
                }
            }
        }
    }
}

#[test]
fn pack_marks_on_the_piston_lip_follow_the_stroke_on_every_side() {
    use glam::IVec3;
    let mut atlas = Look::Classic.terrain();
    for id in [29u32, 33] {
        let tile = id * 3;
        for x in 0..16 {
            atlas[(tile % 16 * 16 + x, tile / 16 * 16)] = Rgba([id as u8, 185, 237, 189]);
        }
    }
    let bank = sheet(&atlas);
    for id in [29u16, 33] {
        for d in [
            IVec3::X,
            IVec3::Y,
            IVec3::Z,
            -IVec3::X,
            -IVec3::Y,
            -IVec3::Z,
        ] {
            for axis in 0..3 {
                if d[axis] != 0 {
                    continue;
                }
                let tile = collar(id, d.to_array(), axis == 1);
                let (art, n) = if let Some(s) = index(tile) {
                    (&bank, s)
                } else {
                    (&atlas, tile)
                };
                let [du, dv] = match axis {
                    0 => [d.z, -d.y],
                    1 => [d.x, d.z],
                    _ => [d.x, -d.y],
                };
                let uv = |v: i32| match v {
                    1 => 15,
                    -1 => 0,
                    _ => 7,
                };
                let ink = |u, v| art[(n % 16 * 16 + uv(u), n / 16 * 16 + uv(v))];
                let expected = Rgba([id as u8, 185, 237, 189]);
                assert_eq!(ink(du, dv), expected, "{id}, {axis}, {d}");
                assert_ne!(ink(-du, -dv), expected);
            }
        }
    }
}
