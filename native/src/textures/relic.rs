//! Chamber hardware. Rolled corners frame a split lantern on the vault.
//! The open truss on the trial cage leaves room for a spinning creature.
use super::{Look, Rgba, RgbaImage, builtin};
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

// Index zero is a true opening. The last four inks are the signal lamps.
const CLASSIC: [u32; 14] = [
    0, 0x101321, 0x162535, 0x203a4e, 0x355267, 0x56778a, 0x373943, 0x555c6a, 0x858c98, 0xb4bcca,
    0x803935, 0xd56228, 0xff9e36, 0xffde91,
];
const STORY: [u32; 14] = [
    0, 0x190f28, 0x23213e, 0x273954, 0x386178, 0x6b9eab, 0x42344b, 0x675774, 0x9689a1, 0xd9c9c6,
    0x953335, 0xf16b33, 0xffb64d, 0xffedac,
];

fn core(face: u32, x: u32, y: u32, story: bool) -> usize {
    // The half cube samples x 4..12, y 8..16 on the wall, 4..12 on caps.
    let (x, y) = ((x + 4) % 8, (y + if face == 0 { 0 } else { 4 }) % 8);
    let (a, b) = (x.min(7 - x), y.min(7 - y));
    if a == 0 || b == 0 {
        return if y == 0 || (x == 0 && y < 6) {
            9
        } else if y == 7 {
            6
        } else {
            7
        };
    }
    match face {
        0 => match (a, y) {
            (3, 2..=5) => {
                if y == 2 {
                    1
                } else {
                    2
                }
            }
            (2, 1..=5) => 6,
            (3, 6) => 9,
            (1, 1..=3) if !story || x == 1 => 9,
            _ => 8,
        },
        1 => match a.min(b) {
            1 => 6,
            2 if x == 2 || y == 2 => 7,
            2 => 9,
            _ => 8,
        },
        _ => {
            if a == 3 && b == 3 {
                1
            } else if a == 1 || b == 1 {
                7
            } else {
                6
            }
        }
    }
}

fn chamber(slot: u32, x: u32, y: u32, story: bool) -> usize {
    let (a, b) = (x.min(15 - x), y.min(15 - y));
    let vault = slot >= 28;
    let (phase, face) = if vault {
        ((slot - 28) / 4 % 4, slot % 4)
    } else if slot == 3 {
        (0, 3)
    } else {
        ((slot - 4) / 2 % 6, slot % 2)
    };
    let hot = if vault {
        phase > 0
    } else {
        (2..=4).contains(&phase)
    };
    let open = phase == if vault { 3 } else { 4 };
    let d = a.min(b);
    let far = a.max(b);
    let bright = if hot {
        13
    } else if phase == 1 {
        11
    } else {
        8
    };
    let edge = if vault { 6 } else { 2 };
    if face == 3 {
        return match (d, far) {
            (0, _) => 1,
            (1, _) => edge + 1,
            (2..=3, 2..=3) => 7,
            (6.., _) => {
                if vault && hot {
                    11
                } else {
                    1
                }
            }
            _ if a == b => 4,
            _ => 2,
        };
    }
    if face == 1 {
        // Four sliding leaves withdraw into the rim. Locking is visible
        // from the floor via the shutter, and from above via the dog bolts.
        return match (d, far) {
            (0, _) => edge,
            (1, _) => edge + 1,
            (2, _) => {
                if vault {
                    2
                } else {
                    4
                }
            }
            _ if open && d >= 4 => 0,
            _ if open => {
                if far > 5 {
                    12
                } else {
                    5
                }
            }
            (3, _) if hot && (phase == 3 || vault && phase == 2) => 12,
            _ if a == b => {
                if d == 7 && hot {
                    13
                } else {
                    1
                }
            }
            _ if a.abs_diff(b) == 1 => {
                if story {
                    5
                } else {
                    4
                }
            }
            _ if d == 4 => {
                if phase == 5 {
                    1
                } else {
                    2
                }
            }
            _ if !vault && phase == 5 => 6,
            _ if d == 5 => {
                if hot {
                    5
                } else {
                    4
                }
            }
            _ => 3,
        };
    }
    if vault {
        if !(2..=12).contains(&y) {
            return match y {
                0 | 15 if a == 3 => 1,
                0 if a < 3 => 8,
                0 | 15 => 6,
                1 | 13 if a == 1 => 9,
                13 | 14 if a == 3 => 6,
                1 if a < 3 => 8,
                1 => 7,
                13 | 14 if a >= 4 && hot => {
                    if y == 14 || a == 4 {
                        11
                    } else {
                        13
                    }
                }
                13 | 14 if a >= 4 => 4,
                _ => 7,
            };
        }
        if face == 0 {
            // A stepped arch carries the lamp eyes and the split keyway.
            match (a, y) {
                (4.., 2) => return 8,
                (3.., 3..=6) => {
                    return match (a, y) {
                        (4 | 5, 4..=5) => {
                            if hot && slot < 48 {
                                13
                            } else {
                                10
                            }
                        }
                        (3, _) | (_, 6) => 6,
                        (_, 3) => 8,
                        _ => 7,
                    };
                }
                (5.., 7..=11) => {
                    return match (a, y) {
                        (6.., 7..=8) | (7, 9..=11) if phase == 1 => 0,
                        (6.., 7..=8) | (7, 9..=11) if phase == 0 => 1,
                        (7, y) if phase == 2 && (8..=10).contains(&y) => 12,
                        (5 | 7, _) => 6,
                        _ => 8,
                    };
                }
                _ => {}
            }
        }
        return match (a, y) {
            (0, _) | (_, 12) => 1,
            (1, _) | (_, 2) => 4,
            (2, _) | (_, 11) => 2,
            (4, 3 | 10) => 5,
            (4, _) => 3,
            _ => 0,
        };
    }
    match (a, y) {
        (0, _) | (_, 15) => 1,
        (1, 6 | 9) => 5,
        (1, _) if b < 4 => 4,
        (1, _) => 3,
        (_, 0) => 3,
        (_, 1) => {
            if a == 4 || a == 5 {
                5
            } else {
                4
            }
        }
        (5.., 2) if phase == 3 => 12,
        (5.., 13) if phase == 4 => 12,
        (_, 2) | (_, 13) => 2,
        (_, 14) => {
            if phase == 5 || phase == 0 {
                3
            } else if hot && a >= 5 {
                11
            } else {
                4
            }
        }
        (2, 6 | 9) => 2,
        (3, 6 | 9) => 4,
        (2, 3 | 12) | (3, 4 | 11) | (4, 5 | 10) => 5,
        (3, 3 | 12) | (4, 4 | 11) | (5, 5 | 10) => 2,
        (5, 6 | 9) => bright,
        (5, 7 | 8) => {
            if hot {
                11
            } else {
                3
            }
        }
        (2..=4, 7) => {
            if phase == 5 {
                6
            } else if story {
                4
            } else {
                3
            }
        }
        (2..=4, 8) => 1,
        _ => 0,
    }
}

pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    let iron = builtin(pack, 42, 0);
    let bars = builtin(pack, 52, 0);
    RgbaImage::from_fn(256, HEIGHT, |x, y| {
        let slot = 16 * (y / 16) + x / 16;
        if slot >= 60 {
            return Rgba([0; 4]);
        }
        let (x, y) = (x % 16, y % 16);
        let look = if slot < 3 { iron } else { bars };
        let story = look == Some(Look::Storybook);
        let mut ramp = if story { STORY } else { CLASSIC };
        let omen = (16..28).contains(&slot) || slot >= 44;
        if omen {
            ramp[4] = 0x624769;
            ramp[5] = 0xa65a7c;
            ramp[10..].copy_from_slice(&[0xec325b, 0x0a969f, 0x23e6db, 0xaffff2]);
        }
        let ink = if slot < 3 {
            core(slot, x, y, story)
        } else {
            let (a, b) = (x.min(15 - x), y.min(15 - y));
            if (4..28).contains(&slot) && a < 3 && b < 3 {
                let phase = (slot - 4) / 2 % 6;
                let base = match phase {
                    1 => 9,
                    2..=4 => 11,
                    5 => 2,
                    _ => 6,
                };
                match (a, b) {
                    (0, _) | (_, 0) => {
                        if base == 11 {
                            10
                        } else {
                            1
                        }
                    }
                    (1, 1) => (base + 2).min(13),
                    _ => base,
                }
            } else {
                chamber(slot, x, y, story)
            }
        };
        if ink == 0 {
            return Rgba([0; 4]);
        }
        let [_, r, g, b] = ramp[ink].to_be_bytes();
        let mut pixel = [r, g, b, 255];
        if look.is_none() && ink < 10 {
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
        let [first, second] = Look::ALL.map(|look| sheet(&look.terrain()));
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
