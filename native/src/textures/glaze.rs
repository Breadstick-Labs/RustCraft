//! One painted 16×16 face per glaze. The packed material selects a
//! quarter-turn, so terrain, pickups and the wrist share the same paint.
use super::{Rgba, RgbaImage};
use rustcraft_voxel::Block;

// 400..434 are skins. Leave 480 for item sprites, 509..512 for special materials.
const FIRST: u32 = 434;
/// Warm clay slip, indexed like the wool dyes. Undyed clay comes last.
pub(crate) const FIRED: [[u8; 3]; 17] = [
    [203, 169, 144],
    [151, 80, 41],
    [135, 84, 104],
    [104, 104, 129],
    [174, 117, 40],
    [98, 110, 55],
    [147, 73, 74],
    [53, 43, 40],
    [130, 109, 98],
    [72, 85, 89],
    [101, 61, 86],
    [68, 55, 84],
    [77, 53, 40],
    [66, 75, 42],
    [133, 60, 50],
    [33, 22, 18],
    [144, 85, 56],
];

pub(crate) const CLAY: u32 = 82 * 3 + 1;

pub(crate) fn selector(block: Block, turn: u32) -> u32 {
    debug_assert!(turn < 4);
    let raw = FIRST + turn * 16 + u32::from(block.variant());
    raw + u32::from(raw >= 480)
}

pub(crate) fn decode(tile: u32) -> Option<(u8, u32)> {
    if !(FIRST..499).contains(&tile) || tile == 480 {
        return None;
    }
    let index = tile - FIRST - u32::from(tile > 480);
    Some(((index % 16) as u8, index / 16))
}

// UV increases east on horizontal and Z faces, south on X faces.
// A signpost points back at its placer from above, right on the front,
// down on the viewer's left and up on the right.
pub(crate) fn turn(facing: u8, axis: usize, positive: bool) -> u32 {
    let front = u32::from(facing);
    let side = match (axis, positive) {
        (1, true) => return front,
        (1, false) => return (front + 2) % 4,
        (2, false) => 0,
        (0, true) => 1,
        (2, true) => 2,
        _ => 3,
    };
    match (4 + side - front) % 4 {
        1 => 2,
        3 => 0,
        _ if front < 2 => 3,
        _ => 1,
    }
}

/// Inverse quarter-turns. Keep integer texel addressing in step with voxel.wgsl.
pub(crate) fn texel(color: u8, turn: u32, x: u32, y: u32) -> (u32, u32) {
    let (u, v) = match turn {
        0 => (x, y),
        1 => (y, 15 - x),
        2 => (15 - x, 15 - y),
        _ => (15 - y, x),
    };
    (u32::from(color) * 16 + u, v)
}

// Fold the corner motifs over their diagonal so consecutive quarter
// turns join along an identical edge. Magenta is a directional arrow.
static ART: super::Sheet =
    super::Sheet::new(include_bytes!("../../assets/classic/glaze.png"), 16, 1);

pub(crate) fn row(pack: &RgbaImage) -> RgbaImage {
    // Borrow the clay top's fine grain. A transparent spare face cannot
    // erase a motif. The source PNG remains byte-for-byte untouched.
    RgbaImage::from_fn(256, 16, |u, y| {
        let (color, x) = (u / 16, u % 16);
        let ink = ART.opaque(color, x, y);
        let [r, g, b, a] = pack[(CLAY % 16 * 16 + x, CLAY / 16 * 16 + y)]
            .0
            .map(i32::from);
        let grain = ((3 * r + 6 * g + b) / 10 - 150) * a / (3 * 255);
        let [r, g, b] = ink.map(|v| (i32::from(v) + grain).clamp(0, 255) as u8);
        Rgba([r, g, b, 255])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_tiles_close_their_corner_motif_on_both_edges() {
        let motifs = row(&super::super::original());
        for color in 0..16 {
            if color == 2 {
                continue; // North-pointing arrow.
            }
            for turn in 0..4 {
                for t in 0..16 {
                    // Two quarter turns meet on a vertical joint. Swapping
                    // the orientation of the pair checks the outer join too.
                    let next = turn ^ 1;
                    let a = motifs[texel(color, turn, 15, t)];
                    let b = motifs[texel(color, next, 0, t)];
                    for c in 0..3 {
                        // Allow the fired grain to vary across the seam.
                        assert!(a[c].abs_diff(b[c]) <= 24, "{color} {turn} {next} {t}");
                    }
                }
            }
        }
    }

    #[test]
    fn magenta_points_at_the_placer_on_top_and_to_the_right_on_the_front() {
        let sides = [(2, false), (0, true), (2, true), (0, false)];
        for (i, &(axis, positive)) in sides.iter().enumerate() {
            let facing = i as u8;
            let (left, left_sign) = sides[(i + 1) % 4];
            let (right, right_sign) = sides[(i + 3) % 4];
            assert_eq!(turn(facing, 1, true), i as u32);
            assert_eq!(turn(facing, axis, positive), if i < 2 { 3 } else { 1 });
            assert_eq!(turn(facing, left, left_sign), 2);
            assert_eq!(turn(facing, right, right_sign), 0);
        }
    }

    #[test]
    fn custom_clay_modulates_but_cannot_erase_the_glaze_or_rewrite_a_pack() {
        let mut pack = super::super::original();
        let mut last = None;
        for ink in [[0, 0, 0, 255], [157, 21, 202, 0], [255, 255, 255, 255]] {
            let pos = (CLAY % 16 * 16, CLAY / 16 * 16);
            pack[pos] = Rgba(ink);
            let before = pack.clone();
            let motifs = row(&pack);
            assert_eq!(pack, before);
            assert_eq!(motifs.dimensions(), (256, 16));
            assert!(motifs.pixels().all(|p| p[3] == 255));
            if let Some(previous) = last {
                assert!(previous < motifs[(0, 0)][0]);
            }
            last = Some(motifs[(0, 0)][0]);
        }
    }
}
