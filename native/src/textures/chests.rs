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
        // The keeper on the body sits under a narrow metal tongue.
        // Moving chests add the actual tongue in terrain::chests.
        let distance = match part {
            0 => x.min(15 - x).abs_diff(7),
            3 => x,
            4 => 15 - x,
            _ => 16,
        };
        if distance < 2 && (5..10).contains(&y) {
            let rgb = match (distance, y, kind) {
                (0, 5, 2) => [255, 224, 119],
                (0, 5, _) => [232, 239, 238],
                (0, 6..=8, 2) => [200, 152, 49],
                (0, 6..=8, _) => [166, 178, 187],
                (1, 6..=8, 1) => [169, 40, 28],
                (1, 6..=8, 2) => [38, 156, 125],
                _ => [57, 44, 37],
            };
            return Rgba([rgb[0], rgb[1], rgb[2], 255]);
        }
        if kind <= 1 {
            return src;
        }
        let [r, g, b] = metal(kind, face, sx, sy, src);
        Rgba([r, g, b, src[3]])
    })
}

// The same pressed lid and corner posts are visible through all four
// stages of patina. Retain low-frequency variation from the active pack.
fn metal(kind: u32, face: u32, x: u32, y: u32, src: Rgba<u8>) -> [u8; 3] {
    let u = x.min(15 - x);
    let v = if face == 1 {
        y.min(15 - y)
    } else {
        y.min(16 - y)
    };
    let rim = u.min(v);
    let n = super::grain(241, x / 2, y / 2);
    let detail = (i32::from(src[0]) + i32::from(src[1]) - 244) / 16;
    let (tint, d): ([u8; 3], i32) = if kind == 2 {
        let d = match (u, v) {
            (0..=1, _) | (_, 0..=1) => -23,
            (2, 2) => 38,
            (2, _) | (_, 2) => 6,
            _ if face != 1 && y == 7 => -25,
            _ if face != 1 && y == 8 => -13,
            _ if (x + y).is_multiple_of(7) && n.is_multiple_of(4) => 26,
            _ => (n % 19) as i32 - 10,
        };
        let tint = if rim == 2 && u + v <= 7 {
            [45, 107, 90]
        } else {
            [35, 47, 55]
        };
        (tint, d)
    } else {
        let base = [
            [196, 103, 64],
            [158, 109, 79],
            [91, 147, 119],
            [58, 156, 140],
        ][(kind - 3).min(3) as usize];
        let weather = [
            [164, 80, 46],
            [101, 134, 99],
            [143, 115, 80],
            [44, 126, 106],
        ][(kind - 3).min(3) as usize];
        let tint = if n % 13 <= 2 && rim > 2 && (face == 1 || y != 7) {
            weather
        } else {
            base
        };
        let shade = match (rim, u, v) {
            (0 | 1, _, _) => -65,
            (_, 2, 2) => 52,
            (2, _, _) if x == 2 || y == 2 => 31,
            (2, _, _) => -19,
            _ if face != 1 && y == 7 => -81,
            _ if face != 1 && y == 8 => -32,
            _ if face == 1 && u == v => 29,
            _ if face == 1 && u.abs_diff(v) == 1 => -16,
            _ if x == 3 || y == 3 || face != 1 && y == 9 => -24,
            _ if x == 12 || v == 3 => 17,
            _ => (n % 17) as i32 - 8,
        };
        (tint, shade)
    };
    tint.map(|c| (i32::from(c) + d + detail).clamp(6, 251) as u8)
}

#[test]
fn chest_models_use_one_shared_clasp_and_distinct_finishes() {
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
                assert_eq!(sample(b, edge), Rgba([166, 178, 187, 255]));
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
