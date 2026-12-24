//! A face occupies 16² pixels at level zero and one pixel at level four.
//! Never reduce beyond that point or combine adjacent tiles.
use image::{Rgba, RgbaImage};

pub(super) const LEVELS: u32 = 5;

pub(super) fn reduce(source: &RgbaImage, level: u32) -> RgbaImage {
    let step = 1 << level;
    let side = 16 / step;
    let mut pixels = RgbaImage::new(source.width() / step, source.height() / step);
    for y in (0..source.height()).step_by(16) {
        for x in (0..source.width()).step_by(16) {
            let mut mask = true;
            let mut covered = 0;
            for v in 0..side {
                for u in 0..side {
                    let mut sums = [0u32; 3];
                    let mut weight = 0;
                    for j in y + v * step..y + (v + 1) * step {
                        for i in x + u * step..x + (u + 1) * step {
                            let [r, g, b, a] = source[(i, j)].0.map(u32::from);
                            mask &= a == 0 || a == 255;
                            covered += u32::from(a >= 128);
                            weight += a;
                            sums[0] += a * r;
                            sums[1] += a * g;
                            sums[2] += a * b;
                        }
                    }
                    // Straight RGBA for the shader. Hidden RGB in transparent pack
                    // pixels must never bleed onto a leaf, fence or flower.
                    let [r, g, b] = sums.map(|n| ((n + weight / 2) / weight.max(1)) as u8);
                    let count = step * step;
                    let alpha = ((weight + count / 2) / count) as u8;
                    pixels[(x / step + u, y / step + v)] = Rgba([r, g, b, alpha]);
                }
            }
            if mask && (1..256).contains(&covered) {
                let target = (covered + step * step / 2) / (step * step);
                preserve_mask(&mut pixels, x / step, y / step, side, target);
            }
        }
    }
    pixels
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
        for level in 1..LEVELS {
            let mip = reduce(&image, level);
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
        for level in 1..LEVELS {
            assert!(
                reduce(&image, level)
                    .pixels()
                    .all(|p| p.0 == [125, 125, 125, 255])
            );
        }
    }
}
