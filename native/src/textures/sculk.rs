//! Tide pools in dark shale. The four-frame groups advance together in
//! voxel.wgsl. The input stripe and its top track are keyed to the same face.
use super::{Rgba, RgbaImage, is_original_face};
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
        (4333, 3) => 55, // upper surfaces of the bone hooks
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

// Four-frame strips for the floor, creeping film, feelers, throats and
// blooms. The final row contains the calibrated drum's rotated inputs.
static ART: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/sculk.png"), 16, 4);

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let look = is_original_face(pack, SOURCE / 3, 0);
    RgbaImage::from_fn(256, HEIGHT, |x, y| {
        let slot = x / 16 + y / 16 * 16;
        let (u, v) = (x % 16, y % 16);
        let Some(mut ink) = ART.cutout(slot, u, v) else {
            return Rgba([0; 4]);
        };
        if !look {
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
    fn vein_filaments_join_across_floors_and_turned_walls_without_flickering() {
        for frame in 4..8 {
            let filled = |x, y| ART.cutout(frame, x, y).is_some();
            for n in 0..16 {
                let edge = filled(n, 0);
                assert_eq!(filled(n, 15), edge);
                assert_eq!(filled(0, n), edge);
                assert_eq!(filled(15, n), edge);
                assert_eq!(filled(15 - n, 0), edge);
                for y in 0..16 {
                    assert_eq!(filled(n, y), ART.cutout(4, n, y).is_some());
                }
            }
        }
    }

    #[test]
    fn sculk_inputs_track_the_stripe() {
        let mut art = Vec::new();
        for pack in [crate::textures::original(), crate::textures::repainted()] {
            let sheet = sheet(&pack);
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
