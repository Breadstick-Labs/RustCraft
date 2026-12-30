//! Chamber hardware. Rolled corners frame a recessed keyway on the vault.
//! The open truss on the trial cage leaves room for a spinning creature.
use super::{Rgba, RgbaImage, is_original_face};
use rustcraft_voxel::Block;

pub(crate) const FIRST: u32 = 3145;
pub(crate) const TOP: u32 = 2848;
pub(crate) const HEIGHT: u32 = 64;
pub(crate) fn index(tile: u32) -> Option<u32> {
    tile.checked_sub(FIRST).filter(|&slot| slot < 60)
}
pub(crate) fn selector(block: Block, face: u32) -> u32 {
    let slot = if let Some((_, omen, phase)) = block.trial_state() {
        if face >= 2 {
            3
        } else {
            4 + 12 * u32::from(omen) + 2 * u32::from(phase) + face
        }
    } else if let Some((_, omen, phase)) = block.vault_state() {
        28 + 16 * u32::from(omen) + 4 * u32::from(phase) + face
    } else {
        face.min(2)
    };
    FIRST + slot
}

pub(crate) fn pigment(id: u16) -> [u8; 3] {
    match id {
        4317 => [113, 121, 144],
        4318 => [43, 66, 82],
        _ => [69, 78, 85],
    }
}

pub(crate) fn source(id: u16) -> u32 {
    if id == 4317 { 42 * 3 } else { 52 * 3 }
}

// The first sixty panels follow selector order. The last three drawings
// are ordinary cage faces, also editable directly in a terrain pack.
static ART: super::Sheet = super::Sheet::new(include_bytes!("../../assets/classic/cage.png"), 9, 7);
pub(super) fn spawner(face: u32, x: u32, y: u32) -> Option<[u8; 3]> {
    ART.cutout(60 + face, x, y)
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let iron = is_original_face(pack, 42, 0);
    let bars = is_original_face(pack, 52, 0);
    RgbaImage::from_fn(256, HEIGHT, |x, y| {
        let slot = 16 * (y / 16) + x / 16;
        if slot >= 60 {
            return Rgba([0; 4]);
        }
        let (x, y) = (x % 16, y % 16);
        let look = if slot < 3 { iron } else { bars };

        let mut pixel = ART.pixel(slot, x, y);
        let [r, g, b, a] = pixel;
        // Keep the openings empty and the amber and cyan lamps legible.
        // Tint the stone and iron using the corresponding pack surface.
        let lamp = r.abs_diff(g) > 64 || r.abs_diff(b) > 64;
        if !look && a != 0 && !lamp {
            let id = if slot < 3 { 42 } else { 52 };
            let tile = id * 3;
            let tint = pack[(tile % 16 * 16 + x, tile / 16 * 16 + y)];
            let base = super::pixel(id, 0, x, y);
            for i in 0..3 {
                let delta =
                    (i32::from(tint[i]) - i32::from(base[i])) * i32::from(tint[3]) / (4 * 255);
                pixel[i] = (i32::from(pixel[i]) + delta).clamp(0, 255) as u8;
            }
        }
        Rgba(pixel)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{face_index, face_tile, tile_index};

    #[test]
    fn relic_every_pose_and_face_selects_the_correct_pack_bank() {
        let mut seen = std::collections::BTreeSet::new();
        for &block in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4317..=4319))
        {
            let mut faces = [0; 4];
            for axis in 0..3 {
                for positive in [false, true] {
                    let face = face_index(block, axis, positive);
                    faces[face as usize] += 1;
                    let slot = tile_index(face_tile(block, face));
                    assert_eq!(slot, selector(block, face));
                    assert_eq!(
                        super::super::finishes::index(slot).unwrap().1,
                        index(slot).unwrap()
                    );
                    seen.insert(slot);
                }
            }
            if let Some((turn, _, _)) = block.vault_state() {
                assert_eq!(faces, [1, 1, 3, 1]);
                let (axis, positive) =
                    [(2, false), (0, true), (2, true), (0, false)][turn as usize];
                assert_eq!(face_index(block, axis, positive), 0);
            } else {
                assert_eq!(faces, [4, 1, 1, 0]);
            }
        }
        assert_eq!(seen, (FIRST..FIRST + 60).collect());
        assert!(index(FIRST - 1).is_none() && index(FIRST + 60).is_none());
        assert_eq!(tile_index(face_tile(Block::TrialBreezeSpawner, 0)), 156);
    }

    #[test]
    fn relic_hatches_open_only_for_payout_and_locks_close_at_unlock() {
        let [first, second] =
            [crate::textures::original(), crate::textures::repainted()].map(|pack| sheet(&pack));
        assert!(first != second);
        assert!(
            first
                .pixels()
                .zip(second.pixels())
                .all(|(a, b)| a[3] == b[3])
        );
        for art in [first, second] {
            let hole = |block: Block, face, x, y| {
                let slot = selector(block, face) - FIRST;
                art[(slot % 16 * 16 + x, slot / 16 * 16 + y)][3] == 0
            };
            for ominous in [false, true] {
                for phase in 0..4 {
                    let b = Block::vault(0, ominous, phase);
                    assert_eq!(hole(b, 0, 7, 8), phase == 1);
                    assert_eq!(hole(b, 1, 7, 8), phase == 3);
                    assert!(hole(b, 2, 7, 8));
                }
                for phase in 0..6 {
                    let b = Block::TrialZombieSpawner.trial_pose(ominous, phase);
                    assert_eq!(hole(b, 1, 7, 8), phase == 4);
                    assert!(hole(b, 0, 7, 8));
                }
            }
        }
    }
}
