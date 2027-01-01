//! A face occupies 16² pixels at level zero and one pixel at level four.
//! Never reduce beyond that point or combine adjacent tiles.
use image::{Rgba, RgbaImage};

pub(super) const LEVELS: u32 = 5;

/// Reduce each face once. Keep the original alpha weights and color sums
/// until emission. Rounded colors and adjusted cutout edges must never
/// become inputs to the next level.
pub(super) fn smaller(source: &RgbaImage) -> [RgbaImage; LEVELS as usize - 1] {
    let mut levels = std::array::from_fn(|i| {
        RgbaImage::new(source.width() >> (i + 1), source.height() >> (i + 1))
    });
    for y in (0..source.height()).step_by(16) {
        for x in (0..source.width()).step_by(16) {
            let mut mask = true;
            let mut covered = 0;
            // A 16² face fits in four KiB. Even all-white sums fit in u32.
            let mut face = [[0u32; 4]; 256];
            for v in 0..16 {
                for u in 0..16 {
                    let [r, g, b, a] = source[(x + u, y + v)].0.map(u32::from);
                    mask &= a == 0 || a == 255;
                    covered += u32::from(a >= 128);
                    face[(v * 16 + u) as usize] = [r * a, g * a, b * a, a];
                }
            }
            let mut side = 16;
            for image in &mut levels {
                let stride = side;
                side /= 2;
                let step = 16 / side;
                let count = step * step;
                let (left, top) = (x / step, y / step);
                for v in 0..side {
                    for u in 0..side {
                        // Each output overwrites only inputs already visited.
                        let i = ((v * stride + u) * 2) as usize;
                        let j = i + stride as usize;
                        let sum = std::array::from_fn(|c| {
                            face[i][c] + face[i + 1][c] + face[j][c] + face[j + 1][c]
                        });
                        face[(v * side + u) as usize] = sum;
                        let [r, g, b, weight] = sum;
                        let [r, g, b] = [r, g, b].map(|n| ((n + weight / 2) / weight.max(1)) as u8);
                        let alpha = ((weight + count / 2) / count) as u8;
                        image[(left + u, top + v)] = Rgba([r, g, b, alpha]);
                    }
                }
                if mask && (1..256).contains(&covered) {
                    preserve_mask(image, left, top, side, (covered + count / 2) / count);
                }
            }
        }
    }
    levels
}

// Keep the closest representable number of passing texels at the 0.5
// cutoff. Correct only the ambiguous edges. Leave continuous alpha alone.
fn preserve_mask(image: &mut RgbaImage, x: u32, y: u32, side: u32, target: u32) {
    let mut edges = [(0u8, 0u32); 64];
    let mut n = 0;
    let mut solid = 0;
    for i in 0..side * side {
        let a = image[(x + i % side, y + i / side)][3];
        if a == 255 {
            solid += 1;
        } else if a != 0 {
            edges[n] = (a, i);
            n += 1;
        }
    }
    let edges = &mut edges[..n];
    edges.sort_unstable_by_key(|&(a, i)| (255 - a, i.reverse_bits()));
    for (rank, &(a, i)) in edges.iter().enumerate() {
        image[(x + i % side, y + i / side)][3] = if solid + (rank as u32) < target {
            a.max(128)
        } else {
            a.min(127)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkerboard_keeps_coverage_and_hidden_rgb_stays_in_its_tile() {
        let image = RgbaImage::from_fn(32, 32, |x, y| {
            Rgba(match (x / 16, y / 16) {
                (0, 0) if (x + y) % 2 == 0 => [220, 60, 20, 255],
                (0, 0) => [0, 0, 255, 0],
                (1, 0) => [20, 90, 200, 255],
                (0, 1) => [20, 230, 5, 75],
                _ => [255, 255, 255, 0],
            })
        });
        for (mip, level) in smaller(&image).into_iter().zip(1..LEVELS) {
            let side = 16 >> level;
            assert_eq!(mip.dimensions(), (2 * side, 2 * side));
            let mut covered = 0;
            for y in 0..side {
                for x in 0..side {
                    assert_eq!(&mip[(x, y)].0[..3], &[220, 60, 20]);
                    covered += u32::from(mip[(x, y)][3] >= 128);
                    assert_eq!(mip[(x + side, y)].0, [20, 90, 200, 255]);
                    assert_eq!(mip[(x, y + side)].0, [20, 230, 5, 75]);
                    assert_eq!(mip[(x + side, y + side)].0, [0; 4]);
                }
            }
            assert_eq!(covered, (side * side).div_ceil(2));
        }
    }

    #[test]
    fn subpixel_motion_over_opaque_stripes_has_a_constant_mean() {
        let image = RgbaImage::from_fn(16, 16, |x, _| {
            let v = if x % 2 == 0 { 30 } else { 220 };
            Rgba([v, v, v, 255])
        });
        for mip in smaller(&image) {
            assert!(mip.pixels().all(|p| p.0 == [125, 125, 125, 255]));
        }
    }

    #[test]
    fn faint_colors_survive_rounding_at_intermediate_levels() {
        let mut image = RgbaImage::new(16, 16);
        image[(0, 0)] = Rgba([255, 0, 0, 1]);
        image[(2, 0)] = Rgba([0, 0, 255, 127]);
        let [half, quarter, eighth, last] = smaller(&image);
        // This red sample is invisible at half size. It still contributes
        // one part in 128 to the color of each coarser level.
        assert_eq!(half[(0, 0)].0, [255, 0, 0, 0]);
        assert_eq!(quarter[(0, 0)].0, [2, 0, 253, 8]);
        assert_eq!(eighth[(0, 0)].0, [2, 0, 253, 2]);
        assert_eq!(last[(0, 0)].0, [2, 0, 253, 1]);
    }
}
