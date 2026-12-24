//! Four machine surfaces. The inset service plate closes both the bottom
//! and the back. All arrowheads point at the edge nearest the outlet.
use super::{Look, Rgba, RgbaImage, builtin};
use rustcraft_voxel::Automation;

pub(crate) const FIRST: u32 = 3689;
pub(crate) const TOP: u32 = 3392;
pub(crate) const HEIGHT: u32 = 64;
const DROPPER: u16 = 4377;
const CRAFTER: u16 = 4378;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST)
        .filter(|s| matches!(s, 0..=12 | 16..=56))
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
        DROPPER => [105, 125, 141],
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

// Recess, slate to nickel, dark wood to brass, ruby lens and hot enamel.
const CLASSIC: [u32; 16] = [
    0x0f141e, 0x242e3c, 0x39495d, 0x55687a, 0x778c99, 0xa6b8be, 0xd9e2d9, 0x472623, 0x72402c,
    0x9d5d33, 0xcf873f, 0xf6bb64, 0x701f2e, 0xf34332, 0xff9a39, 0xfff6a8,
];
const STORY: [u32; 16] = [
    0x18122b, 0x302847, 0x465076, 0x536d90, 0x729caf, 0x95c9cc, 0xe0f7de, 0x52203a, 0x833a42,
    0xbf5740, 0xe48548, 0xffcd7c, 0x8e1940, 0xff4757, 0xffad40, 0xffffc8,
];

fn paint(slot: u32, x: u32, y: u32, story: bool) -> usize {
    let u = x.min(15 - x);
    let v = y.min(15 - y);
    let crafter = slot >= 16;
    let power = match slot {
        0..=3 => slot % 2 == 1,
        4..=11 => slot >= 8,
        16..=55 => slot & 4 != 0,
        _ => false,
    };
    let working = matches!(slot, 24..=31 | 40..=47);
    let signal = if power { 13 } else { 12 };
    let lamp = if power { 15 } else { 7 };
    // Clipped steel braces and recessed fasteners wrap the four corners.
    if u.min(v) == 0 {
        return if u + v < 3 {
            1
        } else if crafter {
            7
        } else {
            2
        };
    }
    if u + v <= 5 {
        return match (u, v) {
            (2, 2) => 1,
            (1, 1) => 6,
            (_, 1) | (1, _) => 4,
            _ => 3,
        };
    }
    if matches!(slot, 32..=47) && matches!((u, y), (7, 1..=2) | (6, 2)) {
        return if power { 15 } else { 6 };
    }
    if u.min(v) == 1 {
        return if crafter { 10 } else { 5 };
    }
    if u.min(v) == 2 {
        return if crafter { 8 } else { 3 };
    }
    // Broader color clusters on the Storybook castings.
    let steel = match (x / 3 + y / 4, story) {
        (2 | 5, false) | (2..=3, true) => 5,
        _ => 4,
    };
    match slot {
        // Horizontal outlet with two shutter eyes and a scooped mouth.
        0 | 1 => match (u, y) {
            (4..=5, 4) => 2,
            (4..=5, 5..=6) => lamp,
            (3..=6, 4..=6) => 1,
            (4..=5, 7) => 6,
            (4.., 9..=10) | (6.., 11) | (4, 8) => 0,
            (5.., 8) => 2,
            (4..=5, 11) | (6.., 12) => 6,
            (7, 3..=4) => signal,
            _ => steel,
        },
        // A square, bevelled chute on a vertical output.
        2 | 3 => match u.min(v) {
            3 if u + v > 8 => signal,
            3 => steel,
            4 => 2,
            _ => 0,
        },
        // The drive rail and an enamel chevron. Power also fills the rail.
        4..=11 | 48..=55 => match (u, y) {
            (7, 3..=5) | (6, 4..=6) | (5, 5..=7) | (4, 6..=8) => {
                if crafter {
                    11
                } else {
                    6
                }
            }
            (5.., 8..=9) => signal,
            (6.., 10) => lamp,
            (4.., 4..=10) => 1,
            (6.., 11..=12) => {
                if power {
                    13
                } else {
                    2
                }
            }
            _ if crafter => {
                if u == 3 {
                    9
                } else {
                    8
                }
            }
            _ => steel,
        },
        // The maintenance hatch has a four-way keyway and no orientation.
        12 | 56 => match (u.min(v), u.max(v)) {
            (3, _) => {
                if crafter {
                    9
                } else {
                    steel
                }
            }
            (4, _) => 1,
            (5.., 7) => 2,
            _ => 5,
        },
        // Paired brass jaws open for the crafting pulse.
        16..=31 => match (u, y) {
            (4..=5, 4..=5) => lamp,
            (3..=6, 3..=6) => signal,
            (4.., 7..=11) if working => {
                if y == 11 {
                    14
                } else {
                    0
                }
            }
            (4.., 9) => 0,
            (4.., 8 | 10) => 11,
            (4.., 7 | 11) => 9,
            (4.., 12) => 2,
            (7, 3..=6) => 6,
            _ => 3,
        },
        // Nine independent inlays. The pointer crosses the rim at the
        // delivery edge so a sideways machine still reads from above.
        32..=47 => match (u, y) {
            (7, 3) => lamp,
            (6, 3) => signal,
            (_, 3) | (3, _) => 7,
            _ if (x - 4) % 3 == 2 || (y - 4) % 3 == 2 => {
                if working {
                    14
                } else {
                    7
                }
            }
            _ if working => 15,
            _ if (y - 4).is_multiple_of(3) => 11,
            _ => 10,
        },
        _ => unreachable!(),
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
        let look = builtin(pack, parent / 3, parent % 3);
        let story = look == Some(Look::Storybook);
        let palette = if story { STORY } else { CLASSIC };
        for x in 0..16 {
            for y in 0..16 {
                let (u, v) = match turn {
                    1 => (y, 15 - x),
                    2 => (15 - x, 15 - y),
                    3 => (15 - y, x),
                    _ => (x, y),
                };
                let [_, r, g, b] = palette[paint(slot, u, v, story)].to_be_bytes();
                let mut color = Rgba([r, g, b, 255]);
                if look.is_none() {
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
