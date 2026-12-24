//! A planted pitcher pod has a solid crown above the lowered farmland.
//! The crossed leaves start on the crown and continue into the next cell.
use super::{ColumnVertex, pack_tile};
use crate::textures::ancient::{POD, ROOT};

pub(super) fn bulb(
    out: &mut Vec<ColumnVertex>,
    base: [i32; 3],
    seed: bool,
    color: [f32; 3],
    light: u8,
) {
    let first = if seed { POD } else { ROOT };
    let mut face = |slot, corners: [[i32; 3]; 4]| {
        for p in corners {
            let pos = std::array::from_fn(|i| base[i] as f32 + p[i] as f32 / 16.);
            out.push(ColumnVertex::new(
                pos,
                color,
                pack_tile(first + slot),
                light,
                0,
            ));
        }
    };
    let a = if seed { 5 } else { 3 };
    let b = 16 - a;
    let mut side = [[a, -1, a], [a, 3, a], [b, 3, a], [b, -1, a]];
    for _ in 0..4 {
        face(0, side);
        side = side.map(|[x, y, z]| [16 - z, y, x]);
    }
    face(1, [[a, 3, a], [a, 3, b], [b, 3, b], [b, 3, a]]);
    face(2, [[a, -1, a], [b, -1, a], [b, -1, b], [a, -1, b]]);
}

#[test]
fn ancient_growth_keeps_all_stages_attached_across_signed_height_seams() {
    use super::{ChunkPos, face_tile, foliage, plant, tile_index};
    use crate::textures::ancient;
    use rustcraft_voxel::Block;
    let mut seen = std::collections::HashSet::new();
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4367..=4371))
    {
        assert!(plant(b));
        let tile = tile_index(face_tile(b, 0));
        assert!(ancient::index(tile).is_some() && seen.insert(tile), "{b:?}");
        for y in [-63, 318] {
            let mut mesh = vec![];
            foliage(&mut mesh, ChunkPos::at(-1, 16), [3, y, 7], b, 0xad);
            let mut bottom = 16;
            for v in &mesh {
                let [x, h, z] = v.position();
                let height = ((h - y as f32) * 16.) as i32;
                assert!((-13. ..=-12.).contains(&x) && (23. ..=24.).contains(&z));
                assert!((-1..=16).contains(&height));
                bottom = bottom.min(height);
                assert_eq!(v.color_light[3], 0xad);
                assert!(!v.translucent());
            }
            let has_pod = b.pitcher_age().is_some() && b.meadow_half() != Some(true);
            let lowered = has_pod || matches!(b.launch_id(), 4367 | 4370 | 4371);
            assert_eq!(bottom, if lowered { -1 } else { 0 });
            let selector =
                |v: &ColumnVertex| u32::from((v.material & 511) | ((v.material >> 3) & 3584));
            if has_pod {
                let first = if b == Block::PitcherCrop { POD } else { ROOT };
                for (i, face) in mesh[..24].as_chunks::<4>().0.iter().enumerate() {
                    assert!(
                        face.iter()
                            .all(|v| selector(v) == first + (i as u32).saturating_sub(3))
                    );
                }
                mesh.drain(..24);
            }
            let panels = match b.launch_id() {
                4367 => 32,
                _ if b == Block::PitcherCrop => 0,
                _ => 16,
            };
            assert_eq!(mesh.len(), panels);
            assert!(mesh.iter().all(|v| selector(v) == tile));
        }
    }
    assert_eq!(seen.len(), 16);
}
