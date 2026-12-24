//! Cutouts that don't have the usual two upright, identical plant faces.
use super::{Block, ColumnVertex, color, face_tile, pack_tile};
use crate::textures::meadow as art;

pub(super) fn append(out: &mut Vec<ColumnVertex>, base: [i32; 3], block: Block, light: u8) {
    let rgb = color(block, 1, true);
    let mut panel = |corners: [[u8; 3]; 4], front: u32, back: u32| {
        for (indices, tile) in [([0, 1, 2, 3], front), ([3, 2, 1, 0], back)] {
            for i in indices {
                let p = std::array::from_fn(|axis| {
                    base[axis] as f32 + f32::from(corners[i][axis]) / 16.
                });
                out.push(ColumnVertex::new(p, rgb, tile, light, 0));
            }
        }
    };
    let tile = face_tile(block, 0);
    if block.flower_count().is_some() {
        // The atlas already rotates the occupied quadrants around the root.
        panel([[0, 1, 0], [0, 1, 16], [16, 1, 16], [16, 1, 0]], tile, tile);
        return;
    }
    debug_assert_eq!(block, Block::SunflowerUpper);
    let stem = pack_tile(art::sunflower_stem());
    for (a, b) in [(0, 16), (16, 0)] {
        panel([[0, 0, a], [16, 0, b], [16, 16, b], [0, 16, a]], stem, stem);
    }
    // Sunflowers face east regardless of placement. Pitch the head slightly
    // skyward, with the green bracts on the reverse of the same plane.
    let back = art::selector(block.launch_id(), true, 1, 2).unwrap();
    panel(
        [[11, 0, 0], [7, 16, 0], [7, 16, 16], [11, 0, 16]],
        tile,
        pack_tile(back),
    );
}

#[cfg(test)]
mod tests {
    use super::super::{ChunkPos, foliage, tile_index};
    use super::*;

    fn selector(v: ColumnVertex) -> u32 {
        u32::from((v.material & 511) | (v.material >> 3 & 3584))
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
                if block.flower_count().is_some() {
                    assert_eq!(mesh.len(), 8);
                    assert!(mesh.iter().all(|&v| selector(v) == tile && v.position()[1] == y as f32 + 1./16.));
                } else if block == Block::SunflowerUpper {
                    assert_eq!(mesh.len(), 24);
                    assert!(
                        mesh[..16]
                            .iter()
                            .all(|&v| selector(v) == art::sunflower_stem())
                    );
                    assert!(mesh[16..20].iter().all(|&v| selector(v) == tile));
                    let back = art::selector(block.launch_id(), true, 1, 2).unwrap();
                    assert_ne!(tile, back);
                    assert!(mesh[20..].iter().all(|&v| selector(v) == back));
                    let normal = |i: usize| {
                        let p = |j: usize| glam::Vec3::from_array(mesh[i + j].position());
                        (p(1) - p(0)).cross(p(2) - p(0))
                    };
                    assert!(normal(16).x > 0. && normal(16).y > 0.);
                    assert_eq!(normal(16), -normal(20));
                } else {
                    assert_eq!(mesh.len(), 16);
                    assert!(mesh.iter().all(|&v| selector(v) == tile));
                }
            }
        }
        assert_eq!(checked, 49);
    }
}
