//! Tide pools in dark shale. The four-frame groups advance together in
//! voxel.wgsl. The input stripe and its top track are keyed to the same face.
use super::{Look, Rgba, RgbaImage, builtin};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 3337;
pub(crate) const TOP: u32 = 3040;
pub(crate) const HEIGHT: u32 = 64;
pub(crate) const SOURCE: u32 = 49 * 3;

pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&i| i < HEIGHT)
}

pub(crate) fn selector(b: Block, face: u32) -> u32 {
    let active = u32::from(b.sculk_active());
    let phase = if active != 0 {
        1
    } else if b.mining_state() != b {
        2
    } else {
        0
    };
    let slot = match (b.launch_id(), face) {
        (4334, _) => 4,
        (4331, 2) => 19,
        (4331, _) => 36 + 4 * face + 8 * active,
        (4333, 0 | 1) => 20 + 4 * face + 8 * active,
        (4329, 0) => 52 + phase,
        (4329, 1) => {
            let turn = match b.sculk_input().unwrap() {
                [0, 0, -1] => 0,
                [1, 0, 0] => 1,
                [0, 0, 1] => 2,
                _ => 3,
            };
            56 + turn + 4 * active
        }
        (4332, 1) => 16 + active,
        (4329, 2) | (4332, 0) => [8, 12, 18][phase as usize],
        // Including the underside of both sensors and the shrieker.
        _ => 0,
    };
    FIRST + slot
}

type Ink = [u8; 3];

struct Inks {
    sea: [Ink; 8],
    shell: [Ink; 5],
    crystal: [Ink; 5],
    story: bool,
}

impl Inks {
    fn new(story: bool) -> Self {
        if story {
            Self {
                sea: [
                    [12, 14, 39],
                    [19, 25, 53],
                    [21, 41, 65],
                    [21, 64, 84],
                    [24, 101, 116],
                    [36, 168, 169],
                    [112, 236, 209],
                    [218, 255, 232],
                ],
                shell: [
                    [66, 74, 97],
                    [101, 116, 126],
                    [158, 163, 146],
                    [213, 204, 158],
                    [255, 239, 195],
                ],
                crystal: [
                    [69, 35, 111],
                    [119, 61, 165],
                    [184, 107, 219],
                    [240, 167, 246],
                    [255, 226, 245],
                ],
                story,
            }
        } else {
            Self {
                sea: [
                    [4, 11, 22],
                    [7, 22, 33],
                    [10, 34, 45],
                    [9, 52, 66],
                    [9, 85, 101],
                    [14, 148, 168],
                    [45, 220, 230],
                    [177, 255, 244],
                ],
                shell: [
                    [49, 68, 82],
                    [96, 111, 113],
                    [149, 156, 134],
                    [194, 197, 164],
                    [238, 234, 193],
                ],
                crystal: [
                    [57, 36, 101],
                    [110, 70, 174],
                    [162, 116, 218],
                    [216, 171, 247],
                    [255, 229, 254],
                ],
                story,
            }
        }
    }

    // Two staggered chains of light, each with a split halo. Fold the
    // drawing at the seam so that both chains continue across a wall.
    fn pool(&self, x: u32, y: u32, frame: u32) -> Ink {
        let mut level = ((x + y / 2 + 2 * (y / 4)) / 3 + y / 3) % 2;
        for (i, (a, b)) in [(2u32, 3u32), (10, 1), (7, 7), (14, 9), (3, 13), (11, 14)]
            .into_iter()
            .enumerate()
        {
            let dx = x.abs_diff(a);
            let dy = y.abs_diff(b);
            let r = dx.min(16 - dx) + dy.min(16 - dy);
            let pulse = [0, 1, 2, 1][(i + frame as usize) % 4];
            level = level.max(match r {
                0 => 3 + pulse,
                1 if x == a + 1 || y == b + 1 => 3,
                1 => 2,
                2 if self.story => 2,
                _ => 0,
            });
        }
        self.sea[level as usize]
    }

    fn vein(&self, x: u32, y: u32, frame: u32) -> Option<Ink> {
        let bend = [3, 3, 4, 4, 5, 7, 8, 8, 9, 10, 11, 11, 12, 12, 13, 13];
        let r = x
            .abs_diff(bend[y as usize])
            .min(y.abs_diff(15 - bend[x as usize]));
        let bud = [(3, 3), (11, 3), (7, 8), (13, 12), (4, 13)]
            .iter()
            .map(|&(a, b)| x.abs_diff(a) + y.abs_diff(b))
            .min()
            .unwrap();
        if bud == 0 {
            return Some(self.sea[[4, 5, 6, 5][(frame + y) as usize % 4]]);
        }
        if bud == 1 {
            return Some(self.sea[3]);
        }
        if r <= 1 || bud <= 2 {
            return Some(self.pool(x, y, frame));
        }
        (r == 2 && (x + 2 * y) % 5 < 3).then_some(self.sea[0])
    }

    fn sensor(&self, x: u32, y: u32, phase: u32, frame: u32, input: bool) -> Ink {
        let u = x.min(15 - x);
        let pulse = [0, 1, 2, 1][frame as usize];
        if y < 8 {
            // Only the calibrated model has a central prism.
            if u >= 5 {
                return self.crystal[match (x, y) {
                    (6..=8, 0..=2) | (6, 3) => 4,
                    (5, _) | (6, 4..) | (_, 0..=1) => 3,
                    (9.., _) => 1,
                    _ => 2,
                }];
            }
            let glow = match phase {
                1 => {
                    if y.abs_diff(2 * frame) <= 2 {
                        7
                    } else {
                        5
                    }
                }
                2 => 2,
                _ => {
                    if y <= 2 {
                        3 + pulse
                    } else {
                        2
                    }
                }
            };
            return self.sea[glow + usize::from(glow < 7 && x.is_multiple_of(2))];
        }
        if input && u >= 6 {
            return self.crystal[if u == 6 {
                0
            } else if x == 7 {
                4
            } else {
                2
            }];
        }
        if y == 8 || (y == 9 && u == 3) {
            return self.sea[match phase {
                1 => 6,
                2 => 1,
                _ => 3,
            }];
        }
        self.pool(x, y, frame)
    }

    fn crown(&self, x: u32, y: u32, active: bool, turn: Option<u32>) -> Ink {
        let (u, v) = (x.min(15 - x), y.min(15 - y));
        if let Some(turn) = turn {
            let (cross, along) = match turn {
                0 => (x, y),
                1 => (y, 15 - x),
                2 => (x, 15 - y),
                _ => (y, x),
            };
            if u.min(v) >= 5 {
                return self.crystal[if x + y < 14 {
                    4
                } else if x > y {
                    3
                } else {
                    2
                }];
            }
            if (6..=9).contains(&cross) && along < 5 {
                return self.crystal[if cross == 7 {
                    4
                } else if cross == 8 {
                    2
                } else {
                    0
                }];
            }
        }
        self.sea[match (u, v) {
            (2..=4, 2..=4) => {
                if active {
                    7
                } else {
                    4
                }
            }
            _ if u.abs_diff(v) == 0 && u >= 4 => {
                if active {
                    6
                } else {
                    3
                }
            }
            _ if u.min(v) == 0 => 2,
            _ if u + v >= 12 => {
                if active {
                    5
                } else {
                    1
                }
            }
            _ => {
                if active {
                    4
                } else {
                    3
                }
            }
        }]
    }

    fn mouth(&self, x: u32, y: u32, frame: u32, active: bool, top: bool) -> Ink {
        let (u, v) = (x.min(15 - x), y.min(15 - y));
        if !top {
            if y < 8 || (u == 4 && y < 12) || (u == 5 && y == 8) {
                return self.shell[match (u, y) {
                    (_, 0..=1) | (2, 2..=5) => 4,
                    (3, _) | (_, 8) => 3,
                    (4, _) | (_, 6..=7) => 1,
                    _ => 2,
                }];
            }
            if y == 9 && active {
                return self.sea[5 + frame as usize % 3];
            }
            return self.pool(x, y, frame);
        }
        if (1..=4).contains(&u) && (1..=4).contains(&v) {
            return self.shell[if u.min(v) == 1 { 2 } else { 4 }];
        }
        if u.min(v) < 3 {
            return self.sea[2];
        }
        let r = u + v;
        let arc = match frame {
            0 => x < 8,
            1 => y < 8,
            2 => x >= 8,
            _ => y >= 8,
        };
        if active && u.min(v) == 6 - frame {
            return self.sea[7];
        }
        if (8..=12).contains(&r) && (arc || r == 10) {
            return self.sea[if active { 6 } else { 4 }];
        }
        self.sea[0]
    }

    fn pixel(&self, slot: u32, x: u32, y: u32) -> Option<Ink> {
        let frame = slot % 4;
        let u = x.min(15 - x);
        let v = y.min(15 - y);
        Some(match slot {
            0..=3 => self.pool(x, y, frame),
            4..=7 => return self.vein(x, y, frame),
            8..=15 => self.sensor(x, y, u32::from(slot >= 12), frame, false),
            16 | 17 => self.crown(x, y, slot == 17, None),
            18 => self.sensor(x, y, 2, 0, false),
            19 => {
                self.shell[if u.min(v) == 0 {
                    1
                } else {
                    2 + ((x / 3 + y / 3) % 2) as usize
                }]
            }
            20..=35 => self.mouth(x, y, frame, slot >= 28, slot % 8 < 4),
            36..=39 | 44..=47 => {
                let lip = [6, 7, 8, 8, 10, 9, 7, 6][u as usize];
                if y >= lip {
                    self.shell[if y == lip || y == 15 {
                        1
                    } else if u == 4 {
                        0
                    } else if y < lip + 3 {
                        3
                    } else {
                        2
                    }]
                } else if slot >= 44 && (y == frame + 1 || y == lip - 1) {
                    self.sea[6]
                } else {
                    self.pool(x, y, frame)
                }
            }
            40..=43 | 48..=51 => {
                if slot >= 48 && (u.min(v) == frame + 1 || u + v >= 12) {
                    self.sea[7]
                } else if u + v == 8 {
                    self.sea[5]
                } else {
                    self.pool(x, y, frame)
                }
            }
            52..=54 => self.sensor(x, y, slot - 52, 0, true),
            56..=63 => self.crown(x, y, slot >= 60, Some(frame)),
            _ => return None,
        })
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let look = builtin(pack, SOURCE / 3, 0);
    let inks = Inks::new(look == Some(Look::Storybook));
    RgbaImage::from_fn(256, HEIGHT, |x, y| {
        let slot = x / 16 + y / 16 * 16;
        let (u, v) = (x % 16, y % 16);
        let Some(mut ink) = inks.pixel(slot, u, v) else {
            return Rgba([0; 4]);
        };
        if look.is_none() {
            let tint = pack[(SOURCE % 16 * 16 + u, SOURCE / 16 * 16 + v)];
            let base = super::pixel(SOURCE / 3, 0, u, v);
            for c in 0..3 {
                let delta =
                    (i32::from(tint[c]) - i32::from(base[c])) * i32::from(tint[3]) / (4 * 255);
                ink[c] = (i32::from(ink[c]) + delta).clamp(0, 255) as u8;
            }
        }
        let [r, g, b] = ink;
        Rgba([r, g, b, 255])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{face_index, face_tile, tile_index};

    #[test]
    fn sculk_inputs_track_the_stripe_in_both_looks() {
        let mut art = Vec::new();
        for look in Look::ALL {
            let sheet = sheet(&look.terrain());
            assert_eq!(sheet.dimensions(), (256, 64));
            for group in [0, 4, 8, 12, 20, 24, 28, 32, 36, 40, 44, 48] {
                let frame = |i: u32| {
                    image::imageops::crop_imm(
                        &sheet,
                        (group + i) % 16 * 16,
                        (group + i) / 16 * 16,
                        16,
                        16,
                    )
                    .to_image()
                };
                for i in 0..4 {
                    assert_ne!(frame(i), frame((i + 1) % 4), "group {group} frame {i}");
                    let n = frame(i).pixels().filter(|p| p[3] > 0).count();
                    assert!(if group == 4 {
                        (70..210).contains(&n)
                    } else {
                        n == 256
                    });
                }
            }
            for &b in Block::ALL.iter().filter(|b| b.launch_id() == 4329) {
                let target = b.sculk_input().unwrap();
                let cap = index(tile_index(face_tile(b, 1))).unwrap();
                for (axis, positive, x, y) in [
                    (0, true, 15, 7),
                    (0, false, 0, 7),
                    (2, true, 7, 15),
                    (2, false, 7, 0),
                ] {
                    let input = target[axis] == if positive { 1 } else { -1 };
                    let side = face_index(b, axis, positive);
                    assert_eq!(side == 0, input);
                    let tile = index(tile_index(face_tile(b, side))).unwrap();
                    for (i, u, v) in [(tile, 7, 11), (cap, x, y)] {
                        let [r, g, _, _] = sheet[(i % 16 * 16 + u, i / 16 * 16 + v)].0;
                        assert_eq!(r > g, input, "{b:?} {i} {u} {v}");
                    }
                }
            }
            art.push(sheet);
        }
        assert_ne!(art[0], art[1]);
        assert_eq!(index(FIRST - 1), None);
        assert_eq!(index(FIRST + HEIGHT), None);
    }
}
