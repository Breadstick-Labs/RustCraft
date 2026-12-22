//! Chest fronts, lids, sides and the two halves of a shared clasp.
use super::{Rgba, RgbaImage};
use rustcraft_voxel::Block;
const FIRST: u32 = 1712;
pub(crate) const TOP: u32 = super::apiary::TOP - 32 + super::copper::HEIGHT;
pub(crate) const HEIGHT: u32 = 80;
const PARTS: u32 = 11;
pub(crate) fn index(tile: u32) -> Option<u32> {
    (FIRST..FIRST + 7 * PARTS)
        .contains(&tile)
        .then(|| tile - FIRST)
}
pub(crate) fn tile(b: Block, face: u32) -> u32 {
    let family = match b.launch_id() {
        54 => 0,
        239 => 1,
        240 => 2,
        _ => 3 + u32::from(b.variant() % 4),
    };
    // UV coordinates increase with world X or Z on both vertical faces.
    // The shared edge on the lid runs along either axis.
    let part = if let Some((d, _)) = b.chest_partner([0; 3]) {
        let high = u32::from(d[0] + d[2] > 0);
        match face {
            0 => 3 + high,
            1 if d[0] != 0 => 5 + high,
            1 => 7 + high,
            3 => 9 + high,
            _ => 2,
        }
    } else {
        face.min(2)
    };
    FIRST + family * PARTS + part
}
pub(crate) fn sheet(pack: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(256, HEIGHT, |u, v| {
        let tile = u / 16 + v / 16 * 16;
        let (kind, part, x, y) = (tile / PARTS, tile % PARTS, u % 16, v % 16);
        let face = match part {
            // Start with side grain so no baked-in latch remains on the base.
            1 | 5..=8 => 1,
            _ => 2,
        };
        // Extend the interior grain through the join instead of leaving two
        // dark frames touching through the middle of the lid and panels.
        let extend = |v: u32| if part % 2 == 1 { v.max(3) } else { v.min(12) };
        let (sx, sy) = match part {
            3..=6 | 9..=10 => (extend(x), y),
            7..=8 => (x, extend(y)),
            _ => (x, y),
        };
        let sample = 54 * 3 + face;
        let src = pack[(sample % 16 * 16 + sx, sample / 16 * 16 + sy)];
        let latch = match part {
            0 => (6..10).contains(&x),
            3 => x < 2,
            4 => x >= 14,
            _ => false,
        } && (3..8).contains(&y);
        if latch {
            let [r, g, b] = match kind {
                1 => [239, 51, 33],
                2 => [78, 244, 207],
                _ => [249, 202, 97],
            };
            return Rgba([r, g, b, 255]);
        }
        if kind <= 1 {
            return src;
        }
        let tint: [u16; 3] = match kind {
            2 => [41, 61, 82],
            3 => [224, 126, 81],
            4 => [168, 123, 93],
            5 => [80, 161, 130],
            _ => [56, 174, 151],
        };
        let light = u16::from(src[0]) + u16::from(src[1]) / 2;
        let [r, g, b] = tint.map(|c| (u32::from(c) * u32::from(light) / 220).min(255) as u8);
        Rgba([r, g, b, 255])
    })
}

#[test]
fn chest_models_use_one_shared_clasp_and_distinct_finishes_in_both_packs() {
    use crate::textures::Look;
    for look in Look::ALL {
        let pack = look.terrain();
        let sheet = sheet(&pack);
        let sample = |b, x: u32| {
            let t = index(tile(b, 0)).unwrap();
            sheet[(t % 16 * 16 + x, t / 16 * 16 + 7)]
        };
        for turn in 0..4 {
            let half = Block::Chest.chest_pose(turn, 1);
            let (q, mate) = half.chest_partner([0; 3]).unwrap();
            for (b, edge) in [
                (half, if q[0] + q[2] > 0 { 15 } else { 0 }),
                (mate, if q[0] + q[2] > 0 { 0 } else { 15 }),
            ] {
                assert_eq!(sample(b, edge), Rgba([249, 202, 97, 255]));
                assert_ne!(sample(b, 8), sample(b, edge));
            }
        }
        let mut colors = std::collections::HashSet::new();
        for finish in 0..8 {
            let b = Block::from_item(241, finish).unwrap();
            assert_eq!(b.variant() as u64, finish);
            colors.insert(sample(b, 4).0);
        }
        assert_eq!(colors.len(), 4);
        assert_ne!(sample(Block::EnderChest, 8), sample(Block::TrappedChest, 8));
    }
}
