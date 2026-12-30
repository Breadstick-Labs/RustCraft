//! Cutouts that don't have the usual two upright, identical plant faces.
use super::{Block, ColumnVertex, color, face_tile, pack_tile};
use crate::textures::meadow as art;

// Centers, height, and UV bounds of the two blossoms in each quadrant.
// Their footprints do not overlap on an opaque texel. A new planting
// adds its pair without moving the flowers that were already there.
struct Bloom {
    center: [u8; 2],
    height: u8,
    bounds: [u8; 4],
}
const fn bloom(center: [u8; 2], height: u8, bounds: [u8; 4]) -> Bloom {
    Bloom {
        center,
        height,
        bounds,
    }
}
const PATCH: [Bloom; 8] = [
    bloom([2, 2], 3, [1, 1, 5, 5]),
    bloom([5, 5], 2, [4, 4, 7, 7]),
    bloom([10, 5], 2, [9, 4, 13, 8]),
    bloom([13, 2], 1, [12, 1, 15, 4]),
    bloom([10, 13], 3, [9, 12, 13, 16]),
    bloom([13, 10], 2, [12, 9, 15, 12]),
    bloom([2, 10], 1, [1, 9, 4, 12]),
    bloom([5, 13], 2, [4, 12, 8, 15]),
];

pub(super) fn append(out: &mut Vec<ColumnVertex>, base: [i32; 3], block: Block, light: u8) {
    let rgb = color(block, 1, true);
    let quad = |out: &mut Vec<ColumnVertex>, corners: [[u8; 3]; 4], tile| {
        for point in corners {
            let p = std::array::from_fn(|axis| base[axis] as f32 + f32::from(point[axis]) / 16.);
            out.push(ColumnVertex::new(p, rgb, tile, light, 0));
        }
    };
    let panel = |out: &mut Vec<ColumnVertex>, mut corners: [[u8; 3]; 4], front, back| {
        quad(out, corners, front);
        corners.reverse();
        quad(out, corners, back);
    };
    let tile = face_tile(block, 0);
    if let Some(count) = block.flower_count() {
        let stem = pack_tile(art::FILAMENT);
        let turn = block.plant_turn().unwrap();
        let rotate = |[mut x, y, mut z]: [u8; 3]| {
            for _ in 0..turn {
                (x, z) = (16 - z, x);
            }
            [x, y, z]
        };
        for (i, bloom) in PATCH[..2 * usize::from(count)].iter().enumerate() {
            let [x, z] = bloom.center;
            let [a, b, c, d] = bloom.bounds;
            let h = bloom.height;
            // One texel-wide upright strip. The terrain vertex shader
            // turns it about the center of the painted texel, keeping
            // the filament visible without four overlapping faces.
            let [x0, _, z0] = rotate([x, 0, z]);
            let [x1, _, z1] = rotate([x + 1, 0, z + 1]);
            let (u, v) = (x0.min(x1), z0.min(z1));
            quad(
                out,
                [[u, 0, v], [u + 1, 0, v], [u + 1, h, v], [u, h, v]],
                stem,
            );
            // Pitch each corolla a little around its stem. Stagger the
            // slopes so a grazing view never loses the entire patch.
            let axis = if i % 2 == 0 { 0 } else { 2 };
            let slope = if i % 4 < 2 { 0.25 } else { -0.25 };
            let center = f32::from([x, 0, z][axis]) + 0.5;
            let face = [[a, h, b], [a, h, d], [c, h, d], [c, h, b]];
            for point in face.into_iter().chain(face.into_iter().rev()) {
                let offset = (f32::from(point[axis]) - center) * slope;
                let corner = rotate(point);
                let mut p = std::array::from_fn(|j| base[j] as f32 + f32::from(corner[j]) / 16.);
                p[1] += offset / 16.;
                out.push(ColumnVertex::new(p, rgb, tile, light, 0));
            }
        }
        return;
    }

    debug_assert_eq!(block, Block::SunflowerUpper);
    let stem = pack_tile(art::sunflower_stem());
    for (a, b) in [(0, 16), (16, 0)] {
        panel(
            out,
            [[0, 0, a], [16, 0, b], [16, 16, b], [0, 16, a]],
            stem,
            stem,
        );
    }
    // The seed disk faces east and tips skyward. Fold both outside
    // strips around its edges, keeping the green back on the same seams.
    let back = pack_tile(art::selector(block.launch_id(), true, 1, 2).unwrap());
    for (z0, z1, l, r) in [(0, 4, 1, 0), (4, 12, 0, 0), (12, 16, 0, 1)] {
        panel(
            out,
            [
                [14 + l, 0, z0],
                [7 + l, 16, z0],
                [7 + r, 16, z1],
                [14 + r, 0, z1],
            ],
            tile,
            back,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ChunkPos, foliage, tile_index};
    use super::*;

    fn selector(v: ColumnVertex) -> u32 {
        u32::from((v.material & 511) | (v.material >> 3 & 3584))
    }

    #[test]
    fn patch_stems_meet_every_bloom_when_rotated() {
        let sheet = art::sheet(&crate::textures::original());
        for &block in Block::ALL.iter().filter(|b| b.flower_count().is_some()) {
            let mut mesh = Vec::new();
            append(&mut mesh, [0; 3], block, 15);
            let slot = art::index(tile_index(face_tile(block, 0))).unwrap();
            let painted = |x: u32, z: u32| sheet[(slot % 16 * 16 + x, slot / 16 * 16 + z)][3] != 0;
            let mut coverage = [[0; 16]; 16];
            for bloom in mesh.as_chunks::<12>().0 {
                let [a, b, c, d] =
                    [0, 1, 2, 3].map(|i| bloom[4 + i].position().map(|v| (v * 16.) as u32));
                let x = [a[0], b[0], c[0], d[0]];
                let z = [a[2], b[2], c[2], d[2]];
                let range = |v: [u32; 4]| *v.iter().min().unwrap()..*v.iter().max().unwrap();
                let stem = [0, 1].map(|i| bloom[i].position().map(|v| (v * 16.) as u32));
                let (u, v) = (stem[0][0].min(stem[1][0]), stem[0][2].min(stem[1][2]));
                assert!(range(x).contains(&u) && range(z).contains(&v));
                assert!(painted(u, v), "{block:?} {u},{v}");
                for u in range(x) {
                    for v in range(z) {
                        coverage[v as usize][u as usize] += 1;
                    }
                }
            }
            for (v, row) in coverage.iter().enumerate() {
                for (u, n) in row.iter().enumerate() {
                    if painted(u as u32, v as u32) {
                        assert_eq!(*n, 1, "{block:?} {u},{v}");
                    }
                }
            }
        }
    }

    #[test]
    fn meadow_cutouts_preserve_light_height_turn_and_both_sunflower_faces() {
        let mut checked = 0;
        for &block in Block::ALL.iter().filter(|b| b.is_meadow()) {
            checked += 1;
            let tile = tile_index(face_tile(block, 0));
            assert!(art::index(tile).is_some());
            for y in [-63, 318] {
                let mut mesh = Vec::new();
                foliage(&mut mesh, ChunkPos::at(-1, 16), [3, y, 7], block, 0xad);
                for &v in &mesh {
                    let [x, h, z] = v.position();
                    assert!((-13. ..=-12.).contains(&x) && (23. ..=24.).contains(&z));
                    assert!((y as f32..=y as f32 + 1.).contains(&h));
                    assert_eq!(v.color_light[3], 0xad);
                    assert!(!v.translucent());
                }
                if let Some(count) = block.flower_count() {
                    assert_eq!(mesh.len(), 24 * usize::from(count));
                    for (tuft, plant) in mesh.as_chunks::<12>().0.iter().zip(&PATCH) {
                        assert!(tuft[..4].iter().all(|&v| selector(v) == art::FILAMENT));
                        assert!(tuft[4..].iter().all(|&v| selector(v) == tile));
                        for j in 0..4 {
                            assert_eq!(tuft[4 + j].position(), tuft[11 - j].position());
                        }
                        // The tilted face must intersect the exact center of
                        // the stem, including after each quarter-turn.
                        let [a, b, c] = [4, 5, 7].map(|j| glam::Vec3::from(tuft[j].position()));
                        let normal = (b - a).cross(c - a);
                        let center =
                            glam::Vec3::from(tuft[3].position()) + glam::vec3(0.03125, 0., 0.03125);
                        assert_eq!(center.y, y as f32 + f32::from(plant.height) / 16.);
                        assert_eq!(normal.dot(center - a), 0.);
                        assert!(normal.y > 0. && (normal.x != 0. || normal.z != 0.));
                    }
                } else if block == Block::SunflowerUpper {
                    assert_eq!(mesh.len(), 40);
                    assert!(
                        mesh[..16]
                            .iter()
                            .all(|&v| selector(v) == art::sunflower_stem())
                    );
                    let back = art::selector(block.launch_id(), true, 1, 2).unwrap();
                    assert_ne!(tile, back);
                    for segment in mesh[16..].as_chunks::<8>().0 {
                        assert!(segment[..4].iter().all(|&v| selector(v) == tile));
                        assert!(segment[4..].iter().all(|&v| selector(v) == back));
                    }

                    let normal = |i: usize| {
                        let p = |j: usize| glam::Vec3::from_array(mesh[i + j].position());
                        (p(1) - p(0)).cross(p(2) - p(0))
                    };
                    for start in [16, 24, 32] {
                        assert!(normal(start).x > 0. && normal(start).y > 0.);
                        assert_eq!(normal(start), -normal(start + 4));
                    }
                } else {
                    assert_eq!(mesh.len(), 16);
                    assert!(mesh.iter().all(|&v| selector(v) == tile));
                }
            }
        }
        assert_eq!(checked, 49);
    }
}
